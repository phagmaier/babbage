use super::{Machine, NOTHING_TO_TURN, Settings, Training, has_a_dial_past_its_limit};
use crate::board::{Board, NodeId, PartKind};
use crate::letter_model::{
    LetterModel, Signals, chances_counted_in, count_table_error, letter_count,
};
use crate::names::{ContextCounts, SYMBOLS, pair_counts, symbol_label, symbol_name};
use crate::number_text::{score_text, told_apart, whole_number_text};
use crate::training_loop::LoopStep;
use crate::value::Value;

const MACHINE: [PartKind; 3] = [
    PartKind::LetterInput,
    PartKind::LetterLayer,
    PartKind::Softmax,
];
const RARE_SHARE: f64 = 0.01;
const BOUNCING_SHARE: f64 = 0.25;
const GAP_STEPS_PER_UNIT: f64 = 100.0;
const SAME_GAP: f64 = 1e-9;

struct LetterMachine {
    board: Board,
    layer: NodeId,
    model: LetterModel,
    examples: &'static [ContextCounts],
    guesses: Vec<Signals>,
}

impl LetterMachine {
    fn read(board: &Board) -> Result<Self, String> {
        let output = board.outputs().next().ok_or(NOTHING_TO_TURN)?;
        let parts = board.parts_behind(output);
        let kinds: Vec<PartKind> = parts.iter().map(|(_, kind)| *kind).collect();
        if [PartKind::CountTable, PartKind::Tally]
            .iter()
            .any(|kind| kinds.contains(kind))
        {
            return Err(
                "Your machine looks the counts up, so there is nothing left for Babbage to learn. \
                 Start from Letter input, so that it has to find the chances with its own dials."
                    .to_owned(),
            );
        }
        if kinds.iter().all(|kind| kind.dial_count() == 0) {
            return Err(NOTHING_TO_TURN.to_owned());
        }
        if kinds.last() == Some(&PartKind::LetterLayer) {
            return Err(
                "The Letter layer sends out scores, but the error needs chances. Put a Softmax \
                 after it."
                    .to_owned(),
            );
        }
        if kinds != MACHINE {
            return Err(format!(
                "Here Babbage can only train a machine that goes through {}, in that order. Yours \
                 uses {}.",
                titles_in_a_row(&MACHINE),
                titles_in_a_row(&kinds)
            ));
        }
        let (layer, _) = parts[1];
        Ok(Self {
            board: board.clone(),
            layer,
            model: LetterModel::with_one_layer(board.dial_settings(layer)),
            examples: pair_counts(),
            guesses: Vec::new(),
        })
    }
}

fn titles_in_a_row(kinds: &[PartKind]) -> String {
    let titles: Vec<&str> = kinds.iter().map(|kind| kind.title()).collect();
    match titles.as_slice() {
        [earlier @ .., last] if earlier.len() > 1 => format!("{}, and {last}", earlier.join(", ")),
        _ => titles.join(" and "),
    }
}

impl Machine for LetterMachine {
    fn board(&self) -> &Board {
        &self.board
    }

    fn dials(&self) -> Vec<f64> {
        self.model.dials().copied().collect()
    }

    fn set_dials(&mut self, dials: &[f64]) {
        for (dial, setting) in self.model.dials_mut().zip(dials) {
            *dial = *setting;
        }
    }

    fn place_dials(&self, board: &mut Board, dials: &[f64]) {
        for (dial, setting) in dials.iter().enumerate() {
            board.set_dial(self.layer, dial, *setting);
        }
    }

    fn guess(&mut self) {
        self.guesses = self.model.guess_every(self.examples);
    }

    fn blame_from_last_guess(&self) -> Vec<f64> {
        let blame = self.model.blame_from(self.examples, &self.guesses);
        blame.dials().copied().collect()
    }

    fn blame_now(&self) -> Vec<f64> {
        let guesses = self.model.guess_every(self.examples);
        let blame = self.model.blame_from(self.examples, &guesses);
        blame.dials().copied().collect()
    }

    fn error_now(&self) -> f64 {
        self.model.error(self.examples)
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

impl Training {
    pub fn begin_on_letters(
        board: &Board,
        order: Vec<LoopStep>,
        settings: Settings,
    ) -> Result<Self, String> {
        let machine = LetterMachine::read(board)?;
        Ok(Self::of(Box::new(machine), order, settings))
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
        } else if self.has_climbed() && (self.was_cut_short() || !self.keeps_bouncing()) {
            format!("{} {verdict}", self.climb(&kept))
        } else if self.keeps_bouncing() {
            format!(
                "The error keeps jumping up and down instead of settling, so the step size is \
                 probably too big: each step jumps past the bottom. The lowest error was {kept}. \
                 {verdict}"
            )
        } else {
            format!(
                "{fall} The error was still falling, so train again, with more rounds or a bigger \
                 step size."
            )
        }
    }

    fn keeps_bouncing(&self) -> bool {
        let late = &self.errors[self.rounds_done() * 3 / 4..];
        let rises = late.windows(2).filter(|pair| pair[1] > pair[0]).count();
        rises as f64 > late.len() as f64 * BOUNCING_SHARE
    }
}

#[cfg(test)]
mod tests {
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
        let mut board = level().empty_board();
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
        for order in [
            [Guess, Blame, Turn, Clear],
            [Guess, Clear, Blame, Turn],
            [Turn, Guess, Clear, Blame],
            [Turn, Clear, Guess, Blame],
            [Clear, Guess, Blame, Turn],
        ] {
            let training = train(&chain(&MACHINE), order, 10.0, 10_000);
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
        let trained = train(&chain(&MACHINE), ORDER, 5.0, 300);
        let mut board = trained.kept_board();
        let error = level.average_error(&board).unwrap();
        assert!((error - trained.kept.error).abs() < 1e-12);

        let layer = board.parts().nth(1).unwrap().0;
        let settings = setting_of_every_dial(&board);
        let blame = LetterMachine::read(&board).unwrap().blame_now();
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
            report(&train(&chain(&MACHINE), ORDER, 5.0, 1000)),
            "In 1000 rounds the average error went from 3.2958 to 2.4062. The count table’s is \
             2.3939. After “q”, Babbage gives “u” a chance of 0.6676, but the counts say 0.9661. \
             Every chance has to be within 0.01. Only 59 of its 47,897 examples come after “q”, so \
             the dials for it get little blame and turn slowly. The error was still falling, so \
             train again, with more rounds or a bigger step size."
        );
        assert_eq!(
            report(&train(&chain(&MACHINE), ORDER, 5.0, 20_000)),
            "In 20000 rounds the average error went from 3.2958 to 2.3948. The count table’s is \
             2.3939. Every chance is now within 0.01 of your count table. Babbage never saw the \
             table. It found the counts by turning its dials."
        );
    }

    #[test]
    fn a_step_size_that_runs_away_stops_and_keeps_the_dials_it_had() {
        let started_well = train(&chain(&MACHINE), ORDER, 5.0, 300).kept_board();
        for board in [chain(&MACHINE), started_well] {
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
    fn a_step_size_that_never_settles_is_too_big_and_leaves_dials_that_can_still_learn() {
        for rounds in [2000, 2001, 40_000] {
            let bouncing = train(&chain(&MACHINE), ORDER, 20.0, rounds);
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
