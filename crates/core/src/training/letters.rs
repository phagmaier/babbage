use super::{
    DialPlaces, Machine, NOTHING_TO_TURN, Settings, Target, Training, VISIBLE_CLIMB,
    has_a_dial_past_its_limit,
};
use crate::board::{Board, HIDDEN_NEURONS, NodeId, PartKind};
use crate::letter_model::{
    LetterModel, Signals, chances_counted_in, count_table_error, error_of, letter_count,
};
use crate::names::{
    ContextCounts, SYMBOLS, counts_after_three_letters, counts_in_few_names,
    counts_in_held_out_names, pair_counts, symbol_label, symbol_name,
};
use crate::number_text::{score_text, told_apart, whole_number_text};
use crate::training_loop::LoopStep;
use crate::value::Value;

const LETTER_MACHINE: [PartKind; 3] = [
    PartKind::LetterInput,
    PartKind::LetterLayer,
    PartKind::Softmax,
];
const NAME_MACHINE: [PartKind; 5] = [
    PartKind::ContextInput,
    PartKind::HiddenLayer,
    PartKind::Bend,
    PartKind::ScoreLayer,
    PartKind::Softmax,
];
const NAME_MACHINE_WITHOUT_BEND: [PartKind; 4] = [
    PartKind::ContextInput,
    PartKind::HiddenLayer,
    PartKind::ScoreLayer,
    PartKind::Softmax,
];
const RARE_SHARE: f64 = 0.01;
const BOUNCING_SHARE: f64 = 0.25;
const GAP_STEPS_PER_UNIT: f64 = 100.0;
const SAME_GAP: f64 = 1e-9;
const GAP_WHEN_MEMORIZED: f64 = 0.5;
const ANY_RISE: f64 = 1.0;
const FEWEST_ROUNDS_TO_BOUNCE: usize = 5;
const STILL_FALLING: &str =
    "The error was still falling, so train again, with more rounds or a bigger step size.";

#[derive(PartialEq)]
enum Newest {
    LastGuess,
    Reading,
    Neither,
}

struct LetterMachine {
    model: LetterModel,
    examples: &'static [ContextCounts],
    held_out: Option<&'static [ContextCounts]>,
    last_guess: Vec<Signals>,
    reading: Vec<Signals>,
    newest: Newest,
}

type Parts = Vec<(NodeId, PartKind)>;

impl LetterMachine {
    fn new(model: LetterModel, examples: &'static [ContextCounts]) -> Self {
        Self {
            model,
            examples,
            held_out: None,
            last_guess: Vec::new(),
            reading: Vec::new(),
            newest: Newest::Neither,
        }
    }

    fn of_one_letter(board: &Board) -> Result<(Self, Parts), String> {
        let parts = parts_that_learn(board, &LETTER_MACHINE)?;
        let model = LetterModel::with_one_layer(board.dial_settings(parts[1].0));
        Ok((Self::new(model, pair_counts()), parts))
    }

    fn of_three_letters(board: &Board) -> Result<(Self, Parts), String> {
        let parts = parts_that_learn(board, &NAME_MACHINE)?;
        let model = name_model(board, &parts);
        Ok((Self::new(model, counts_after_three_letters()), parts))
    }

    fn of_few_names(board: &Board) -> Result<(Self, Parts), String> {
        let (every_name, parts) = Self::of_three_letters(board)?;
        let few_names = Self {
            examples: counts_in_few_names(),
            held_out: Some(counts_in_held_out_names()),
            ..every_name
        };
        Ok((few_names, parts))
    }
}

pub fn trained_name_model(board: &Board) -> Option<LetterModel> {
    let parts = parts_that_learn(board, &NAME_MACHINE).ok()?;
    Some(name_model(board, &parts))
}

fn name_model(board: &Board, parts: &Parts) -> LetterModel {
    let [hidden, output] = [1, 3].map(|layer| board.dial_settings(parts[layer].0));
    LetterModel::with_two_layers(hidden, output)
}

fn parts_that_learn(board: &Board, wanted: &[PartKind]) -> Result<Parts, String> {
    let output = board.outputs().next().ok_or(NOTHING_TO_TURN)?;
    let parts = board.parts_behind(output);
    let kinds: Vec<PartKind> = parts.iter().map(|(_, kind)| *kind).collect();
    if [PartKind::CountTable, PartKind::Tally]
        .iter()
        .any(|kind| kinds.contains(kind))
    {
        return Err(format!(
            "Your machine looks the counts up, so there is nothing left for Babbage to learn. \
             Start from {}, so that it has to find the chances with its own dials.",
            wanted[0].title()
        ));
    }
    if kinds.iter().all(|kind| kind.dial_count() == 0) {
        return Err(NOTHING_TO_TURN.to_owned());
    }
    if let Some(last) = kinds.last().filter(|kind| kind.has_dial_picture()) {
        return Err(format!(
            "The {} sends out scores, but the error needs chances. Put a Softmax after it.",
            last.title()
        ));
    }
    if wanted == NAME_MACHINE && kinds == NAME_MACHINE_WITHOUT_BEND {
        return Err(
            "Your two layers have no Bend between them. Without one, they can do no more than a \
             single layer, as you saw in 2.10. Put a Bend after the Hidden layer."
                .to_owned(),
        );
    }
    if kinds != wanted {
        return Err(format!(
            "Here Babbage can only train a machine that goes through {}, in that order. Yours \
             uses {}.",
            titles_in_a_row(wanted),
            titles_in_a_row(&kinds)
        ));
    }
    Ok(parts)
}

fn titles_in_a_row(kinds: &[PartKind]) -> String {
    let titles: Vec<&str> = kinds.iter().map(|kind| kind.title()).collect();
    match titles.as_slice() {
        [earlier @ .., last] if earlier.len() > 1 => format!("{}, and {last}", earlier.join(", ")),
        _ => titles.join(" and "),
    }
}

impl Machine for LetterMachine {
    fn dials(&self) -> Vec<f64> {
        self.model.dials().copied().collect()
    }

    fn set_dials(&mut self, dials: &[f64]) {
        for (dial, setting) in self.model.dials_mut().zip(dials) {
            *dial = *setting;
        }
        self.newest = Newest::Neither;
    }

    fn guess(&mut self) {
        match self.newest {
            Newest::LastGuess => {}
            Newest::Reading => std::mem::swap(&mut self.last_guess, &mut self.reading),
            Newest::Neither => self.model.guess_every(self.examples, &mut self.last_guess),
        }
        self.newest = Newest::LastGuess;
    }

    fn blame_from_last_guess(&self) -> Vec<f64> {
        let blame = self.model.blame_from(self.examples, &self.last_guess);
        blame.dials().copied().collect()
    }

    fn blame_now(&self) -> Vec<f64> {
        let mut guesses = Vec::new();
        self.model.guess_every(self.examples, &mut guesses);
        let blame = self.model.blame_from(self.examples, &guesses);
        blame.dials().copied().collect()
    }

    fn error_now(&mut self) -> f64 {
        if self.newest == Newest::Neither {
            self.model.guess_every(self.examples, &mut self.reading);
            self.newest = Newest::Reading;
        }
        let guesses = match self.newest {
            Newest::LastGuess => &self.last_guess,
            Newest::Reading | Newest::Neither => &self.reading,
        };
        error_of(guesses, self.examples)
    }

    fn held_out_error(&self) -> Option<f64> {
        self.held_out.map(|names| self.model.error(names))
    }

    fn has_run_away(&self, error: f64) -> bool {
        error > error_of_equal_chances() && has_a_dial_past_its_limit(&self.dials())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Gap {
    letter: usize,
    next: usize,
    learned: f64,
    counted: f64,
}

impl Gap {
    fn widest(letter: usize, learned: &[f64]) -> Self {
        let counted = chances_counted_in(&pair_counts()[letter]);
        let gaps = learned
            .iter()
            .zip(counted)
            .enumerate()
            .map(|(next, (learned, counted))| Self {
                letter,
                next,
                learned: *learned,
                counted,
            });
        gaps.max_by(|first, second| first.size().total_cmp(&second.size()))
            .expect("there is a chance for every symbol")
    }

    fn size(&self) -> f64 {
        (self.learned - self.counted).abs()
    }
}

#[derive(Debug, PartialEq)]
pub struct Likeness {
    gaps: Vec<Gap>,
    largest_gap: f64,
}

impl Likeness {
    pub fn to_counts(learned: &[Value], largest_gap: f64) -> Self {
        let numbered = learned.iter().enumerate();
        Self {
            gaps: numbered
                .map(|(letter, chances)| Gap::widest(letter, chances.numbers()))
                .collect(),
            largest_gap,
        }
    }

    pub fn is_close(&self) -> bool {
        (0..self.gaps.len()).all(|letter| self.is_close_after(letter))
    }

    pub fn is_close_after(&self, letter: usize) -> bool {
        self.gaps[letter].size() <= self.largest_gap
    }

    pub fn text_after(&self, letter: usize) -> String {
        let steps = (self.gaps[letter].size() * GAP_STEPS_PER_UNIT - SAME_GAP).ceil();
        let gap = steps.max(0.0) / GAP_STEPS_PER_UNIT + 0.0;
        format!("{} {gap}", symbol_label(letter))
    }

    fn widest(&self) -> &Gap {
        self.gaps
            .iter()
            .max_by(|first, second| first.size().total_cmp(&second.size()))
            .expect("there is a gap after every symbol")
    }

    fn verdict(&self) -> String {
        if self.is_close() {
            return format!(
                "Every chance is now within {} of your count table. Babbage never saw the table. \
                 It found the counts by turning its dials.",
                self.largest_gap
            );
        }
        let gap = self.widest();
        let letter = symbol_name(gap.letter);
        let total = letter_count(pair_counts());
        let seen: f64 = pair_counts()[gap.letter].next.iter().sum();
        let rareness = if seen < total * RARE_SHARE {
            format!(
                " Only {} of its {} examples come after {letter}, so the dials for it get little \
                 blame and turn slowly.",
                whole_number_text(seen),
                whole_number_text(total)
            )
        } else {
            String::new()
        };
        format!(
            "After {letter}, Babbage gives {} a chance of {}, but the counts say {}. Every chance \
             has to be within {}.{rareness}",
            symbol_name(gap.next),
            score_text(gap.learned),
            score_text(gap.counted),
            self.largest_gap
        )
    }
}

pub fn learned_and_counted(letter: usize, learned: &Value) -> Vec<String> {
    let counted = chances_counted_in(&pair_counts()[letter]);
    let pairs = learned.numbers().iter().zip(counted);
    pairs
        .enumerate()
        .map(|(next, (learned, counted))| {
            let [learned, counted] = [*learned, counted].map(short_chance);
            format!("{} {learned}, {counted}", symbol_label(next))
        })
        .collect()
}

fn short_chance(chance: f64) -> String {
    let shown = (chance * GAP_STEPS_PER_UNIT).round() / GAP_STEPS_PER_UNIT;
    if shown == 0.0 && chance > 0.0 {
        "<0.01".to_owned()
    } else {
        shown.to_string()
    }
}

pub fn error_of_equal_chances() -> f64 {
    (SYMBOLS as f64).ln()
}

pub fn best_possible_error() -> f64 {
    count_table_error(pair_counts())
}

pub fn lowest_possible_error_on_few_names() -> f64 {
    count_table_error(counts_in_few_names())
}

pub fn error_on_names(board: &Board, names: &[ContextCounts]) -> Option<f64> {
    let parts = parts_that_learn(board, &NAME_MACHINE).ok()?;
    Some(name_model(board, &parts).error(names))
}

impl Training {
    pub fn begin_on_letters(
        board: &Board,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let (machine, parts) = LetterMachine::of_one_letter(board)?;
        let places = DialPlaces::on(board, &parts);
        Ok(Self::between_frames(
            Box::new(machine),
            places,
            order,
            settings,
        ))
    }

    pub fn begin_on_names(
        board: &Board,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let machine_and_parts = LetterMachine::of_three_letters(board)?;
        Self::begin_with_hidden_layer(board, machine_and_parts, order, settings)
    }

    pub fn begin_on_few_names(
        board: &Board,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let machine_and_parts = LetterMachine::of_few_names(board)?;
        Self::begin_with_hidden_layer(board, machine_and_parts, order, settings)
    }

    fn begin_with_hidden_layer(
        board: &Board,
        (machine, parts): (LetterMachine, Parts),
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let (hidden, kind) = parts[1];
        if board.dial_settings(hidden).iter().all(|dial| *dial == 0.0) {
            return Err(format!(
                "Every dial in your {} is at 0, so its {HIDDEN_NEURONS} Neurons all send out 0 and \
                 none of them gets any blame. Choose “New starting dials” first.",
                kind.title()
            ));
        }
        let places = DialPlaces::on(board, &parts);
        Self::on_thread(Box::new(machine), places, order, settings)
    }

    pub fn report_on_names(&self, target: &Target) -> String {
        let [kept, to_beat] = told_apart(self.kept.error, target.error);
        let one_letter = score_text(best_possible_error());
        let verdict = if self.beats(target) {
            format!(
                "That is below {to_beat}, {}. A machine that sees only one letter can never get \
                 below {one_letter}.",
                target.name
            )
        } else if self.kept.error < best_possible_error() {
            format!(
                "That already beats every machine that sees only one letter, because those can’t \
                 get below {one_letter}. Now it has to get below {to_beat}, {}.",
                target.name
            )
        } else {
            format!("It has to get below {to_beat}, {}.", target.name)
        };
        if self.rounds_done() == 0 {
            return format!(
                "Training stopped before its first round was done, so the dials are as they were, \
                 with an average error of {kept}. {verdict}"
            );
        }
        let fall = format!("{} {verdict}", self.fall(&kept));
        if self.beats(target) {
            fall
        } else if let Some(overshoot) = self.overshoot(&kept, VISIBLE_CLIMB) {
            format!("{overshoot} {verdict}")
        } else {
            format!("{fall} {STILL_FALLING}")
        }
    }

    pub fn report_on_held_out_names(&self, target: &Target) -> String {
        let [held_out, limit] = told_apart(self.kept_score(), target.error);
        let to_beat = format!("It has to get below {limit}, {}", target.name);
        if self.rounds_done() == 0 {
            return format!(
                "Training stopped before its first round was done, so the dials are as they were, \
                 with an error of {held_out} on the held-out names. {to_beat}."
            );
        }
        let [started, trained] = told_apart(self.errors[0], self.kept.error);
        let rounds = self.rounds_text();
        let fall =
            format!("In {rounds} the error on its 500 names went from {started} to {trained}.");
        if self.beats(target) {
            return format!(
                "{fall} On the held-out names, which it never trains on, it is {held_out}. That is \
                 below {limit}, {}, so what Babbage learned also works for names it has never \
                 seen.",
                target.name
            );
        }
        let on_held_out = format!("On the held-out names it is {held_out}. {to_beat} there.");
        if self.was_cut_short() {
            return format!("{} {on_held_out}", self.climb(&trained));
        }
        if self.knows_names_by_heart_after(self.kept.round) {
            return self.report_on_memorizing(&fall, &to_beat, target);
        }
        if let Some(overshoot) = self.overshoot(&trained, VISIBLE_CLIMB) {
            return format!("{overshoot} {on_held_out}");
        }
        let advice = if self.is_held_out_error_falling() {
            STILL_FALLING
        } else {
            "Train again, with more rounds."
        };
        format!("{fall} {on_held_out} {advice}")
    }

    fn report_on_memorizing(&self, fall: &str, to_beat: &str, target: &Target) -> String {
        let started = self.held_out_errors[0];
        if started >= target.error && self.knows_names_by_heart_after(0) {
            return format!(
                "Babbage already knew its 500 names by heart when this run began: its error was \
                 {} on them, but {} on the held-out names. Training on from there mostly makes \
                 that worse. {to_beat} on the held-out names, so choose “New starting dials” \
                 before you train.",
                score_text(self.errors[0]),
                score_text(started)
            );
        }
        let (lowest_round, lowest) = self.lowest_held_out_error();
        let [lowest_text, _] = told_apart(lowest, target.error);
        if lowest >= target.error {
            return format!(
                "{fall} On the held-out names it never got below {lowest_text} before Babbage \
                 began to learn its 500 names by heart. {to_beat}, so choose “New starting dials” \
                 and a smaller step size."
            );
        }
        let when = match lowest_round {
            0 => "before the first round".to_owned(),
            round => format!("after round {round}"),
        };
        let held_out = score_text(self.kept_score());
        format!(
            "{fall} On the held-out names it was lowest {when}, at {lowest_text}, and has risen to \
             {held_out} since. From there on Babbage was learning its 500 names by heart, and that \
             doesn’t help with any other name. {to_beat}, so choose “New starting dials” and train \
             for fewer rounds."
        )
    }

    fn knows_names_by_heart_after(&self, round: usize) -> bool {
        self.held_out_errors[round] - self.errors[round] > GAP_WHEN_MEMORIZED
    }

    fn is_held_out_error_falling(&self) -> bool {
        let (_, lowest) = self.lowest_held_out_error();
        let earlier = self.held_out_errors[self.kept.round * 3 / 4];
        self.kept_score() < earlier && self.kept_score() <= lowest * VISIBLE_CLIMB
    }

    fn lowest_held_out_error(&self) -> (usize, f64) {
        let up_to_kept = self.held_out_errors[..=self.kept.round].iter().copied();
        up_to_kept
            .enumerate()
            .min_by(|(_, first), (_, second)| first.total_cmp(second))
            .expect("there is an error before the first round")
    }

    pub fn report_on_letters(&self, likeness: &Likeness) -> String {
        let [kept, best] = told_apart(self.kept.error, best_possible_error());
        let verdict = likeness.verdict();
        let fall = format!(
            "{} The count table’s is {best}. {verdict}",
            self.fall(&kept)
        );
        if likeness.is_close() {
            fall
        } else if let Some(overshoot) = self.overshoot(&kept, ANY_RISE) {
            format!("{overshoot} {verdict}")
        } else {
            format!("{fall} {STILL_FALLING}")
        }
    }

    fn overshoot(&self, kept: &str, smallest_rise: f64) -> Option<String> {
        let bounces = self.keeps_bouncing(smallest_rise);
        let is_short = self.rounds_done() < FEWEST_ROUNDS_TO_BOUNCE;
        if self.has_climbed() && (self.was_cut_short() || is_short || !bounces) {
            Some(self.climb(kept))
        } else {
            bounces.then(|| self.bounce(kept))
        }
    }

    fn bounce(&self, kept: &str) -> String {
        format!(
            "The error keeps jumping up and down instead of settling, so the step size is probably \
             too big: each step jumps past the bottom. The lowest error was {kept}."
        )
    }

    fn keeps_bouncing(&self, smallest_rise: f64) -> bool {
        let late = &self.errors[self.rounds_done() * 3 / 4..];
        let rises = late
            .windows(2)
            .filter(|pair| pair[1] > pair[0] * smallest_rise)
            .count();
        rises as f64 > late.len() as f64 * BOUNCING_SHARE
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::board::Socket;
    use crate::level::Level;
    use crate::training_loop::LoopStep::{Blame, Clear, Guess, Turn};

    const IT_LEARNED_TO_COUNT: &str = include_str!("../../../../game/levels/3-09.toml");
    const ORDER: [LoopStep; 4] = [Guess, Blame, Turn, Clear];
    const TINY_NUDGE: f64 = 1e-4;
    const Q: usize = 17;

    fn level() -> Level {
        Level::parse("3-09.toml", IT_LEARNED_TO_COUNT).unwrap()
    }

    fn chain(kinds: &[PartKind]) -> Board {
        chain_on(&level(), kinds)
    }

    fn chain_on(level: &Level, kinds: &[PartKind]) -> Board {
        let mut board = level.empty_board();
        let mut last = board.inputs().next().unwrap();
        for kind in kinds {
            let node = board.add_part(*kind);
            for slot in 0..kind.input_count() {
                board.connect(last, Socket { node, slot }).unwrap();
            }
            last = node;
        }
        let node = board.outputs().next().unwrap();
        board.connect(last, Socket { node, slot: 0 }).unwrap();
        board
    }

    fn train(board: &Board, order: [LoopStep; 4], step_size: f64, rounds: usize) -> Training {
        let settings = Settings::for_letters(step_size, rounds).unwrap();
        let mut training = Training::begin_on_letters(board, order.to_vec(), settings).unwrap();
        while !training.is_over() {
            training.advance(1.0);
        }
        training
    }

    fn report(training: &Training) -> String {
        let likeness = level().likeness(&training.kept_board()).unwrap();
        training.report_on_letters(&likeness)
    }

    fn setting_of_every_dial(board: &Board) -> Vec<f64> {
        let layer = board.parts().nth(1).unwrap().0;
        board.dial_settings(layer).to_vec()
    }

    #[test]
    fn every_working_order_learns_the_count_table_from_dials_at_0() {
        for order in WORKING_ORDERS {
            let training = train(&chain(&LETTER_MACHINE), order, 10.0, 10_000);
            assert!((training.errors()[0] - 27.0_f64.ln()).abs() < 1e-12);
            assert!(training.kept.error - best_possible_error() < 0.001);
            assert!(
                training
                    .errors()
                    .is_sorted_by(|before, after| before >= after)
            );
            let message = report(&training);
            assert!(
                message.contains("within 0.01 of your count table"),
                "{message}"
            );
        }
    }

    #[test]
    fn the_wired_machine_has_the_error_and_the_blame_of_the_model_that_trains() {
        let level = level();
        let trained = train(&chain(&LETTER_MACHINE), ORDER, 5.0, 300);
        let mut board = trained.kept_board();
        let error = level.average_error(&board).unwrap();
        assert!((error - trained.kept.error).abs() < 1e-12);

        let layer = board.parts().nth(1).unwrap().0;
        let settings = setting_of_every_dial(&board);
        let blame = LetterMachine::of_one_letter(&board).unwrap().0.blame_now();
        assert_eq!((settings.len(), blame.len()), (756, 756));
        for (dial, (setting, blame)) in settings.into_iter().zip(blame).enumerate() {
            let [low, high] = [-TINY_NUDGE, TINY_NUDGE].map(|nudge| {
                board.set_dial(layer, dial, setting + nudge);
                level.average_error(&board).unwrap()
            });
            board.set_dial(layer, dial, setting);
            let slope = (high - low) / (2.0 * TINY_NUDGE);
            assert!(
                (blame - slope).abs() < 1e-9,
                "dial {dial}: {blame} is not {slope}"
            );
        }
    }

    #[test]
    fn a_report_names_the_letter_that_is_furthest_off() {
        assert_eq!(
            report(&train(&chain(&LETTER_MACHINE), ORDER, 5.0, 1000)),
            "In 1000 rounds the average error went from 3.2958 to 2.4062. The count table’s is \
             2.3939. After “q”, Babbage gives “u” a chance of 0.6676, but the counts say 0.9661. \
             Every chance has to be within 0.01. Only 59 of its 47,897 examples come after “q”, so \
             the dials for it get little blame and turn slowly. The error was still falling, so \
             train again, with more rounds or a bigger step size."
        );
        assert_eq!(
            report(&train(&chain(&LETTER_MACHINE), ORDER, 5.0, 20_000)),
            "In 20000 rounds the average error went from 3.2958 to 2.3948. The count table’s is \
             2.3939. Every chance is now within 0.01 of your count table. Babbage never saw the \
             table. It found the counts by turning its dials."
        );
    }

    #[test]
    fn a_step_size_that_runs_away_stops_and_keeps_the_dials_it_had() {
        let started_well = train(&chain(&LETTER_MACHINE), ORDER, 5.0, 300).kept_board();
        for board in [chain(&LETTER_MACHINE), started_well] {
            let before = level().average_error(&board).unwrap();
            let training = train(&board, ORDER, 50.0, 5000);
            assert!(training.rounds_done() < 100, "{}", training.rounds_done());
            let kept = level().average_error(&training.kept_board()).unwrap();
            assert!(kept <= before + 1e-12, "{kept} is worse than {before}");
            let message = report(&training);
            assert!(message.starts_with("The error ran away to "), "{message}");
            assert!(
                message.contains("back where the error was lowest"),
                "{message}"
            );
        }
    }

    #[test]
    fn a_step_size_with_small_jumps_that_never_settle_is_too_big_for_letters() {
        let message = report(&train(&chain(&LETTER_MACHINE), ORDER, 15.0, 2000));
        assert!(
            message.starts_with("The error keeps jumping up and down"),
            "{message}"
        );
    }

    #[test]
    fn a_step_size_that_never_settles_is_too_big_and_leaves_dials_that_can_still_learn() {
        for rounds in [2000, 2001, 40_000] {
            let bouncing = train(&chain(&LETTER_MACHINE), ORDER, 20.0, rounds);
            assert_eq!(bouncing.rounds_done(), rounds);
            let message = report(&bouncing);
            assert!(
                message.starts_with("The error keeps jumping up and down"),
                "{message}"
            );
            let settled = train(&bouncing.kept_board(), ORDER, 5.0, 20_000);
            assert_eq!(settled.rounds_done(), 20_000);
            assert!(report(&settled).contains("within 0.01 of your count table"));
        }
    }

    const LONGER_MEMORY: &str = include_str!("../../../../game/levels/3-10.toml");
    const WORKING_ORDERS: [[LoopStep; 4]; 5] = [
        [Guess, Blame, Turn, Clear],
        [Guess, Clear, Blame, Turn],
        [Turn, Guess, Clear, Blame],
        [Turn, Clear, Guess, Blame],
        [Clear, Guess, Blame, Turn],
    ];

    fn names_level() -> Level {
        Level::parse("3-10.toml", LONGER_MEMORY).unwrap()
    }

    fn name_board(seed: &str) -> Board {
        let mut board = chain_on(&names_level(), &NAME_MACHINE);
        let mut settings = names_level().contest.unwrap().settings;
        settings.start_from_typed_seed(seed, &mut board).unwrap();
        board
    }

    fn begin_on_names(board: &Board, order: [LoopStep; 4], size: f64, rounds: usize) -> Training {
        let settings = Settings::for_names(size, rounds).unwrap();
        Training::begin_on_names(board, order.to_vec(), settings).unwrap()
    }

    fn finish(mut training: Training) -> Training {
        while !training.is_over() {
            training.advance(0.0);
        }
        training
    }

    fn below(error: f64) -> Target {
        Target {
            error,
            name: "the limit".to_owned(),
        }
    }

    #[test]
    fn the_wired_name_machine_gives_the_chances_of_the_model_that_trains() {
        let board = finish(begin_on_names(&name_board("1"), ORDER, 2.0, 5)).kept_board();
        let (machine, _) = LetterMachine::of_three_letters(&board).unwrap();
        let input = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        for example in machine.examples {
            let letters = example.context.iter().map(|symbol| f64::from(*symbol));
            let given = BTreeMap::from([(input, Value::Letters(letters.collect()))]);
            let wired = board.evaluate(&given).remove(&output.into()).unwrap();
            let trained = machine.model.chances(&example.context);
            for (wired, trained) in wired.numbers().iter().zip(trained) {
                assert!((wired - trained).abs() < 1e-12, "{:?}", example.context);
            }
        }
    }

    #[test]
    fn blame_for_the_name_machine_matches_nudges_of_its_dials() {
        const EVERY: usize = 97;
        let (mut machine, _) = LetterMachine::of_three_letters(&name_board("1")).unwrap();
        let settings: Vec<f64> = machine.dials().iter().map(|dial| dial + 0.0031).collect();
        assert_eq!(settings.len(), 13_979);
        machine.set_dials(&settings);
        let blame = machine.blame_now();
        let mut blamed = 0;
        for dial in (0..settings.len()).step_by(EVERY) {
            let [low, high] = [-TINY_NUDGE, TINY_NUDGE].map(|nudge| {
                let mut nudged = settings.clone();
                nudged[dial] += nudge;
                machine.set_dials(&nudged);
                machine.error_now()
            });
            let slope = (high - low) / (2.0 * TINY_NUDGE);
            let gap = (blame[dial] - slope).abs();
            assert!(gap < 1e-6, "dial {dial}: {} is not {slope}", blame[dial]);
            blamed += usize::from(blame[dial].abs() > 1e-6);
        }
        assert!(blamed > 100, "{blamed}");
    }

    #[test]
    fn every_working_order_trains_names_exactly_like_plain_steps_downhill() {
        const ROUNDS: usize = 4;
        let board = name_board("3");
        let (machine, _) = LetterMachine::of_three_letters(&board).unwrap();
        let mut model = machine.model;
        let mut errors = vec![model.error(machine.examples)];
        for _ in 0..ROUNDS {
            model.train_step(machine.examples, 2.0);
            errors.push(model.error(machine.examples));
        }
        for order in WORKING_ORDERS {
            let waits_a_round = usize::from(order[0] == Turn);
            let training = finish(begin_on_names(&board, order, 2.0, ROUNDS + waits_a_round));
            assert_eq!(training.errors()[waits_a_round..], errors, "{order:?}");
        }
    }

    #[test]
    fn the_same_seed_and_settings_give_the_same_name_model_twice() {
        let runs = [(); 2].map(|()| finish(begin_on_names(&name_board("7"), ORDER, 2.0, 8)));
        assert_eq!(runs[0].rounds_done(), 8);
        assert_eq!(runs[0].errors(), runs[1].errors());
        assert_eq!(runs[0].kept, runs[1].kept);
        let other = finish(begin_on_names(&name_board("8"), ORDER, 2.0, 8));
        assert_ne!(runs[0].kept.dials, other.kept.dials);
    }

    #[test]
    fn a_thread_waits_while_nobody_looks_and_ends_when_training_is_dropped() {
        let mut training = begin_on_names(&name_board("1"), ORDER, 2.0, 5000);
        while training.rounds_done() < 2 {
            training.advance(0.0);
        }
        let seen = training.rounds_done();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(training.rounds_done(), seen);
        training.advance(0.0);
        let caught_up = training.rounds_done() - seen;
        assert!((1..20).contains(&caught_up), "{caught_up}");
        let kept = training.kept_board();
        let error = names_level().average_error(&kept).unwrap();
        assert_eq!(error, training.kept_score());
        assert_eq!(error, training.errors()[training.kept_round()]);
        drop(training);
    }

    #[test]
    fn stopping_before_the_first_round_says_that_nothing_changed() {
        let training = begin_on_names(&name_board("1"), ORDER, 2.0, 5000);
        let message = training.report_on_names(&below(2.05));
        assert!(
            message.starts_with(
                "Training stopped before its first round was done, so the dials are as they \
                 were, with an average error of 3.3041. It has to get below 2.05"
            ),
            "{message}"
        );
        assert!(!message.contains("still falling"), "{message}");
    }

    #[test]
    fn a_report_on_names_compares_with_one_letter_and_with_the_limit() {
        let falls_short = finish(begin_on_names(&name_board("1"), ORDER, 2.0, 5));
        let message = falls_short.report_on_names(&below(2.05));
        assert!(
            message.contains("It has to get below 2.05, the limit. The error was still falling"),
            "{message}"
        );
        assert!(!falls_short.beats(&below(2.05)));
        let message = falls_short.report_on_names(&below(3.29));
        assert!(
            message.ends_with(
                "That is below 3.29, the limit. A machine that sees only one letter can never \
                 get below 2.3939."
            ),
            "{message}"
        );
        let board = falls_short.kept_board();
        let ran_away = finish(begin_on_names(&board, ORDER, 100.0, 50));
        assert!(ran_away.rounds_done() < 50, "{}", ran_away.rounds_done());
        assert!(ran_away.kept_score() <= falls_short.kept_score() + 1e-12);
        let message = ran_away.report_on_names(&below(2.05));
        assert!(message.starts_with("The error ran away to "), "{message}");
        assert!(message.contains("step size is probably too big"));
    }

    #[test]
    fn a_sound_step_size_is_not_blamed_for_tiny_rises_on_the_way_down() {
        let short = finish(begin_on_names(&name_board("1"), ORDER, 2.0, 60));
        let late = &short.errors()[45..];
        assert!(late.windows(2).any(|pair| pair[1] > pair[0]));
        let message = short.report_on_names(&below(2.05));
        assert!(message.ends_with(STILL_FALLING), "{message}");
    }

    const LEARNED_OR_MEMORIZED: &str = include_str!("../../../../game/levels/3-11.toml");

    fn train_on_few_names(board: &Board, step_size: f64, rounds: usize) -> Training {
        let settings = Settings::for_names(step_size, rounds).unwrap();
        finish(Training::begin_on_few_names(board, ORDER.to_vec(), settings).unwrap())
    }

    fn limit_in_3_11() -> Target {
        let level = Level::parse("3-11.toml", LEARNED_OR_MEMORIZED).unwrap();
        below(level.error_limit().unwrap())
    }

    fn assert_says(training: &Training, expected: &[&str]) {
        let message = training.report_on_held_out_names(&limit_in_3_11());
        for part in expected {
            assert!(message.contains(part), "“{part}” is not in: {message}");
        }
    }

    #[test]
    fn held_out_names_are_guessed_after_every_round_but_never_turn_a_dial() {
        const ROUNDS: usize = 4;
        let board = name_board("3");
        let mut model = LetterMachine::of_three_letters(&board).unwrap().0.model;
        let errors_now = |model: &LetterModel| {
            [counts_in_few_names(), counts_in_held_out_names()].map(|names| model.error(names))
        };
        let mut errors = vec![errors_now(&model)];
        for _ in 0..ROUNDS {
            model.train_step(counts_in_few_names(), 2.0);
            errors.push(errors_now(&model));
        }
        let training = train_on_few_names(&board, 2.0, ROUNDS);
        let pairs = training.errors().iter().zip(training.held_out_errors());
        let seen: Vec<[f64; 2]> = pairs.map(|(error, held_out)| [*error, *held_out]).collect();
        assert_eq!(seen, errors);
        let trained: Vec<f64> = model.dials().copied().collect();
        assert_eq!(training.kept.dials, trained);
        assert_eq!(training.kept_score(), errors[ROUNDS][1]);

        let without_held_out = finish(begin_on_names(&board, ORDER, 2.0, 1));
        assert_eq!(without_held_out.held_out_errors(), &[] as &[f64]);
    }

    #[test]
    fn the_first_settings_of_3_11_memorize_and_more_rounds_do_not_help() {
        let settings = Level::parse("3-11.toml", LEARNED_OR_MEMORIZED)
            .unwrap()
            .contest
            .unwrap()
            .settings;
        let memorized = train_on_few_names(&name_board("1"), settings.step_size, settings.rounds());
        let limit = limit_in_3_11();
        let (lowest_round, lowest) = memorized.lowest_held_out_error();
        assert!((70..300).contains(&lowest_round), "{lowest_round}");
        assert!(lowest < limit.error && memorized.kept_score() > lowest + 0.3);
        assert!(memorized.kept.error < 1.5, "{}", memorized.kept.error);
        assert!(!memorized.beats(&limit));
        assert_says(
            &memorized,
            &[
                &format!(
                    "lowest after round {lowest_round}, at {}",
                    score_text(lowest)
                ),
                "learning its 500 names by heart",
                "It has to get below 2.36, the limit, so choose “New starting dials” and train for \
                 fewer rounds.",
            ],
        );
        let longer = train_on_few_names(&memorized.kept_board(), settings.step_size, 20);
        assert!(!longer.beats(&limit));
        assert_says(
            &longer,
            &[
                "already knew its 500 names by heart",
                "choose “New starting dials” before",
            ],
        );
    }

    #[test]
    fn dials_that_passed_in_3_11_are_not_called_memorized_from_the_start() {
        let passed = train_on_few_names(&name_board("1"), 2.0, 250);
        assert!(passed.beats(&limit_in_3_11()));
        let longer = train_on_few_names(&passed.kept_board(), 2.0, 120);
        assert_says(&longer, &["and has risen to 2.", "train for fewer rounds."]);
    }

    #[test]
    fn the_last_hint_of_3_11_passes_from_any_starting_dials() {
        std::thread::scope(|scope| {
            for seed in ["1", "2", "3", "4"] {
                scope.spawn(move || {
                    let training = train_on_few_names(&name_board(seed), 2.0, 150);
                    assert!(training.beats(&limit_in_3_11()), "seed {seed}");
                    assert_says(
                        &training,
                        &[
                            "In 150 rounds the error on its 500 names went from 3.",
                            "On the held-out names, which it never trains on, it is 2.",
                            "That is below 2.36, the limit",
                        ],
                    );
                });
            }
        });
    }

    #[test]
    fn every_other_way_to_miss_the_limit_in_3_11_has_its_own_report() {
        const ONLY_MORE_ROUNDS: &str = "limit there. Train again, with more rounds.";
        for (step_size, rounds, expected) in [
            (2.0, 30, STILL_FALLING),
            (2.0, 21, ONLY_MORE_ROUNDS),
            (10.0, 1, "The error climbed to "),
            (10.0, 100, "keeps jumping up and down"),
            (100.0, 50, "The error ran away to "),
            (10.0, 300, "and a smaller step size."),
        ] {
            let training = train_on_few_names(&name_board("1"), step_size, rounds);
            assert_says(&training, &[expected, "below 2.36, the limit"]);
        }
        let begin = |order: [LoopStep; 4], rounds| {
            let settings = Settings::for_names(2.0, rounds).unwrap();
            Training::begin_on_few_names(&name_board("1"), order.to_vec(), settings).unwrap()
        };
        let turned_nothing_yet = finish(begin([Turn, Guess, Clear, Blame], 1));
        assert_says(&turned_nothing_yet, &["In 1 round", ONLY_MORE_ROUNDS]);
        assert_says(
            &begin(ORDER, 1000),
            &["Training stopped before its first round was done"],
        );
    }

    #[test]
    fn a_name_machine_that_cannot_learn_is_refused_with_a_reason() {
        use PartKind::{Bend, ContextInput, HiddenLayer, ScoreLayer, Softmax};
        let level = names_level();
        let settings = Settings::for_names(2.0, 10).unwrap();
        for (kinds, reason) in [
            (
                &NAME_MACHINE[..],
                "Every dial in your Hidden layer is at 0, so its 128 Neurons all send out 0 and \
                 none of them gets any blame. Choose “New starting dials” first.",
            ),
            (
                &NAME_MACHINE_WITHOUT_BEND,
                "Your two layers have no Bend between them.",
            ),
            (
                &NAME_MACHINE[..4],
                "The Score layer sends out scores, but the error needs chances.",
            ),
            (
                &[ContextInput, HiddenLayer, Bend, Bend, ScoreLayer, Softmax],
                "Here Babbage can only train a machine that goes through Context input, Hidden \
                 layer, Bend, Score layer, and Softmax, in that order.",
            ),
        ] {
            let board = chain_on(&level, kinds);
            let attempt = Training::begin_on_names(&board, ORDER.to_vec(), settings);
            let refusal = attempt.err().unwrap();
            assert!(refusal.starts_with(reason), "{refusal}");
        }

        let mut board = level.empty_board();
        let [letters, chances] =
            [board.inputs().next(), board.outputs().next()].map(Option::unwrap);
        let [last, table] = [PartKind::Neuron, PartKind::CountTable].map(|it| board.add_part(it));
        board.set_dials(last, &[0.0, 0.0, 1.0, 0.0]);
        for (source, node) in [(letters, last), (last, table), (table, chances)] {
            board.connect(source, Socket { node, slot: 0 }).unwrap();
        }
        assert_eq!(level.average_error(&board), None);
        let attempt = Training::begin_on_names(&board, ORDER.to_vec(), settings);
        let refusal = attempt.err().unwrap();
        assert!(refusal.contains("Start from Context input"), "{refusal}");
    }

    #[test]
    fn a_machine_that_cannot_learn_from_letters_is_refused_with_a_reason() {
        use PartKind::{
            Bend, CountTable, LetterInput, LetterLayer, Log, Multiply, Softmax, Surprise,
        };
        let looks_up = "Your machine looks the counts up";
        for (kinds, reason) in [
            (&[CountTable][..], looks_up),
            (&[CountTable, Log, Softmax], looks_up),
            (&[CountTable, LetterLayer, Softmax], looks_up),
            (&[LetterInput], NOTHING_TO_TURN),
            (&[LetterInput, Softmax], NOTHING_TO_TURN),
            (
                &[LetterInput, LetterLayer],
                "The Letter layer sends out scores, but the error needs chances. Put a Softmax \
                 after it.",
            ),
            (
                &[LetterInput, LetterLayer, Bend, LetterLayer, Softmax],
                "Here Babbage can only train a machine that goes through Letter input, Letter \
                 layer, and Softmax, in that order. Yours uses Letter input, Letter layer, Bend, \
                 Letter layer, and Softmax.",
            ),
            (
                &[LetterInput, LetterLayer, Surprise],
                "Here Babbage can only",
            ),
            (
                &[LetterInput, LetterLayer, Softmax, Multiply],
                "Here Babbage can only",
            ),
        ] {
            let settings = Settings::for_letters(5.0, 10).unwrap();
            let attempt = Training::begin_on_letters(&chain(kinds), ORDER.to_vec(), settings);
            let refusal = attempt.err().unwrap();
            assert!(refusal.starts_with(reason), "{refusal}");
        }
    }

    #[test]
    fn gaps_are_never_rounded_down_to_look_close() {
        let mut learned: Vec<Value> = (0..SYMBOLS)
            .map(|letter| Value::List(chances_counted_in(&pair_counts()[letter]).to_vec()))
            .collect();
        assert!(Likeness::to_counts(&learned, 0.01).is_close());
        let Value::List(after_q) = &mut learned[Q] else {
            panic!("chances are a list");
        };
        after_q[0] += 0.0101;
        let likeness = Likeness::to_counts(&learned, 0.01);
        assert!(!likeness.is_close() && likeness.is_close_after(0));
        assert_eq!(
            [likeness.text_after(0), likeness.text_after(Q)],
            ["end 0", "q 0.02"]
        );
        let pairs = learned_and_counted(Q, &learned[Q]);
        assert_eq!(
            [&pairs[0], &pairs[1], &pairs[21]],
            ["end 0.03, 0.02", "a 0, 0", "u 0.97, 0.97"]
        );
        let tiny = Value::List(vec![0.001; SYMBOLS]);
        assert_eq!(learned_and_counted(Q, &tiny)[1], "a <0.01, 0");
    }
}
