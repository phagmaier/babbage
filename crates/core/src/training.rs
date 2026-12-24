pub mod letters;
mod worker;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::board::{Board, DIAL_LIMIT, NodeId, Outlet, PartKind, Socket, squared_error};
use crate::number_text::{number_text, told_apart, typed_number};
use crate::random::Random;
use crate::training_loop::LoopStep;
use crate::value::Value;
use worker::{Next, Worker};

const FOR_WIRED_MACHINES: Limits = Limits {
    step_size: 10.0,
    rounds: 5000,
};
const FOR_LETTERS: Limits = Limits {
    step_size: 100.0,
    rounds: 100_000,
};
const FOR_NAMES: Limits = Limits {
    step_size: 100.0,
    rounds: 5000,
};
const SLOWEST_ROUNDS_PER_SECOND: f64 = 60.0;
const LONGEST_RUN_IN_SECONDS: f64 = 10.0;
const LONGEST_ADVANCE: Duration = Duration::from_millis(8);
const VISIBLE_CLIMB: f64 = 1.01;
const NO_BLAME_LEFT: f64 = 1e-6;
const LARGEST_SEED: u32 = 9999;
const NO_SEED: &str = "none";
const STARTING_REACH: f64 = 0.5;
const HIGHEST_START: f64 = 1.0;
const STARTING_REACH_IN_WIDE_LAYERS: f64 = 0.3;
const NOTICEABLE_FALL: f64 = 0.02;
const NOTHING_TO_TURN: &str = "Your machine has no dials, so there is nothing for Babbage to turn.";

type Values = BTreeMap<Outlet, Value>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Limits {
    step_size: f64,
    rounds: usize,
}

impl Limits {
    fn check_step_size(self, step_size: f64) -> Result<f64, String> {
        if step_size > 0.0 && step_size <= self.step_size {
            return Ok(step_size);
        }
        let largest = number_text(self.step_size);
        Err(format!(
            "The step size has to be above 0 and at most {largest}."
        ))
    }

    fn check_rounds(self, rounds: Option<usize>) -> Result<usize, String> {
        let most = self.rounds;
        rounds
            .filter(|rounds| (1..=most).contains(rounds))
            .ok_or_else(|| format!("The rounds need a whole number from 1 to {most}."))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    step_size: f64,
    rounds: usize,
    seed: Option<u32>,
    limits: Limits,
}

impl Settings {
    pub fn read(step_size: f64, rounds: usize) -> Result<Self, String> {
        Self::within(FOR_WIRED_MACHINES, step_size, rounds)
    }

    pub fn for_letters(step_size: f64, rounds: usize) -> Result<Self, String> {
        Self::within(FOR_LETTERS, step_size, rounds)
    }

    pub fn for_names(step_size: f64, rounds: usize) -> Result<Self, String> {
        Self::within(FOR_NAMES, step_size, rounds)
    }

    fn within(limits: Limits, step_size: f64, rounds: usize) -> Result<Self, String> {
        Ok(Self {
            step_size: limits.check_step_size(step_size)?,
            rounds: limits.check_rounds(Some(rounds))?,
            seed: None,
            limits,
        })
    }

    pub fn type_step_size(&mut self, text: &str) -> Result<(), String> {
        let step_size =
            typed_number(text).ok_or("The step size needs a number, such as 0.05.".to_owned())?;
        self.step_size = self.limits.check_step_size(step_size)?;
        Ok(())
    }

    pub fn type_rounds(&mut self, text: &str) -> Result<(), String> {
        self.rounds = self.limits.check_rounds(text.trim().parse().ok())?;
        Ok(())
    }

    pub fn start_from_next_seed(&mut self, board: &mut Board) -> Result<(), String> {
        let next = self.seed.map_or(1, |seed| seed % LARGEST_SEED + 1);
        self.start_from(next, board)
    }

    pub fn start_from_typed_seed(&mut self, text: &str, board: &mut Board) -> Result<(), String> {
        let seed = text.trim().parse().ok();
        let seed = seed.filter(|seed| (1..=LARGEST_SEED).contains(seed));
        let refusal = || format!("The seed needs a whole number from 1 to {LARGEST_SEED}.");
        self.start_from(seed.ok_or_else(refusal)?, board)
    }

    fn start_from(&mut self, seed: u32, board: &mut Board) -> Result<(), String> {
        if board.parts().all(|(_, kind)| kind.dial_count() == 0) {
            return Err("There are no dials on the board yet.".to_owned());
        }
        pick_dials(board, &mut Random::from_seed(seed.into()));
        self.seed = Some(seed);
        Ok(())
    }

    pub fn seed_text(&self) -> String {
        self.seed
            .map_or_else(|| NO_SEED.to_owned(), |seed| seed.to_string())
    }

    pub fn step_size_text(&self) -> String {
        self.step_size.to_string()
    }

    pub fn rounds(&self) -> usize {
        self.rounds
    }
}

fn pick_dials(board: &mut Board, random: &mut Random) {
    let wired = board
        .outputs()
        .flat_map(|output| board.parts_behind(output))
        .collect::<Vec<_>>();
    let is_loose = |part: &(NodeId, PartKind)| !wired.contains(part);
    let loose: Vec<_> = board.parts().filter(is_loose).collect();
    for (part, kind) in wired.into_iter().chain(loose) {
        for dial in 0..kind.dial_count() {
            let [lowest, highest] = starting_range(kind, dial);
            board.turn_dial(part, dial, random.between(lowest, highest));
        }
    }
}

fn starting_range(kind: PartKind, dial: usize) -> [f64; 2] {
    if kind.has_dial_picture() {
        [
            -STARTING_REACH_IN_WIDE_LAYERS,
            STARTING_REACH_IN_WIDE_LAYERS,
        ]
    } else if kind.is_start(dial) {
        [0.0, HIGHEST_START]
    } else {
        [-STARTING_REACH, STARTING_REACH]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    pub inputs: BTreeMap<NodeId, Value>,
    pub answer: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub error: f64,
    pub name: String,
}

struct DialPlaces {
    board: Board,
    parts: Vec<NodeId>,
}

impl DialPlaces {
    fn on(board: &Board, parts: &[(NodeId, PartKind)]) -> Self {
        Self {
            board: board.clone(),
            parts: parts.iter().map(|(part, _)| *part).collect(),
        }
    }

    fn put(&self, board: &mut Board, dials: &[f64]) {
        put_dials(&self.parts, board, dials);
    }

    fn board_with(&self, dials: &[f64]) -> Board {
        let mut board = self.board.clone();
        self.put(&mut board, dials);
        board
    }
}

fn put_dials(parts: &[NodeId], board: &mut Board, dials: &[f64]) {
    let mut remaining = dials;
    for part in parts {
        let (own, rest) = remaining.split_at(board.dial_settings(*part).len());
        board.set_dials(*part, own);
        remaining = rest;
    }
}

trait Machine: Send {
    fn dials(&self) -> Vec<f64>;
    fn set_dials(&mut self, dials: &[f64]);
    fn guess(&mut self);
    fn blame_from_last_guess(&self) -> Vec<f64>;
    fn blame_now(&self) -> Vec<f64>;
    fn error_now(&mut self) -> f64;
    fn has_run_away(&self, error: f64) -> bool;

    fn held_out_error(&self) -> Option<f64> {
        None
    }

    fn is_straight(&self) -> bool {
        false
    }

    fn has_bend(&self) -> bool {
        false
    }
}

struct WiredMachine {
    board: Board,
    parts: Vec<(NodeId, PartKind)>,
    last_part: NodeId,
    examples: Vec<Example>,
    guesses: Vec<Values>,
}

impl WiredMachine {
    fn read(board: &Board, examples: Vec<Example>) -> Result<Self, String> {
        let output = board.outputs().next().ok_or(NOTHING_TO_TURN)?;
        let parts = board.parts_behind(output);
        if let Some((_, stuck)) = parts.iter().find(|(_, kind)| !kind.lets_blame_through()) {
            return Err(format!(
                "Babbage can’t send blame back through {}, so it can’t train a machine that uses it.",
                stuck.title()
            ));
        }
        if parts.iter().all(|(_, kind)| kind.dial_count() == 0) {
            return Err(NOTHING_TO_TURN.to_owned());
        }
        let (last_part, _) = *parts.last().ok_or(NOTHING_TO_TURN)?;
        Ok(Self {
            board: board.clone(),
            parts,
            last_part,
            examples,
            guesses: Vec::new(),
        })
    }

    fn guess_every_example(&self) -> Vec<Values> {
        let examples = self.examples.iter();
        examples
            .map(|example| self.board.evaluate(&example.inputs))
            .collect()
    }

    fn guess_in(&self, values: &Values) -> f64 {
        values[&self.last_part.into()].numbers()[0]
    }

    fn average_error(&self, guesses: &[Values]) -> f64 {
        let errors = guesses
            .iter()
            .zip(&self.examples)
            .map(|(values, example)| squared_error(self.guess_in(values), example.answer));
        errors.sum::<f64>() / self.examples.len() as f64
    }

    fn average_blame(&self, guesses: &[Values]) -> Vec<f64> {
        let mut average = vec![0.0; self.dials().len()];
        for (values, example) in guesses.iter().zip(&self.examples) {
            let guess_and_answer = [self.guess_in(values), example.answer].map(Value::Number);
            let blame_for_guess = PartKind::ErrorBackward
                .outputs(&guess_and_answer, &[])
                .remove(0);
            let blame = self.blame_for_dials(values, blame_for_guess);
            for (average, blame) in average.iter_mut().zip(blame) {
                *average += blame / self.examples.len() as f64;
            }
        }
        average
    }

    fn blame_for_dials(&self, values: &Values, blame_for_guess: Value) -> Vec<f64> {
        let mut arriving = BTreeMap::from([(self.last_part, blame_for_guess)]);
        let mut for_dials = Vec::new();
        for (id, kind) in self.parts.iter().rev() {
            let incoming = &arriving[id];
            let sources: Vec<Outlet> = (0..kind.input_count())
                .filter_map(|slot| self.board.source(Socket { node: *id, slot }))
                .collect();
            let inputs: Vec<Value> = sources
                .iter()
                .map(|source| values[source].clone())
                .collect();
            let blame = kind.blame(&inputs, self.board.dial_settings(*id), incoming);
            for (source, new) in sources.iter().zip(blame.for_inputs) {
                let both_roads = match arriving.remove(&source.node) {
                    Some(earlier) => PartKind::SplitBackward
                        .outputs(&[earlier, new], &[])
                        .remove(0),
                    None => new,
                };
                arriving.insert(source.node, both_roads);
            }
            for_dials.push(blame.for_dials);
        }
        for_dials.into_iter().rev().flatten().collect()
    }
}

impl Machine for WiredMachine {
    fn is_straight(&self) -> bool {
        let clues: BTreeSet<NodeId> = self.board.inputs().collect();
        let mut follows_clues = clues;
        for (id, kind) in &self.parts {
            let sources = (0..kind.input_count())
                .filter_map(|slot| self.board.source(Socket { node: *id, slot }));
            let following = sources
                .filter(|source| follows_clues.contains(&source.node))
                .count();
            let bends = match kind {
                PartKind::Bend => following > 0,
                PartKind::Multiply | PartKind::Dot => following > 1,
                _ => false,
            };
            if bends {
                return false;
            }
            if following > 0 {
                follows_clues.insert(*id);
            }
        }
        true
    }

    fn has_bend(&self) -> bool {
        self.parts.iter().any(|(_, kind)| *kind == PartKind::Bend)
    }

    fn dials(&self) -> Vec<f64> {
        let settings = self
            .parts
            .iter()
            .map(|(id, _)| self.board.dial_settings(*id));
        settings.flatten().copied().collect()
    }

    fn set_dials(&mut self, dials: &[f64]) {
        let parts: Vec<NodeId> = self.parts.iter().map(|(part, _)| *part).collect();
        put_dials(&parts, &mut self.board, dials);
    }

    fn guess(&mut self) {
        self.guesses = self.guess_every_example();
    }

    fn blame_from_last_guess(&self) -> Vec<f64> {
        self.average_blame(&self.guesses)
    }

    fn blame_now(&self) -> Vec<f64> {
        self.average_blame(&self.guess_every_example())
    }

    fn error_now(&mut self) -> f64 {
        self.average_error(&self.guess_every_example())
    }

    fn has_run_away(&self, _error: f64) -> bool {
        has_a_dial_past_its_limit(&self.dials())
    }
}

fn has_a_dial_past_its_limit(dials: &[f64]) -> bool {
    dials.iter().any(|dial| dial.abs() > DIAL_LIMIT)
}

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    round: usize,
    error: f64,
    dials: Vec<f64>,
}

struct Round {
    dials: Vec<f64>,
    error: f64,
    held_out_error: Option<f64>,
    has_run_away: bool,
}

struct Runner {
    machine: Box<dyn Machine>,
    order: Vec<LoopStep>,
    step_size: f64,
    blame: Vec<f64>,
}

impl Runner {
    fn prepare(
        mut machine: Box<dyn Machine>,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> (Self, Round) {
        let start = Round {
            error: machine.error_now(),
            held_out_error: machine.held_out_error(),
            dials: machine.dials(),
            has_run_away: false,
        };
        let runner = Self {
            machine,
            order,
            step_size: settings.step_size,
            blame: vec![0.0; start.dials.len()],
        };
        (runner, start)
    }

    fn go_around(&mut self) -> Round {
        for step in &self.order {
            match step {
                LoopStep::Guess => self.machine.guess(),
                LoopStep::Blame => {
                    let new = self.machine.blame_from_last_guess();
                    for (blame, new) in self.blame.iter_mut().zip(new) {
                        *blame += new;
                    }
                }
                LoopStep::Turn => {
                    let settings = self.machine.dials().into_iter().zip(&self.blame);
                    let turned: Vec<f64> = settings
                        .map(|(setting, blame)| setting - self.step_size * blame)
                        .collect();
                    self.machine.set_dials(&turned);
                }
                LoopStep::Clear => self.blame.fill(0.0),
            }
        }
        let error = self.machine.error_now();
        Round {
            dials: self.machine.dials(),
            error,
            held_out_error: self.machine.held_out_error(),
            has_run_away: !error.is_finite() || self.machine.has_run_away(error),
        }
    }
}

enum Engine {
    BetweenFrames(Runner),
    OnThread(Worker),
}

pub struct Training {
    engine: Engine,
    places: DialPlaces,
    settings: Settings,
    dials: Vec<f64>,
    errors: Vec<f64>,
    held_out_errors: Vec<f64>,
    kept: Kept,
    rounds_due: f64,
    is_over: bool,
}

impl Training {
    pub fn begin(
        board: &Board,
        examples: Vec<Example>,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let machine = WiredMachine::read(board, examples)?;
        let places = DialPlaces::on(board, &machine.parts);
        Ok(Self::between_frames(
            Box::new(machine),
            places,
            order,
            settings,
        ))
    }

    fn between_frames(
        machine: Box<dyn Machine>,
        places: DialPlaces,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Self {
        let (runner, start) = Runner::prepare(machine, order, settings);
        let engine = Engine::BetweenFrames(runner);
        let mut training = Self::starting_at(start, engine, places, settings);
        training.go_around();
        training
    }

    fn on_thread(
        machine: Box<dyn Machine>,
        places: DialPlaces,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let (runner, start) = Runner::prepare(machine, order, settings);
        let worker = Worker::start(runner, settings.rounds)
            .map_err(|error| format!("Training could not start: {error}."))?;
        let engine = Engine::OnThread(worker);
        Ok(Self::starting_at(start, engine, places, settings))
    }

    fn starting_at(start: Round, engine: Engine, places: DialPlaces, settings: Settings) -> Self {
        Self {
            engine,
            places,
            settings,
            errors: vec![start.error],
            held_out_errors: start.held_out_error.into_iter().collect(),
            kept: Kept {
                round: 0,
                error: start.error,
                dials: start.dials.clone(),
            },
            dials: start.dials,
            rounds_due: 0.0,
            is_over: false,
        }
    }

    pub fn advance(&mut self, seconds: f64) {
        match self.engine {
            Engine::BetweenFrames(_) => self.go_around_when_due(seconds),
            Engine::OnThread(_) => self.catch_up(),
        }
    }

    fn go_around_when_due(&mut self, seconds: f64) {
        let started = Instant::now();
        let planned = self.settings.rounds as f64 / LONGEST_RUN_IN_SECONDS;
        self.rounds_due += seconds * planned.max(SLOWEST_ROUNDS_PER_SECOND);
        while self.rounds_due >= 1.0 && !self.is_over && started.elapsed() < LONGEST_ADVANCE {
            self.go_around();
            self.rounds_due -= 1.0;
        }
        self.rounds_due = self.rounds_due.fract();
    }

    fn go_around(&mut self) {
        if let Engine::BetweenFrames(runner) = &mut self.engine {
            let round = runner.go_around();
            self.record(round);
        }
    }

    fn catch_up(&mut self) {
        while let Engine::OnThread(worker) = &self.engine
            && !self.is_over
        {
            match worker.next() {
                Next::Round(round) => self.record(round),
                Next::StillWorking => break,
                Next::Gone => self.is_over = true,
            }
        }
    }

    fn record(&mut self, round: Round) {
        self.errors.push(round.error);
        self.held_out_errors.extend(round.held_out_error);
        if !round.has_run_away && round.error < self.kept.error {
            self.kept = Kept {
                round: self.rounds_done(),
                error: round.error,
                dials: round.dials.clone(),
            };
        }
        self.dials = round.dials;
        self.is_over = round.has_run_away || self.rounds_done() == self.settings.rounds;
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn rounds(&self) -> usize {
        self.settings.rounds
    }

    pub fn rounds_done(&self) -> usize {
        self.errors.len() - 1
    }

    pub fn errors(&self) -> &[f64] {
        &self.errors
    }

    pub fn held_out_errors(&self) -> &[f64] {
        &self.held_out_errors
    }

    pub fn kept_round(&self) -> usize {
        self.kept.round
    }

    pub fn show_dials(&self, board: &mut Board) {
        self.places.put(board, &self.dials);
    }

    pub fn keep_dials(&self, board: &mut Board) {
        self.places.put(board, &self.kept.dials);
    }

    pub fn kept_board(&self) -> Board {
        self.places.board_with(&self.kept.dials)
    }

    pub fn kept_score(&self) -> f64 {
        self.score_after(self.kept.round)
    }

    pub fn last_score(&self) -> f64 {
        self.score_after(self.rounds_done())
    }

    fn score_after(&self, round: usize) -> f64 {
        let held_out = self.held_out_errors.get(round);
        *held_out.unwrap_or(&self.errors[round])
    }

    pub fn beats(&self, target: &Target) -> bool {
        self.kept_score() < target.error
    }

    pub fn report(&self, target: &Target, when_straight: Option<&str>) -> String {
        let [kept, to_beat] = told_apart(self.kept.error, target.error);
        let ends_below_target = self.beats(target) && self.last_error() < target.error;
        let verdict = if self.beats(target) {
            format!("That is below {to_beat}, {}.", target.name)
        } else {
            format!("It has to get below {to_beat}, {}.", target.name)
        };
        if self.has_climbed() && !ends_below_target {
            return format!("{} {verdict}", self.climb(&kept));
        }
        let fall = format!("{} {verdict}", self.fall(&kept));
        let lesson = when_straight.filter(|_| !self.beats(target) && self.is_straight());
        if let Some(lesson) = lesson {
            format!("{fall} {lesson}")
        } else if self.was_cut_short() {
            let limit = number_text(DIAL_LIMIT);
            format!("{fall} Training stopped because the next step would turn a dial past {limit}.")
        } else if self.beats(target) {
            fall
        } else if self.has_bend() && self.has_stopped_falling() {
            format!(
                "{fall} The error has all but stopped falling. Some starting dials lead to a dead \
                 end like this one, so choose “New starting dials” and train again."
            )
        } else if self.has_blame_left() {
            format!("{fall} It was still falling, so train again or try a bigger step size.")
        } else {
            format!(
                "{fall} Every dial’s blame is almost 0 now, so more rounds won’t help this \
                 machine. Does every clue reach a dial?"
            )
        }
    }

    pub fn last_error(&self) -> f64 {
        self.errors[self.rounds_done()]
    }

    fn was_cut_short(&self) -> bool {
        self.is_over && self.rounds_done() < self.settings.rounds
    }

    fn has_climbed(&self) -> bool {
        let last = self.last_error();
        !last.is_finite() || last > self.kept.error * VISIBLE_CLIMB
    }

    fn rounds_text(&self) -> String {
        match self.rounds_done() {
            1 => "1 round".to_owned(),
            several => format!("{several} rounds"),
        }
    }

    fn climb(&self, kept: &str) -> String {
        let (last, rounds) = (number_text(self.last_error()), self.rounds_text());
        let climb = if self.was_cut_short() {
            format!("The error ran away to {last} in {rounds}, so training stopped.")
        } else {
            format!("The error climbed to {last} by the end of {rounds}.")
        };
        format!(
            "{climb} The step size is probably too big: each step jumps past the bottom and lands \
             farther away than the last. The dials are back where the error was lowest, at {kept}."
        )
    }

    fn fall(&self, kept: &str) -> String {
        let [first, _] = told_apart(self.errors[0], self.kept.error);
        let rounds = self.rounds_text();
        format!("In {rounds} the average error went from {first} to {kept}.")
    }

    fn has_stopped_falling(&self) -> bool {
        let earlier = self.errors[self.rounds_done() * 3 / 4];
        self.kept.error > earlier * (1.0 - NOTICEABLE_FALL)
    }

    fn machine(&self) -> Option<&dyn Machine> {
        match &self.engine {
            Engine::BetweenFrames(runner) => Some(&*runner.machine),
            Engine::OnThread(_) => None,
        }
    }

    fn is_straight(&self) -> bool {
        self.machine().is_some_and(Machine::is_straight)
    }

    fn has_bend(&self) -> bool {
        self.machine().is_some_and(Machine::has_bend)
    }

    fn has_blame_left(&self) -> bool {
        self.machine().is_none_or(|machine| {
            let blame = machine.blame_now();
            blame.iter().any(|blame| blame.abs() > NO_BLAME_LEFT)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;
    use crate::level::Level;
    use crate::mix_map::{Mix, dividing_line};

    const HANDS_OFF: &str = include_str!("../../../game/levels/2-09.toml");
    const TUNE_IT_BY_HAND: &str = include_str!("../../../game/levels/1-07.toml");
    const THE_BEND: &str = include_str!("../../../game/levels/2-10.toml");
    const TINY_NUDGE: f64 = 1e-5;
    const LOWEST_POSSIBLE_ERROR: f64 = 0.260_970_155;
    const WORKING_ORDERS: [[LoopStep; 4]; 5] = {
        use LoopStep::{Blame, Clear, Guess, Turn};
        [
            [Guess, Blame, Turn, Clear],
            [Guess, Clear, Blame, Turn],
            [Turn, Guess, Clear, Blame],
            [Turn, Clear, Guess, Blame],
            [Clear, Guess, Blame, Turn],
        ]
    };

    fn level() -> Level {
        Level::parse("2-09.toml", HANDS_OFF).unwrap()
    }

    fn wire(board: &mut Board, source: NodeId, node: NodeId, slot: usize) {
        board.connect(source, Socket { node, slot }).unwrap();
    }

    fn neuron_board(level: &Level) -> Board {
        let mut board = level.empty_board();
        let (clues, guess) = ends(&board);
        let neuron = board.add_part(PartKind::Neuron);
        wire(&mut board, clues, neuron, 0);
        wire(&mut board, neuron, guess, 0);
        board
    }

    fn ends(board: &Board) -> (NodeId, NodeId) {
        (
            board.inputs().next().unwrap(),
            board.outputs().next().unwrap(),
        )
    }

    fn begin(board: &Board, step_size: f64, rounds: usize) -> Result<Training, String> {
        let settings = Settings::read(step_size, rounds).unwrap();
        let order = WORKING_ORDERS[0].to_vec();
        Training::begin(board, level().examples(board), order, settings)
    }

    fn finish(mut training: Training) -> Training {
        while !training.is_over() {
            training.advance(1.0);
        }
        training
    }

    fn train(step_size: f64, rounds: usize) -> Training {
        finish(begin(&neuron_board(&level()), step_size, rounds).unwrap())
    }

    fn limit() -> Target {
        Target {
            error: 1.0,
            name: "the limit from 1.7".to_owned(),
        }
    }

    #[test]
    fn the_days_are_the_ones_from_1_7() {
        let by_hand = Level::parse("1-07.toml", TUNE_IT_BY_HAND).unwrap();
        let [first, second] = [by_hand, level()].map(|level| {
            let examples = level.examples(&level.empty_board());
            assert_eq!(examples.len(), 24);
            (examples, level.error_limit())
        });
        assert_eq!(first, second);
    }

    #[test]
    fn every_working_order_reaches_the_lowest_possible_error() {
        let level = level();
        let board = neuron_board(&level);
        for order in WORKING_ORDERS {
            let settings = Settings::read(0.02, 5000).unwrap();
            let examples = level.examples(&board);
            let training = Training::begin(&board, examples, order.to_vec(), settings).unwrap();
            let training = finish(training);
            let error = level.average_error(&training.kept_board()).unwrap();
            assert!(
                (error - LOWEST_POSSIBLE_ERROR).abs() < 1e-8,
                "{order:?}: {error}"
            );
            assert_eq!(training.rounds_done(), 5000);
        }
    }

    #[test]
    fn blame_for_every_dial_matches_nudges_of_the_whole_machine() {
        let level = level();
        let mut board = neuron_board(&level);
        let (clues, guess) = ends(&board);
        let first = board.parts().next().unwrap().0;
        let [total, dial, scaled, second, sum, product, several, dot] = [
            PartKind::Total,
            PartKind::Dial,
            PartKind::Multiply,
            PartKind::Neuron,
            PartKind::Add,
            PartKind::Multiply,
            PartKind::SeveralDials,
            PartKind::Dot,
        ]
        .map(|kind| board.add_part(kind));
        for (source, node, slot) in [
            (clues, total, 0),
            (total, scaled, 0),
            (dial, scaled, 1),
            (clues, second, 0),
            (first, sum, 0),
            (second, sum, 1),
            (sum, product, 0),
            (scaled, product, 1),
            (clues, dot, 0),
            (clues, dot, 1),
            (product, several, 0),
            (dot, several, 1),
            (first, several, 2),
            (several, guess, 0),
        ] {
            wire(&mut board, source, node, slot);
        }
        let mut machine = WiredMachine::read(&board, level.examples(&board)).unwrap();
        let settings: Vec<f64> = (0..12).map(|dial| 0.3 - 0.07 * f64::from(dial)).collect();
        assert_eq!(machine.dials().len(), settings.len());
        machine.set_dials(&settings);
        let blame = machine.average_blame(&machine.guess_every_example());
        for (dial, blame) in blame.into_iter().enumerate() {
            let [low, high] = [-TINY_NUDGE, TINY_NUDGE].map(|nudge| {
                let mut nudged = settings.clone();
                nudged[dial] += nudge;
                machine.set_dials(&nudged);
                level.average_error(&machine.board).unwrap()
            });
            let slope = (high - low) / (2.0 * TINY_NUDGE);
            let gap = (blame - slope).abs();
            assert!(
                gap <= 1e-6 * slope.abs().max(1.0),
                "dial {dial}: {blame} is not {slope}"
            );
        }
    }

    #[test]
    fn the_same_settings_give_the_same_dials_however_the_time_is_divided() {
        let board = neuron_board(&level());
        let steady = train(0.013, 700);
        let mut uneven = begin(&board, 0.013, 700).unwrap();
        for turn in 0.. {
            if uneven.is_over() {
                break;
            }
            uneven.advance(f64::from(turn % 7) * 0.031);
        }
        assert_eq!(steady.errors(), uneven.errors());
        assert_eq!(steady.dials, uneven.dials);
        assert_eq!(steady.kept, uneven.kept);
    }

    #[test]
    fn training_again_carries_on_from_the_kept_dials() {
        let half = train(0.02, 300);
        let rest = finish(begin(&half.kept_board(), 0.02, 300).unwrap());
        assert_eq!(rest.kept.dials, train(0.02, 600).kept.dials);
    }

    #[test]
    fn a_step_size_that_runs_away_stops_and_keeps_the_dials_it_had() {
        let started_well = train(0.02, 300).kept_board();
        for (board, step_size) in [(neuron_board(&level()), 0.1), (started_well, 0.033)] {
            let before = level().average_error(&board).unwrap();
            let training = finish(begin(&board, step_size, 5000).unwrap());
            assert!(training.rounds_done() < 5000);
            let kept = training.kept_board();
            let error = level().average_error(&kept).unwrap();
            assert!(error <= before, "{error} is worse than {before}");
            assert_eq!(error, training.errors()[training.kept_round()]);
            let message = training.report(&limit(), None);
            assert!(message.starts_with("The error ran away to "), "{message}");
            assert!(message.contains("The step size is probably too big"));
        }
    }

    #[test]
    fn dials_past_the_end_of_their_range_are_never_kept() {
        let mut board = neuron_board(&level());
        let (_, guess) = ends(&board);
        let neuron = board.parts().next().unwrap().0;
        let [tenth, scaled] = [PartKind::Dial, PartKind::Multiply].map(|it| board.add_part(it));
        board.set_dial(tenth, 0, 0.1);
        for (source, node, slot) in [(neuron, scaled, 0), (tenth, scaled, 1), (scaled, guess, 0)] {
            wire(&mut board, source, node, slot);
        }
        for step_size in [0.0001, 0.001, 0.01, 1.0] {
            let training = finish(begin(&board, step_size, 5000).unwrap());
            let dials = &training.kept.dials;
            assert!(
                dials.iter().all(|dial| dial.abs() <= DIAL_LIMIT),
                "{dials:?}"
            );
            assert!(training.kept.error <= training.errors()[0]);
        }
    }

    #[test]
    fn a_report_says_what_the_error_did_and_what_to_try() {
        assert_eq!(
            train(0.1, 500).report(&limit(), None),
            "The error ran away to 7.2e4 in 2 rounds, so training stopped. The step size is \
             probably too big: each step jumps past the bottom and lands farther away than the \
             last. The dials are back where the error was lowest, at 87.0921. It has to get \
             below 1, the limit from 1.7."
        );
        assert_eq!(
            train(0.031, 20)
                .report(&limit(), None)
                .split(" The step")
                .next(),
            Some("The error climbed to 845.01 by the end of 20 rounds.")
        );
        assert_eq!(
            train(0.02, 200).report(&limit(), None),
            "In 200 rounds the average error went from 87.0921 to 1.1455. It has to get below 1, \
             the limit from 1.7. It was still falling, so train again or try a bigger step size."
        );
        let close = Target {
            error: 0.260_98,
            name: "your best from 1.7".to_owned(),
        };
        assert_eq!(
            train(0.02, 4000).report(&close, None),
            "In 4000 rounds the average error went from 87.0921 to 0.26097. That is below \
             0.26098, your best from 1.7."
        );
    }

    #[test]
    fn a_machine_that_ignores_the_clues_stops_getting_better() {
        let mut board = level().empty_board();
        let (_, guess) = ends(&board);
        let dial = board.add_part(PartKind::Dial);
        wire(&mut board, dial, guess, 0);
        let training = finish(begin(&board, 0.1, 500).unwrap());
        let message = training.report(&limit(), None);
        assert!(
            message.ends_with("Does every clue reach a dial?"),
            "{message}"
        );
    }

    #[test]
    fn a_machine_that_cannot_be_trained_is_refused_with_a_reason() {
        let mut board = level().empty_board();
        let (clues, guess) = ends(&board);
        let total = board.add_part(PartKind::Total);
        wire(&mut board, clues, total, 0);
        wire(&mut board, total, guess, 0);
        let refusal = |board: &Board| begin(board, 0.02, 10).err().unwrap();
        assert_eq!(
            refusal(&board),
            "Your machine has no dials, so there is nothing for Babbage to turn."
        );

        let step = board.add_part(PartKind::Step);
        wire(&mut board, total, step, 0);
        wire(&mut board, total, step, 1);
        wire(&mut board, step, guess, 0);
        assert_eq!(
            refusal(&board),
            "Babbage can’t send blame back through Step, so it can’t train a machine that uses it."
        );
    }

    fn bend_level() -> Level {
        Level::parse("2-10.toml", THE_BEND).unwrap()
    }

    fn chain(level: &Level, kinds: &[PartKind]) -> Board {
        let mut board = level.empty_board();
        let (mut last, guess) = ends(&board);
        for kind in kinds {
            let part = board.add_part(*kind);
            for slot in 0..kind.input_count() {
                wire(&mut board, last, part, slot);
            }
            last = part;
        }
        wire(&mut board, last, guess, 0);
        board
    }

    fn train_from_seed(kinds: &[PartKind], seed: u32, rounds: usize) -> Training {
        let level = bend_level();
        let mut settings = level.contest.as_ref().unwrap().settings;
        settings.type_rounds(&rounds.to_string()).unwrap();
        let mut board = chain(&level, kinds);
        settings
            .start_from_typed_seed(&seed.to_string(), &mut board)
            .unwrap();
        let order = WORKING_ORDERS[0].to_vec();
        finish(Training::begin(&board, level.examples(&board), order, settings).unwrap())
    }

    fn bend_target() -> Target {
        Target {
            error: bend_level().error_limit().unwrap(),
            name: "the limit".to_owned(),
        }
    }

    const HIDDEN_LAYER: [PartKind; 3] = [PartKind::Layer, PartKind::Bend, PartKind::Neuron];

    #[test]
    fn a_hidden_layer_solves_the_bend_from_most_seeds_and_the_rest_hear_about_dead_ends() {
        const SEEDS_PER_THREAD: u32 = 5;
        const FIRST_SEEDS: u32 = 8;
        let default_rounds = bend_level().contest.unwrap().settings.rounds();
        let is_solved_from = |seed| {
            let training = train_from_seed(&HIDDEN_LAYER, seed, default_rounds);
            let message = training.report(&bend_target(), Some("straight"));
            let is_solved = training.beats(&bend_target());
            let advice = if is_solved {
                "below 0.05, the limit."
            } else {
                "choose “New starting dials”"
            };
            assert!(message.contains(advice), "seed {seed}: {message}");
            assert!(!message.contains("too big"), "seed {seed}: {message}");
            assert!(is_solved || seed > FIRST_SEEDS, "seed {seed}: {message}");
            is_solved
        };
        let solved: usize = thread::scope(|scope| {
            let groups = [0, 1, 2, 3].map(|group| {
                let seeds = group * SEEDS_PER_THREAD + 1..=(group + 1) * SEEDS_PER_THREAD;
                scope.spawn(move || seeds.filter(|seed| is_solved_from(*seed)).count())
            });
            groups.map(|group| group.join().unwrap()).iter().sum()
        });
        assert!(solved >= 16, "{solved} of 20");
    }

    #[test]
    fn no_machine_without_a_bend_gets_near_the_limit_and_its_line_is_straight() {
        const LOWEST_STRAIGHT_ERROR: f64 = 0.2426;
        let level = bend_level();
        for kinds in [
            &[PartKind::Neuron][..],
            &[PartKind::Layer, PartKind::Neuron],
            &[PartKind::Layer, PartKind::Layer, PartKind::Neuron],
        ] {
            let training = train_from_seed(kinds, 1, 2000);
            assert!(training.is_straight());
            assert!(training.kept.error > LOWEST_STRAIGHT_ERROR, "{kinds:?}");
            let message = training.report(&bend_target(), Some("Something has to bend it."));
            assert!(message.ends_with("Something has to bend it."), "{message}");

            let board = training.kept_board();
            let line = dividing_line(&level.guesses_across_map(&board));
            let ends = [line[0][0], line[line.len() - 1][1]];
            for spot in line.iter().flatten() {
                let bulge = turn(ends[0], ends[1], *spot);
                assert!(bulge.abs() < 1e-9, "{kinds:?}: {bulge}");
            }
            let right = level.cases_on_the_right_side(&board).unwrap();
            assert!(right <= 18, "{kinds:?}: {right} of 24");
        }

        let bent = train_from_seed(&HIDDEN_LAYER, 1, 2000).kept_board();
        assert_eq!(level.cases_on_the_right_side(&bent), Some(24));
    }

    fn turn(start: Mix, end: Mix, spot: Mix) -> f64 {
        (end[0] - start[0]) * (spot[1] - start[1]) - (end[1] - start[1]) * (spot[0] - start[0])
    }

    #[test]
    fn multiplying_clues_by_clues_is_not_straight_but_multiplying_by_a_dial_is() {
        let level = bend_level();
        let read = |board: &Board| WiredMachine::read(board, level.examples(board)).unwrap();
        let squares = chain(&level, &[PartKind::Multiply, PartKind::Neuron]);
        assert!(!read(&squares).is_straight());

        let mut board = chain(&level, &[PartKind::Neuron]);
        let (_, guess) = ends(&board);
        let neuron = board.parts().next().unwrap().0;
        let [dial, scaled] = [PartKind::Dial, PartKind::Multiply].map(|it| board.add_part(it));
        for (source, node, slot) in [(neuron, scaled, 0), (dial, scaled, 1), (scaled, guess, 0)] {
            wire(&mut board, source, node, slot);
        }
        assert!(read(&board).is_straight());
    }

    #[test]
    fn a_hidden_layer_that_starts_at_0_is_stuck_and_says_what_to_do() {
        let level = bend_level();
        let board = chain(&level, &HIDDEN_LAYER);
        let settings = Settings::read(0.1, 500).unwrap();
        let order = WORKING_ORDERS[0].to_vec();
        let training =
            finish(Training::begin(&board, level.examples(&board), order, settings).unwrap());
        let message = training.report(&bend_target(), Some("straight"));
        assert!(message.contains("choose “New starting dials”"), "{message}");
        let layer = training.kept_board().parts().next().unwrap().0;
        assert_eq!(training.kept_board().dial_settings(layer), [0.0; 12]);
    }

    #[test]
    fn blame_through_a_hidden_layer_matches_nudges_of_the_whole_machine() {
        let level = bend_level();
        let mut blamed = [false; 16];
        for seed in ["1", "2", "3"] {
            let mut board = chain(&level, &HIDDEN_LAYER);
            let mut settings = Settings::read(0.1, 1).unwrap();
            settings.start_from_typed_seed(seed, &mut board).unwrap();
            let mut machine = WiredMachine::read(&board, level.examples(&board)).unwrap();
            let off_the_corners = machine.dials().into_iter().map(|dial| dial + 0.0031);
            let settings: Vec<f64> = off_the_corners.collect();
            assert_eq!(settings.len(), blamed.len());
            machine.set_dials(&settings);
            let blame = machine.average_blame(&machine.guess_every_example());
            for (dial, blame) in blame.into_iter().enumerate() {
                let [low, high] = [-TINY_NUDGE, TINY_NUDGE].map(|nudge| {
                    let mut nudged = settings.clone();
                    nudged[dial] += nudge;
                    machine.set_dials(&nudged);
                    level.average_error(&machine.board).unwrap()
                });
                let slope = (high - low) / (2.0 * TINY_NUDGE);
                let gap = (blame - slope).abs();
                assert!(gap < 1e-6, "dial {dial}: {blame} is not {slope}");
                blamed[dial] |= blame != 0.0;
            }
        }
        assert_eq!(blamed, [true; 16]);
    }

    #[test]
    fn a_seed_always_picks_the_same_dials_however_the_parts_were_added() {
        let level = bend_level();
        let forward = chain(&level, &HIDDEN_LAYER);
        let mut backward = level.empty_board();
        let (clues, guess) = ends(&backward);
        let [neuron, bend, layer] =
            [PartKind::Neuron, PartKind::Bend, PartKind::Layer].map(|kind| backward.add_part(kind));
        for (source, node) in [
            (clues, layer),
            (layer, bend),
            (bend, neuron),
            (neuron, guess),
        ] {
            wire(&mut backward, source, node, 0);
        }
        let dials = |board: &Board| {
            let guess = board.outputs().next().unwrap();
            let parts = board.parts_behind(guess).into_iter();
            parts
                .flat_map(|(part, _)| board.dial_settings(part).to_vec())
                .collect::<Vec<_>>()
        };
        let mut settings = Settings::read(0.1, 1).unwrap();
        let refusal = settings.start_from_next_seed(&mut level.empty_board());
        assert_eq!(refusal.unwrap_err(), "There are no dials on the board yet.");
        assert_eq!(settings.seed_text(), "none");

        let mut board = forward.clone();
        settings.start_from_next_seed(&mut board).unwrap();
        assert_eq!(settings.seed_text(), "1");
        let first = dials(&board);
        assert!(first.iter().all(|dial| (-0.5..=1.0).contains(dial)));
        assert!(first[9..12].iter().all(|start| *start >= 0.0));
        settings.start_from_next_seed(&mut board).unwrap();
        assert_eq!(settings.seed_text(), "2");
        assert_ne!(dials(&board), first);
        for mut board in [board, backward] {
            settings.start_from_typed_seed(" 1 ", &mut board).unwrap();
            assert_eq!(dials(&board), first);
        }

        let mut board = forward;
        for text in ["0", "10000", "-1", "1.5", "none", ""] {
            let refusal = settings.start_from_typed_seed(text, &mut board);
            assert!(refusal.unwrap_err().contains("from 1 to 9999"), "{text}");
        }
        assert_eq!(settings.seed_text(), "1");
        assert_eq!(dials(&board), [0.0; 16]);
        settings.start_from_typed_seed("9999", &mut board).unwrap();
        settings.start_from_next_seed(&mut board).unwrap();
        assert_eq!(dials(&board), first);
    }

    #[test]
    fn typed_settings_are_checked() {
        let mut settings = Settings::read(0.1, 500).unwrap();
        for text in ["0", "−0.1", "11", "x", ""] {
            assert!(settings.type_step_size(text).is_err(), "{text}");
        }
        for text in ["0", "-5", "5001", "2.5", ""] {
            assert!(settings.type_rounds(text).is_err(), "{text}");
        }
        assert_eq!(settings, Settings::read(0.1, 500).unwrap());
        settings.type_step_size(" 0.0125 ").unwrap();
        settings.type_rounds(" 5000 ").unwrap();
        assert_eq!(settings.step_size_text(), "0.0125");
        assert_eq!(settings.rounds(), 5000);
    }
}
