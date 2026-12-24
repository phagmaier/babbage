use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::E;
use std::fmt;
use std::ops::Range;
use std::slice;

use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};

use crate::board::{
    Board, DIAL_LIMIT, INCOMING_BLAME, NEURON_CLUES, NUDGE, NodeId, PartKind, Signal,
    squared_error, surprise,
};
use crate::curve::{Curve, Spot};
use crate::letter_model::{
    chances_counted_in, count_table_error, letter_count, scores_counted_in, softmax,
};
use crate::mix_map::{self, Mix, MixMap};
use crate::names::{
    CONTEXT_LETTERS, ContextCounts, SYMBOLS, counts_after, counts_after_three_letters,
    counts_in_few_names, counts_in_held_out_names, pair_counts, symbol_name,
};
use crate::number_text::{number_text, numbers_told_apart, score_text};
use crate::picking::{self, Picking, PickingEntry};
use crate::random::Random;
use crate::speaking::{self, Speaking, SpeakingEntry};
use crate::training::letters::{Likeness, error_on_names, learned_and_counted};
use crate::training::{Example, Settings};
use crate::training_loop::TrainingLoop;
use crate::value::{Shape, Value};

const GENERATED_CASES: usize = 20;
const GENERATED_SEED: u64 = 1;
const GENERATED_STEPS_PER_UNIT: f64 = 2.0;
const NOISE_SEED: u64 = 2;
const NOISY_ANSWER_STEPS_PER_UNIT: f64 = 10.0;
const SHOWN_ERROR_STEPS_PER_UNIT: f64 = 100.0;
const TINY_NUDGE: f64 = 1e-4;
const TOLERANCE: f64 = 1e-6;
const BOTTOM_REACH: f64 = 0.25;
const GENERATED_BOTTOM_LIMIT: f64 = 5.0;
const SLOPE_LINE_REACH: f64 = 2.0;
const SPLIT: &str = "split";
const ANSWER: &str = "answer";
const ROADS: [&str; 2] = ["road A", "road B"];
const TOO_BIG: &str = "The numbers on your board grew too big to use.";

#[derive(Debug)]
pub struct Level {
    pub title: String,
    pub story: Vec<String>,
    pub goal: String,
    pub ending: Vec<String>,
    pub hints: [String; 3],
    pub parts: Vec<PartKind>,
    pub unlocks: Vec<PartKind>,
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
    pub training_loop: Option<TrainingLoop>,
    pub picking: Option<Picking>,
    pub speaking: Option<Speaking>,
    pub contest: Option<Contest>,
    pub map: Option<MixMap>,
    fewest_parts: usize,
    task: Task,
    cases: Vec<Vec<Value>>,
    visible_cases: usize,
    spots: Vec<Spot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Contest {
    pub rival: Option<String>,
    pub settings: Settings,
    pub has_random_start: bool,
    pub when_straight: Option<String>,
}

#[derive(Debug)]
enum Task {
    Build(Vec<PartKind>),
    BackwardSide(Vec<Blamed>),
    MatchPattern(Pattern),
    Tune {
        answers: Vec<f64>,
        error_limit: f64,
    },
    MatchCounts {
        largest_gap: f64,
    },
    LearnNames {
        error_limit: f64,
        holds_out_names: bool,
    },
    Descend {
        steps: usize,
        label: String,
        hides_slope: bool,
    },
}

impl Task {
    fn readings(&self, curve: &Curve, setting: f64) -> Vec<Value> {
        let errors = curve.errors_around_nudge(setting);
        match self {
            Self::Descend {
                hides_slope: true, ..
            } => [&[Value::Number(setting)], &errors[..]].concat(),
            Self::Descend { .. } => [setting, curve.slope_at(setting)]
                .map(Value::Number)
                .to_vec(),
            _ => errors.to_vec(),
        }
    }

    fn output_shape(&self, output: usize, inputs: &[Input]) -> Shape {
        match self {
            Self::BackwardSide(blamed) => blamed[output].shape(),
            Self::Build(parts) => match parts[output] {
                PartKind::LetterInput => Shape::List(alphabet(inputs)),
                PartKind::CountTable => Shape::List(SYMBOLS),
                PartKind::Softmax => inputs[0].shape,
                _ => Shape::Number,
            },
            Self::MatchCounts { .. } | Self::LearnNames { .. } => Shape::List(SYMBOLS),
            _ => Shape::Number,
        }
    }

    fn holds_out_names(&self) -> bool {
        matches!(
            self,
            Self::LearnNames {
                holds_out_names: true,
                ..
            }
        )
    }

    fn names_that_decide(&self) -> &'static [ContextCounts] {
        if self.holds_out_names() {
            counts_in_held_out_names()
        } else {
            counts_after_three_letters()
        }
    }
}

#[derive(Debug)]
enum Blamed {
    Input { part: PartKind, input: usize },
    NeuronDials(Range<usize>),
    SharedDial,
    Scores,
}

impl Blamed {
    fn shape(&self) -> Shape {
        match self {
            Self::NeuronDials(dials) if dials.len() > 1 => Shape::List(dials.len()),
            Self::Scores => Shape::List(SYMBOLS),
            Self::Input { .. } | Self::NeuronDials(_) | Self::SharedDial => Shape::Number,
        }
    }

    fn dial_names(&self) -> Vec<String> {
        match self {
            Self::Input { .. } | Self::Scores => Vec::new(),
            Self::NeuronDials(dials) => dials.clone().map(neuron_dial_name).collect(),
            Self::SharedDial => vec!["the dial".to_owned()],
        }
    }
}

#[derive(Debug)]
struct Pattern {
    weights: Vec<f64>,
    start: f64,
}

impl Pattern {
    fn answer(&self, case: &[Value]) -> f64 {
        let weighted = self
            .weights
            .iter()
            .zip(case.iter().flat_map(Value::numbers));
        self.start + weighted.map(|(weight, value)| weight * value).sum::<f64>()
    }
}

#[derive(Debug)]
pub struct Input {
    pub name: String,
    signal: Signal,
    shape: Shape,
    range: InputRange,
}

#[derive(Clone, Copy, Debug)]
enum InputRange {
    Between {
        lowest: f64,
        highest: f64,
        steps_per_unit: f64,
    },
    Symbols(usize),
    LastLetters,
    ChancesAfterLetters,
    ScoresAfterLetters,
}

impl Input {
    fn symbols(&self) -> Option<usize> {
        match self.range {
            InputRange::Symbols(symbols) => Some(symbols),
            InputRange::Between { .. }
            | InputRange::LastLetters
            | InputRange::ChancesAfterLetters
            | InputRange::ScoresAfterLetters => None,
        }
    }

    fn is_last_letters(&self) -> bool {
        matches!(self.range, InputRange::LastLetters)
    }

    fn letters_to_try(&self) -> Option<usize> {
        match self.range {
            InputRange::Symbols(symbols) => Some(symbols),
            InputRange::ChancesAfterLetters | InputRange::ScoresAfterLetters => Some(SYMBOLS),
            InputRange::Between { .. } | InputRange::LastLetters => None,
        }
    }

    fn value_from(&self, letter: &Value) -> Value {
        match self.range {
            InputRange::ChancesAfterLetters => PartKind::CountTable
                .outputs(slice::from_ref(letter), &[])
                .remove(0),
            InputRange::ScoresAfterLetters => {
                let counts = &pair_counts()[letter.numbers()[0] as usize];
                Value::List(scores_counted_in(counts).to_vec())
            }
            InputRange::Between { .. } | InputRange::Symbols(_) | InputRange::LastLetters => {
                letter.clone()
            }
        }
    }

    fn letter_before(&self, list: &Value) -> Option<usize> {
        (0..SYMBOLS).find(|symbol| self.value_from(&Value::Letter(*symbol as f64)) == *list)
    }

    fn describe(&self, value: &Value) -> String {
        let text = match self.range {
            InputRange::ChancesAfterLetters | InputRange::ScoresAfterLetters => {
                self.letter_before(value).map_or_else(
                    || value.text(),
                    |letter| format!("after {}", symbol_name(letter)),
                )
            }
            InputRange::Between { .. } | InputRange::Symbols(_) | InputRange::LastLetters => {
                value.text()
            }
        };
        named_value(&self.name, &text)
    }
}

fn named_value(name: &str, text: &str) -> String {
    format!("{name}\u{a0}{text}")
}

fn alphabet(inputs: &[Input]) -> usize {
    inputs.iter().find_map(Input::symbols).unwrap_or(SYMBOLS)
}

#[derive(Debug)]
pub struct Output {
    pub name: String,
    signal: Signal,
    shape: Shape,
}

#[derive(Debug, PartialEq)]
pub struct Comparison<'a> {
    pub wanted_name: &'static str,
    pub wanted: Value,
    pub output: &'a str,
    pub actual: Option<Value>,
}

impl Comparison<'_> {
    pub fn texts(&self) -> [Option<String>; 2] {
        let numbers = [Some(&self.wanted), self.actual.as_ref()].map(|it| it?.single());
        if let [Some(wanted), Some(actual)] = numbers
            && [wanted, actual].iter().all(|number| number.is_finite())
            && !agree(wanted, actual)
        {
            return numbers_told_apart(wanted, actual).map(Some);
        }
        [
            Some(self.wanted.text()),
            self.actual.as_ref().map(Value::text),
        ]
    }
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub missed: Vec<usize>,
    pub biggest_miss: Option<usize>,
    pub message: String,
}

#[derive(Debug, PartialEq)]
pub struct LevelProblem {
    file_name: String,
    line: Option<usize>,
    problem: String,
}

impl LevelProblem {
    pub(crate) fn new(file_name: &str, problem: String) -> Self {
        Self {
            file_name: file_name.to_owned(),
            line: None,
            problem,
        }
    }
}

impl fmt::Display for LevelProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "The level file {}", self.file_name)?;
        if let Some(line) = self.line {
            write!(formatter, ", line {line}")?;
        }
        write!(formatter, ": {}", self.problem)
    }
}

impl std::error::Error for LevelProblem {}

enum Miss<'a> {
    Unreached {
        output: &'a str,
        without_blame: Vec<String>,
    },
    Wrong {
        fault: Fault<'a>,
        output: String,
        expected: f64,
        actual: f64,
    },
    WrongPlaces {
        wanted: Value,
        actual: Value,
    },
    WrongChances {
        letter: usize,
        wanted: Value,
        actual: Value,
    },
    WrongShares {
        scores: Value,
        wanted: Value,
        actual: Value,
    },
    WrongScoreBlame {
        scores: Value,
        next: usize,
        wanted: Value,
        actual: Value,
    },
    NoAnswer(PartKind),
}

enum Fault<'a> {
    WrongBlame {
        input: String,
        change_for_one: f64,
        slope_from_nudge: f64,
    },
    LostRoad {
        kept: &'static str,
        lost: &'static str,
        lost_blame: f64,
    },
    WrongGuess,
    WrongResult,
    Cancelling {
        distance: f64,
        when_low: f64,
        when_high: f64,
    },
    WrongSlope,
    OffTheBottom {
        label: &'a str,
        slope: f64,
        path: Vec<f64>,
    },
    Slip(Slip),
}

type Formula = fn(&[Value]) -> f64;

#[derive(Clone, Copy)]
enum Slip {
    SignLeftAsItIs,
    SignTurnedBack,
    WeighedByItsChance,
    ChanceItself,
    DistanceFromCertain,
    OneInHowMany,
    EverySymbolAlike { letter_before: usize },
    ChanceOfTheRightLetter,
    EveryLetterGraded,
    LetterIgnored,
    SurpriseOfTheTruth,
}

impl Slip {
    fn meaning(self) -> String {
        match self {
            Self::SignLeftAsItIs => {
                "A surprise is never below 0. The logarithm of a chance is, so its sign has to be \
                 turned around."
                    .to_owned()
            }
            Self::SignTurnedBack => {
                "A surprise is never below 0, and the Surprise part has already turned the sign \
                 of the logarithm around. Your board turns it back."
                    .to_owned()
            }
            Self::WeighedByItsChance => {
                "That weighs the surprise by the letter’s chance, as an average does. But this \
                 letter really came next, so its surprise counts in full."
                    .to_owned()
            }
            Self::ChanceItself => {
                "That is the chance itself. It gets smaller the rarer a letter is, but its \
                 surprise has to get bigger."
                    .to_owned()
            }
            Self::DistanceFromCertain => {
                "That measures how far the chance is from 1, so it can never go above 1. A letter \
                 with a chance of 0.01 and one with 0.0001 would be almost equally surprising."
                    .to_owned()
            }
            Self::OneInHowMany => {
                "That is 1 ÷ chance. It is bigger for a rarer letter, but even a certain letter \
                 gets 1, and surprises like these multiply instead of adding up."
                    .to_owned()
            }
            Self::EverySymbolAlike { letter_before } => format!(
                "That counts the surprise of every symbol equally, even of those that never come \
                 after {}. Each one should count as often as its symbol comes up, so it has to be \
                 weighed by its chance.",
                symbol_name(letter_before)
            ),
            Self::ChanceOfTheRightLetter => {
                "That is the chance the letter had. It goes up when the guess gets better, but an \
                 error has to go down."
                    .to_owned()
            }
            Self::EveryLetterGraded => {
                "That adds up the surprise of every symbol. Only one of them really came next, \
                 and only its surprise counts."
                    .to_owned()
            }
            Self::LetterIgnored => {
                "That is the average surprise to expect before the letter is known. Now it is \
                 known, so only the surprise of that letter counts."
                    .to_owned()
            }
            Self::SurpriseOfTheTruth => {
                "That takes the surprise of the list that says which letter came next. What needs \
                 a grade is how surprising the letter was for the chances."
                    .to_owned()
            }
        }
    }
}

impl Miss<'_> {
    fn explanation(&self, case: usize) -> String {
        let (fault, output, expected, actual) = match self {
            Self::Unreached {
                output,
                without_blame,
            } => return unreached_meaning(output, without_blame),
            Self::WrongPlaces { wanted, actual } => {
                return format!("Case {}: {}", case + 1, places_meaning(wanted, actual));
            }
            Self::WrongChances {
                letter,
                wanted,
                actual,
            } => {
                return format!(
                    "Case {}: {}",
                    case + 1,
                    chances_meaning(*letter, wanted.numbers(), actual.numbers())
                );
            }
            Self::WrongShares {
                scores,
                wanted,
                actual,
            } => {
                let [scores, wanted, actual] = [scores, wanted, actual].map(Value::numbers);
                let meaning = shares_meaning(scores, wanted, actual);
                return format!("Case {}: {meaning}", case + 1);
            }
            Self::WrongScoreBlame {
                scores,
                next,
                wanted,
                actual,
            } => {
                let [scores, wanted, actual] = [scores, wanted, actual].map(Value::numbers);
                let meaning = score_blame_meaning(scores, *next, wanted, actual);
                return format!("Case {}: {meaning}", case + 1);
            }
            Self::NoAnswer(PartKind::Divide) => {
                return format!(
                    "Case {}: your board divides by 0 here, and no number is the answer to that.",
                    case + 1
                );
            }
            Self::NoAnswer(part) => {
                return format!(
                    "Case {}: {} gets a number below 0 here, and those have no logarithm.",
                    case + 1,
                    part.title()
                );
            }
            Self::Wrong {
                fault,
                output,
                expected,
                actual,
            } => (fault, output, expected, *actual),
        };
        let case = case + 1;
        let [expected_text, actual_text] = numbers_told_apart(*expected, actual);
        let wrong_result =
            format!("the {output} should be {expected_text}, but yours is {actual_text}.");
        let (comparison, meaning) = match fault {
            Fault::WrongBlame {
                input,
                change_for_one,
                ..
            } if agree(*expected, *change_for_one) => (
                format!(
                    "raising {input} by 1 changes the error by {expected_text}, but your board says {actual_text}."
                ),
                blame_meaning(input, *expected, actual),
            ),
            Fault::WrongBlame {
                input,
                change_for_one,
                slope_from_nudge,
            } => (
                wrong_result,
                if agree(*change_for_one, actual) {
                    format!(
                        "That is how far the error moves when {input} goes up by a whole 1, and the \
                         curve bends on the way. Blame is how steep it is right here."
                    )
                } else if agree(*slope_from_nudge, actual) {
                    format!(
                        "That is the slope from a nudge of {}. It is close, but the curve bends a \
                         little even on the way there. Blame is how steep it is right here.",
                        number_text(NUDGE)
                    )
                } else if expected.abs() <= TOLERANCE {
                    format!(
                        "A tiny nudge to {input} barely moves the error here, so it should get no blame."
                    )
                } else {
                    blame_meaning(input, *expected, actual)
                },
            ),
            Fault::LostRoad {
                kept,
                lost,
                lost_blame,
            } => (
                wrong_result,
                format!(
                    "That is only the blame from {kept}. The blame from {lost}, {}, got lost.",
                    number_text(*lost_blame)
                ),
            ),
            Fault::WrongGuess => (
                format!("the answer is {expected_text}, but your {output} is {actual_text}."),
                distance_meaning(*expected, actual),
            ),
            Fault::WrongResult => (wrong_result, distance_meaning(*expected, actual)),
            Fault::Cancelling {
                distance,
                when_low,
                when_high,
            } => (
                wrong_result,
                cancelling_meaning(*distance, *when_low, *when_high),
            ),
            Fault::WrongSlope => (wrong_result, slope_meaning(*expected, actual)),
            Fault::OffTheBottom { label, slope, path } => (
                format!(
                    "{label} from {} the dial is at {actual_text}, but the bottom is at {expected_text}.",
                    number_text(path[0])
                ),
                path_meaning(*slope, *expected, path),
            ),
            Fault::Slip(slip) => (wrong_result, slip.meaning()),
        };
        let meaning = if actual.is_finite() {
            meaning
        } else {
            TOO_BIG.to_owned()
        };
        format!("Case {case}: {comparison} {meaning}")
    }
}

fn unreached_meaning(output: &str, without_blame: &[String]) -> String {
    let consequence = match without_blame {
        [] => String::new(),
        [only] => format!(", so {only} gets no blame"),
        [others @ .., last] => format!(", so {}, and {last} get no blame", others.join(", ")),
    };
    format!("Nothing is reaching “{output}” yet{consequence}.")
}

fn places_meaning(wanted: &Value, actual: &Value) -> String {
    let holding_1 = |list: &Value| -> Vec<String> {
        let numbered = list.numbers().iter().enumerate();
        numbered
            .filter(|(_, number)| agree(1.0, **number))
            .map(|(symbol, _)| symbol_name(symbol))
            .collect()
    };
    let symbol = holding_1(wanted).join("");
    let is_switch = |number: f64| agree(0.0, number) || agree(1.0, number);
    let mut numbered = actual.numbers().iter().enumerate();
    let odd_one = numbered.find(|(_, number)| !is_switch(**number));
    let meaning = match (odd_one, &holding_1(actual)[..]) {
        (Some((_, number)), _) if !number.is_finite() => TOO_BIG.to_owned(),
        (Some((place, number)), _) => format!(
            "The place for {} is {}, but a place can only be 0 or 1.",
            symbol_name(place),
            number_text(*number)
        ),
        (None, []) => format!("No place is 1, so Babbage can’t tell that it was {symbol}."),
        (None, [only]) => {
            format!("The 1 is in the place for {only}, so Babbage would take it for {only}.")
        }
        (None, [first, second]) => format!(
            "The places for {first} and {second} are both 1, so Babbage can’t tell which it was."
        ),
        (None, [others @ .., last]) => format!(
            "The places for {}, and {last} are all 1, so Babbage can’t tell which it was.",
            others.join(", ")
        ),
    };
    format!(
        "{symbol} should become {}, but yours is {}. {meaning}",
        wanted.text(),
        actual.text()
    )
}

fn chances_meaning(letter: usize, wanted: &[f64], actual: &[f64]) -> String {
    let after = symbol_name(letter);
    let counts = &pair_counts()[letter].next;
    let counted = number_text(counts.iter().sum());
    if let Some(divisor) = shared_divisor(counts, actual) {
        if agree(1.0, divisor) {
            return format!(
                "these are still the counts after {after}, and they add up to {counted}. \
                 The chances in a list have to add up to 1."
            );
        }
        let [sum, _] = numbers_told_apart(actual.iter().sum(), 1.0);
        let [divisor, counted] = numbers_told_apart(divisor, counts.iter().sum());
        return format!(
            "your list adds up to {sum}, but the chances in a list have to add up to 1. \
             Every count was divided by {divisor}, and the counts after {after} add up to \
             {counted}."
        );
    }
    let place = furthest_off(wanted, actual);
    let [wanted_text, actual_text] = numbers_told_apart(wanted[place], actual[place]);
    format!(
        "the chance of {} after {after} should be {wanted_text}, but yours is {actual_text}. {}",
        symbol_name(place),
        usable_distance_meaning(wanted[place], actual[place])
    )
}

fn shares_meaning(scores: &[f64], wanted: &[f64], actual: &[f64]) -> String {
    if actual.iter().any(|number| !number.is_finite()) {
        return TOO_BIG.to_owned();
    }
    let [sum, total_score] = [actual, scores].map(|list| list.iter().sum::<f64>());
    let [sum_text, _] = numbers_told_apart(sum, 1.0);
    if let Some(place) = actual.iter().position(|chance| *chance < -TOLERANCE) {
        let name = symbol_name(place);
        let chance = number_text(actual[place]);
        let reason = match shared_divisor(scores, actual) {
            None => String::new(),
            Some(divisor) if agree(1.0, divisor) => {
                " Your list is still the scores themselves.".to_owned()
            }
            Some(_) if scores[place] < 0.0 => format!(
                " Its score is {}, and dividing leaves it below 0. First turn every score into a \
                 number above 0.",
                number_text(scores[place])
            ),
            Some(divisor) if agree(total_score, divisor) => format!(
                " The scores add up to {}, and dividing by that turns every sign around. First \
                 turn every score into a number above 0.",
                number_text(total_score)
            ),
            Some(divisor) => format!(
                " Every score was divided by {}, and that turns every sign around. First turn \
                 every score into a number above 0.",
                number_text(divisor)
            ),
        };
        return format!(
            "your chance of {name} is {chance}, but a chance can’t be below 0.{reason}"
        );
    }
    let amounts: Vec<f64> = scores.iter().copied().map(f64::exp).collect();
    if let Some(divisor) = shared_divisor(&amounts, actual) {
        let total = amounts.iter().sum();
        if agree(1.0, divisor) {
            return format!(
                "every number is above 0 now, but they add up to {}. The chances in a list have \
                 to add up to 1.",
                numbers_told_apart(total, 1.0)[0]
            );
        }
        let [divisor, total] = numbers_told_apart(divisor, total);
        return format!(
            "your list adds up to {sum_text}, but the chances in a list have to add up to 1. \
             Every number from Exp was divided by {divisor}, and those numbers add up to {total}."
        );
    }
    if !agree(1.0, sum) {
        return format!(
            "your list adds up to {sum_text}, but the chances in a list have to add up to 1."
        );
    }
    let place = furthest_off(wanted, actual);
    let [wanted_text, actual_text] = numbers_told_apart(wanted[place], actual[place]);
    format!(
        "the chance of {} should be {wanted_text}, but yours is {actual_text}. Your chances add up \
         to 1, but a symbol whose score is 1 higher than another’s has to be {} times as likely.",
        symbol_name(place),
        number_text(E)
    )
}

fn score_blame_meaning(scores: &[f64], next: usize, wanted: &[f64], actual: &[f64]) -> String {
    if actual.iter().any(|number| !number.is_finite()) {
        return TOO_BIG.to_owned();
    }
    let came_next = symbol_name(next);
    let truth = |place: usize| if place == next { 1.0 } else { 0.0 };
    let mut chances = scores.to_vec();
    softmax(&mut chances);
    let sends = |formula: &dyn Fn(usize) -> f64| {
        let mut places = actual.iter().enumerate();
        places.all(|(place, actual)| agree(formula(place), *actual))
    };
    if sends(&|place| -wanted[place]) {
        return format!(
            "your blame points the wrong way for every score. Raising the score of {came_next}, \
             the letter that really came next, makes the error fall, so its blame has to be below \
             0. Yours is {}.",
            number_text(actual[next])
        );
    }
    if sends(&|place| chances[place]) {
        return format!(
            "those are just the chances. {} really came next, so raising its score makes the \
             error fall, and its blame should be {}. Yours is {}.",
            capitalized(&came_next),
            number_text(wanted[next]),
            number_text(actual[next])
        );
    }
    if sends(&truth) || sends(&|place| -truth(place)) {
        return format!(
            "that only says which letter came next. The blame also depends on how likely Babbage \
             thought each symbol was, and here {came_next} had a chance of {}.",
            number_text(chances[next])
        );
    }
    if sends(&|place| scores[place] - truth(place)) {
        return "that works with the scores as they are. Blame depends on the chances that those \
                scores turn into."
            .to_owned();
    }
    let place = furthest_off(wanted, actual);
    let score = format!("the score of {}", symbol_name(place));
    let [wanted_text, actual_text] = numbers_told_apart(wanted[place], actual[place]);
    format!(
        "the blame for {score} should be {wanted_text}, but yours is {actual_text}. {}",
        blame_meaning(&score, wanted[place], actual[place])
    )
}

fn shared_divisor(amounts: &[f64], shares: &[f64]) -> Option<f64> {
    let largest = (0..amounts.len())
        .max_by(|first, second| amounts[*first].abs().total_cmp(&amounts[*second].abs()))?;
    let divisor = amounts[largest] / shares[largest];
    let mut places = amounts.iter().zip(shares);
    let is_shared_out = divisor.is_finite()
        && divisor != 0.0
        && places.all(|(amount, share)| agree(*amount, *share * divisor));
    is_shared_out.then_some(divisor)
}

fn furthest_off(wanted: &[f64], actual: &[f64]) -> usize {
    let gap = |place: &usize| (actual[*place] - wanted[*place]).abs();
    (0..wanted.len())
        .max_by(|first, second| gap(first).total_cmp(&gap(second)))
        .unwrap_or_default()
}

fn usable_distance_meaning(expected: f64, actual: f64) -> String {
    if actual.is_finite() {
        distance_meaning(expected, actual)
    } else {
        TOO_BIG.to_owned()
    }
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn cancelling_meaning(distance: f64, when_low: f64, when_high: f64) -> String {
    let [distance, when_low, when_high] = [distance, when_low, when_high].map(number_text);
    format!(
        "A guess {distance} too high gives {when_high} and one {distance} too low gives {when_low}. \
         Added up they cancel out to 0, as if both guesses were right."
    )
}

fn slope_meaning(expected: f64, actual: f64) -> String {
    let is_backwards = actual.abs() > TOLERANCE && actual.signum() != expected.signum();
    if is_backwards {
        let (change, side, claim) = if expected < 0.0 {
            ("fall", "below", "rises")
        } else {
            ("rise", "above", "falls")
        };
        format!(
            "Turning the dial up makes the error {change} here, so the slope has to be {side} 0. \
             Yours says the error {claim}."
        )
    } else if agree(expected * NUDGE, actual) {
        format!(
            "That is how far the error moves in a nudge of {}. The slope is for a turn of 1.",
            number_text(NUDGE)
        )
    } else {
        distance_meaning(expected, actual)
    }
}

fn path_meaning(slope: f64, bottom: f64, path: &[f64]) -> String {
    let first_move = path[1] - path[0];
    let crossing = path
        .windows(2)
        .position(|step| (step[0] - bottom) * (step[1] - bottom) < 0.0);
    if first_move == 0.0 {
        "The first step doesn’t move the dial at all.".to_owned()
    } else if first_move.signum() == slope.signum() {
        let (way_down, way_taken) = if slope < 0.0 {
            ("up", "down")
        } else {
            ("down", "up")
        };
        format!(
            "The slope there is {}, so the error falls when the dial goes {way_down}. \
             Your first step turned it {way_taken}.",
            number_text(slope)
        )
    } else if let Some(step) = crossing {
        format!(
            "Step {} jumped over the bottom, from {} to {}. The steps are too big to settle there.",
            step + 1,
            number_text(path[step]),
            number_text(path[step + 1])
        )
    } else {
        "The steps go the right way but are too small to get there in time.".to_owned()
    }
}

fn distance_meaning(expected: f64, actual: f64) -> String {
    let distance = number_text((actual - expected).abs());
    let side = if actual > expected { "high" } else { "low" };
    format!("That is {distance} too {side}.")
}

fn blame_meaning(input: &str, expected: f64, actual: f64) -> String {
    let is_harmless = expected.abs() <= TOLERANCE;
    if is_harmless {
        format!("Here {input} doesn’t affect the error, so it should get no blame.")
    } else if actual.abs() <= TOLERANCE {
        format!("Your board gives {input} no blame, but it does affect the error.")
    } else if actual.signum() != expected.signum() {
        let direction = if expected > 0.0 { "up" } else { "down" };
        format!("Raising {input} pushes the error {direction}, and your board says the opposite.")
    } else if actual.abs() > expected.abs() {
        format!("That is too much blame for {input}.")
    } else {
        format!("That is too little blame for {input}.")
    }
}

impl Level {
    pub fn parse(file_name: &str, text: &str) -> Result<Self, LevelProblem> {
        let level = if is_solved_without_a_board(text) {
            read_file::<BoardlessFile>(file_name, text)?.into_level()
        } else {
            read_file::<LevelFile>(file_name, text)?.into_level()
        };
        level.map_err(|problem| LevelProblem::new(file_name, problem))
    }

    pub fn has_board(&self) -> bool {
        self.training_loop.is_none() && !self.has_code()
    }

    pub fn has_code(&self) -> bool {
        self.starter().is_some()
    }

    pub fn starter(&self) -> Option<&str> {
        let picking = self.picking.as_ref().map(|lesson| &lesson.starter);
        let speaking = self.speaking.as_ref().map(|lesson| &lesson.starter);
        picking.or(speaking).map(String::as_str)
    }

    pub fn teaches_the_picker(&self) -> bool {
        self.picking
            .as_ref()
            .is_some_and(Picking::teaches_the_picker)
    }

    pub fn code_case_text(&self, case: usize) -> String {
        let picking = self.picking.as_ref().map(|lesson| lesson.case_text(case));
        let speaking = self.speaking.as_ref().map(|lesson| lesson.case_text(case));
        picking.or(speaking).unwrap_or_default()
    }

    pub fn untried_text(&self) -> &'static str {
        if self.speaking.is_some() {
            speaking::UNTRIED
        } else {
            picking::UNTRIED
        }
    }

    pub fn empty_board(&self) -> Board {
        self.board_shaped(|shape| shape)
    }

    pub fn board_with_lists_of(&self, length: usize) -> Board {
        self.board_shaped(|shape| match shape {
            Shape::Number => Shape::Number,
            Shape::List(_) => Shape::List(length),
        })
    }

    fn board_shaped(&self, reshaped: impl Fn(Shape) -> Shape) -> Board {
        let mut board = Board::default();
        for input in &self.inputs {
            board.add_input(input.signal, reshaped(input.shape));
        }
        for output in &self.outputs {
            board.add_output(output.signal, reshaped(output.shape));
        }
        board
    }

    pub fn symbols(&self) -> usize {
        alphabet(&self.inputs)
    }

    pub fn visible_cases(&self) -> usize {
        self.visible_cases
    }

    pub fn values_on(&self, board: &Board, case: usize) -> BTreeMap<NodeId, Value> {
        let values = self.cases.get(case).into_iter().flatten().cloned();
        board.inputs().zip(values).collect()
    }

    pub fn spot(&self, case: usize) -> Option<&Spot> {
        self.spots.get(case)
    }

    pub fn values_at(&self, board: &Board, case: usize, setting: f64) -> BTreeMap<NodeId, Value> {
        let readings = self
            .spot(case)
            .map(|spot| self.task.readings(&spot.curve, setting));
        board.inputs().zip(readings.into_iter().flatten()).collect()
    }

    pub fn slope_line(&self, board: &Board, case: usize, setting: f64) -> Option<[(f64, f64); 2]> {
        let curve = &self.spot(case)?.curve;
        let Task::Build(_) = self.task else {
            return None;
        };
        let readings = self.task.readings(curve, setting);
        let slope = self.first_result(board, &readings)?;
        let error = curve.error_at(setting);
        Some(
            [-SLOPE_LINE_REACH, SLOPE_LINE_REACH]
                .map(|away| (setting + away, error + slope * away)),
        )
    }

    pub fn steps_from(&self, board: &Board, case: usize, setting: f64) -> Vec<(f64, f64)> {
        let Some(spot) = self.spot(case) else {
            return Vec::new();
        };
        self.path(board, &spot.curve, setting)
            .into_iter()
            .map(|setting| (setting, spot.curve.error_at(setting)))
            .collect()
    }

    fn path(&self, board: &Board, curve: &Curve, start: f64) -> Vec<f64> {
        let Task::Descend { steps, .. } = self.task else {
            return Vec::new();
        };
        let next = |setting: &f64| {
            let readings = self.task.readings(curve, *setting);
            self.first_result(board, &readings)
        };
        std::iter::successors(Some(start), next)
            .take(steps + 1)
            .collect()
    }

    pub fn values_inside(
        &self,
        part: PartKind,
        arriving: &[Option<Value>],
        dials: &[f64],
    ) -> Vec<Option<Value>> {
        let mut remaining = dials.iter().copied();
        let ingredients = part.built_from();
        let value_for = |input: &Input| {
            let ingredient = ingredients.iter().position(|name| *name == input.name)?;
            if let Some(value) = arriving.get(ingredient) {
                return value.as_ref().map(|value| match input.shape {
                    Shape::Number if part == PartKind::Surprise => value.largest_place(),
                    Shape::Number => value.first_place(),
                    Shape::List(_) => value.clone(),
                });
            }
            Some(match input.shape {
                Shape::Number => Value::Number(remaining.next()?),
                Shape::List(length) => Value::List(remaining.by_ref().take(length).collect()),
            })
        };
        self.inputs.iter().map(value_for).collect()
    }

    pub fn takes_lists(&self) -> bool {
        self.inputs.iter().any(|input| input.shape != Shape::Number)
    }

    pub fn output_among_several(&self, part: PartKind) -> Option<&str> {
        let Task::Build(parts) = &self.task else {
            return None;
        };
        if parts.len() < 2 {
            return None;
        }
        let output = parts.iter().position(|built| *built == part)?;
        Some(&self.outputs[output].name)
    }

    pub fn case_text(&self, case: usize) -> String {
        let values = self.cases.get(case).into_iter().flatten();
        let given = self.inputs.iter().zip(values);
        let setting = self
            .spot(case)
            .filter(|_| matches!(self.task, Task::Build(_)))
            .map(|spot| named_value("setting", &number_text(spot.setting)));
        setting
            .into_iter()
            .chain(given.map(|(input, value)| input.describe(value)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn comparisons(&self, board: &Board, case: usize) -> Vec<Comparison<'_>> {
        let wanted_name = match self.task {
            Task::Build(_) => "needed",
            Task::MatchPattern(_) | Task::Tune { .. } => "answer",
            Task::LearnNames {
                holds_out_names: true,
                ..
            } => "held out",
            Task::MatchCounts { .. } | Task::LearnNames { .. } => "counted",
            Task::Descend { .. } => "bottom",
            Task::BackwardSide(_) => return Vec::new(),
        };
        if case >= self.cases.len() {
            return Vec::new();
        }
        let names = self.outputs.iter().map(|output| match &self.task {
            Task::Descend { label, .. } => label,
            _ => &output.name,
        });
        names
            .zip(self.outcomes(board, case))
            .enumerate()
            .map(|(index, (output, actual))| Comparison {
                wanted_name,
                wanted: self.expected(index, case),
                output,
                actual,
            })
            .collect()
    }

    fn outcomes(&self, board: &Board, case: usize) -> Vec<Option<Value>> {
        match (&self.task, self.spot(case)) {
            (Task::Descend { steps, .. }, Some(spot)) => {
                let path = self.path(board, &spot.curve, spot.setting);
                vec![path.get(*steps).copied().map(Value::Number)]
            }
            _ => self.results(board, &self.cases[case]).collect(),
        }
    }

    fn is_met(&self, expected: f64, actual: f64) -> bool {
        match self.task {
            Task::Descend { .. } => (actual - expected).abs() <= BOTTOM_REACH,
            _ => agree(expected, actual),
        }
    }

    pub fn error_limit(&self) -> Option<f64> {
        match self.task {
            Task::Tune { error_limit, .. } | Task::LearnNames { error_limit, .. } => {
                Some(error_limit)
            }
            _ => None,
        }
    }

    pub fn examples(&self, board: &Board) -> Vec<Example> {
        let Task::Tune { answers, .. } = &self.task else {
            return Vec::new();
        };
        let numbered = answers.iter().enumerate();
        numbered
            .map(|(case, answer)| Example {
                inputs: self.values_on(board, case),
                answer: *answer,
            })
            .collect()
    }

    pub fn is_matched_with_counts(&self) -> bool {
        matches!(self.task, Task::MatchCounts { .. })
    }

    pub fn learns_names(&self) -> bool {
        matches!(self.task, Task::LearnNames { .. })
    }

    pub fn holds_out_names(&self) -> bool {
        self.task.holds_out_names()
    }

    pub fn learns_every_name(&self) -> bool {
        self.learns_names() && !self.holds_out_names()
    }

    pub fn error_on_few_names(&self, board: &Board) -> Option<f64> {
        if !self.holds_out_names() {
            return None;
        }
        error_on_names(board, counts_in_few_names())
    }

    pub fn likeness(&self, board: &Board) -> Option<Likeness> {
        let Task::MatchCounts { largest_gap } = self.task else {
            return None;
        };
        let learned = self.chances_after_every_letter(board)?;
        Some(Likeness::to_counts(&learned, largest_gap))
    }

    pub fn learned_and_counted(&self, board: &Board, case: usize) -> Option<Vec<String>> {
        let learned = self.results(board, &self.cases[case]).next()??;
        Some(learned_and_counted(self.letter_in_case(case)?, &learned))
    }

    pub fn letter_in_case(&self, case: usize) -> Option<usize> {
        self.inputs.first()?.symbols()?;
        Some(self.cases.get(case)?[0].single()? as usize)
    }

    pub fn case_with_letter(&self, letter: usize) -> Option<usize> {
        (0..self.cases.len()).find(|case| self.letter_in_case(*case) == Some(letter))
    }

    fn chances_after_every_letter(&self, board: &Board) -> Option<Vec<Value>> {
        (0..SYMBOLS)
            .map(|letter| {
                self.results(board, &[Value::Letter(letter as f64)])
                    .next()?
            })
            .collect()
    }

    pub fn average_error(&self, board: &Board) -> Option<f64> {
        if self.is_matched_with_counts() {
            return Some(average_surprise(&self.chances_after_every_letter(board)?));
        }
        if self.learns_names() {
            return error_on_names(board, self.task.names_that_decide());
        }
        self.error_limit()?;
        let misses = self.distances(board)?;
        let total: f64 = misses.iter().map(|distance| distance.powi(2)).sum();
        Some(total / misses.len() as f64)
    }

    pub fn mix_in_case(&self, case: usize) -> Option<Mix> {
        self.map.as_ref()?.share_of(self.cases.get(case)?)
    }

    pub fn is_first_kind(&self, case: usize) -> bool {
        self.expected(0, case)
            .single()
            .is_some_and(mix_map::is_first_kind)
    }

    pub fn case_count(&self) -> usize {
        self.cases.len()
    }

    pub fn guesses_across_map(&self, board: &Board) -> Vec<f64> {
        let Some(map) = &self.map else {
            return Vec::new();
        };
        mix_map::spots()
            .into_iter()
            .map(|share| self.first_result(board, &map.case_at(share)))
            .collect::<Option<_>>()
            .unwrap_or_default()
    }

    pub fn cases_on_the_right_side(&self, board: &Board) -> Option<usize> {
        let guesses: Option<Vec<f64>> = (0..self.cases.len())
            .map(|case| self.first_result(board, &self.cases[case]))
            .collect();
        let is_right = |(case, guess): &(usize, f64)| {
            guess.is_finite() && mix_map::is_first_kind(*guess) == self.is_first_kind(*case)
        };
        Some(guesses?.into_iter().enumerate().filter(is_right).count())
    }

    fn distances(&self, board: &Board) -> Option<Vec<f64>> {
        (0..self.cases.len())
            .map(|case| {
                let guess = self.first_result(board, &self.cases[case])?;
                Some((guess - self.expected(0, case).single()?).abs())
            })
            .collect()
    }

    pub fn test(&self, board: &Board) -> Report {
        self.test_tuning(board)
            .unwrap_or_else(|| self.test_each_case(board))
    }

    fn test_tuning(&self, board: &Board) -> Option<Report> {
        let limit = self.error_limit()?;
        let error = self.average_error(board)?;
        let (error_text, limit_text) = (number_text(error), number_text(limit));
        let error_as_shown =
            (error * SHOWN_ERROR_STEPS_PER_UNIT).round() / SHOWN_ERROR_STEPS_PER_UNIT;
        if error_as_shown < limit {
            return Some(Report {
                missed: Vec::new(),
                biggest_miss: None,
                message: format!(
                    "Your average error over all {} cases is {error_text}, below the limit of {limit_text}. {}",
                    self.cases.len(),
                    self.parts_verdict(board.part_count())
                ),
            });
        }
        let distances = self.distances(board)?;
        let biggest = (0..distances.len())
            .max_by(|first, second| distances[*first].total_cmp(&distances[*second]))?;
        let miss = self.first_miss(board, biggest)?;
        Some(Report {
            missed: vec![biggest],
            biggest_miss: Some(biggest),
            message: format!(
                "Your average error is {error_text}, but it has to be below {limit_text}. The biggest miss is on the board. {}",
                miss.explanation(biggest)
            ),
        })
    }

    fn test_each_case(&self, board: &Board) -> Report {
        let misses: Vec<(usize, Miss)> = (0..self.cases.len())
            .filter_map(|case| Some((case, self.first_miss(board, case)?)))
            .collect();
        Report {
            message: misses.first().map_or_else(
                || self.praise(board.part_count()),
                |(case, miss)| miss.explanation(*case),
            ),
            missed: misses.into_iter().map(|(case, _)| case).collect(),
            biggest_miss: None,
        }
    }

    pub fn missing_wire(&self, board: &Board) -> Option<String> {
        const FIRST: usize = 0;
        let miss = self.first_miss(board, FIRST)?;
        matches!(miss, Miss::Unreached { .. }).then(|| miss.explanation(FIRST))
    }

    fn first_miss(&self, board: &Board, case: usize) -> Option<Miss<'_>> {
        self.outcomes(board, case)
            .into_iter()
            .enumerate()
            .find_map(|(output, actual)| self.miss_at(board, case, output, actual))
    }

    fn miss_at(
        &self,
        board: &Board,
        case: usize,
        output: usize,
        actual: Option<Value>,
    ) -> Option<Miss<'_>> {
        let Some(actual) = actual else {
            return Some(Miss::Unreached {
                output: &self.outputs[output].name,
                without_blame: self.dials_blamed_at(output),
            });
        };
        let wanted = self.expected(output, case);
        let mut places = wanted.numbers().iter().zip(actual.numbers()).enumerate();
        let (place, (expected, actual_here)) =
            places.find(|(_, (expected, actual))| !self.is_met(**expected, **actual))?;
        let is_usable = actual.numbers().iter().all(|number| number.is_finite());
        if !is_usable
            && let Some(node) = board.outputs().nth(output)
            && let Some(part) = board.part_without_an_answer(node, &self.values_on(board, case))
        {
            return Some(Miss::NoAnswer(part));
        }
        if let Task::Build(parts) = &self.task {
            match parts[output] {
                PartKind::LetterInput => return Some(Miss::WrongPlaces { wanted, actual }),
                PartKind::CountTable => {
                    return Some(Miss::WrongChances {
                        letter: self.cases[case][0].single()? as usize,
                        wanted,
                        actual,
                    });
                }
                PartKind::Softmax => {
                    return Some(Miss::WrongShares {
                        scores: self.cases[case][0].clone(),
                        wanted,
                        actual,
                    });
                }
                _ => {}
            }
        }
        if let Task::BackwardSide(blamed) = &self.task
            && matches!(blamed[output], Blamed::Scores)
        {
            return Some(Miss::WrongScoreBlame {
                scores: self.cases[case][0].clone(),
                next: self.cases[case][1].single()? as usize,
                wanted,
                actual,
            });
        }
        let fault = match (&self.task, self.spot(case)) {
            (Task::Descend { label, .. }, Some(spot)) => Fault::OffTheBottom {
                label,
                slope: spot.curve.slope_at(spot.setting),
                path: self.path(board, &spot.curve, spot.setting),
            },
            _ => self.fault(board, output, place, &self.cases[case], *actual_here),
        };
        Some(Miss::Wrong {
            fault,
            output: self.name_of_place(output, place),
            expected: *expected,
            actual: *actual_here,
        })
    }

    fn dials_blamed_at(&self, output: usize) -> Vec<String> {
        match &self.task {
            Task::BackwardSide(blamed) => blamed[output].dial_names(),
            _ => Vec::new(),
        }
    }

    fn name_of_place(&self, output: usize, place: usize) -> String {
        match (
            self.outputs[output].shape,
            self.dials_blamed_at(output).get(place),
        ) {
            (Shape::List(_), Some(dial)) => format!("blame for {dial}"),
            _ => self.outputs[output].name.clone(),
        }
    }

    fn results(&self, board: &Board, case: &[Value]) -> impl Iterator<Item = Option<Value>> {
        let mut values = board.evaluate(&board.inputs().zip(case.iter().cloned()).collect());
        let outputs: Vec<NodeId> = board.outputs().collect();
        outputs
            .into_iter()
            .map(move |output| values.remove(&output.into()))
    }

    fn first_result(&self, board: &Board, case: &[Value]) -> Option<f64> {
        self.results(board, case).next()??.single()
    }

    fn fault(
        &self,
        board: &Board,
        output: usize,
        place: usize,
        case: &[Value],
        actual: f64,
    ) -> Fault<'_> {
        match &self.task {
            Task::BackwardSide(blamed) => match &blamed[output] {
                Blamed::SharedDial => lost_road(case, actual)
                    .unwrap_or_else(|| self.wrong_blame(&Blamed::SharedDial, place, case)),
                blamed => self.wrong_blame(blamed, place, case),
            },
            Task::MatchPattern(_) | Task::Tune { .. } => Fault::WrongGuess,
            Task::Build(parts) if parts[output] == PartKind::Error => self
                .cancelling(board, case, actual)
                .unwrap_or(Fault::WrongResult),
            Task::Build(parts) if parts[output] == PartKind::Nudge => Fault::WrongSlope,
            Task::Build(parts) if parts[output] == PartKind::Surprise => self
                .slip_in_surprise(board)
                .map_or(Fault::WrongResult, Fault::Slip),
            Task::Build(parts) if parts[output] == PartKind::LetterError => self
                .slip_in_letter_error(board)
                .map_or(Fault::WrongResult, Fault::Slip),
            Task::Build(parts) if parts[output] == PartKind::EntropyMeter => self
                .slip_in_average(board, &case[0], actual)
                .map_or(Fault::WrongResult, Fault::Slip),
            Task::Build(_)
            | Task::Descend { .. }
            | Task::MatchCounts { .. }
            | Task::LearnNames { .. } => Fault::WrongResult,
        }
    }

    fn slip_in_surprise(&self, board: &Board) -> Option<Slip> {
        self.slip_in_every_case(
            board,
            &[
                (|case| -surprise(chance_in(case)), Slip::SignLeftAsItIs),
                (chance_in, Slip::ChanceItself),
                (|case| 1.0 - chance_in(case), Slip::DistanceFromCertain),
                (
                    |case| squared_error(chance_in(case), 1.0),
                    Slip::DistanceFromCertain,
                ),
                (|case| 1.0 / chance_in(case), Slip::OneInHowMany),
            ],
        )
    }

    fn slip_in_letter_error(&self, board: &Board) -> Option<Slip> {
        self.slip_in_every_case(
            board,
            &[
                (|case| -surprise(chance_in(case)), wrong_sign_on(board)),
                (
                    |case| chance_in(case) * surprise(chance_in(case)),
                    Slip::WeighedByItsChance,
                ),
                (chance_in, Slip::ChanceOfTheRightLetter),
                (|case| 1.0 - chance_in(case), Slip::DistanceFromCertain),
                (
                    |case| squared_error(chance_in(case), 1.0),
                    Slip::DistanceFromCertain,
                ),
                (
                    |case| case[0].numbers().iter().copied().map(surprise).sum(),
                    Slip::EveryLetterGraded,
                ),
                (
                    |case| PartKind::EntropyMeter.outputs(&case[..1], &[])[0].numbers()[0],
                    Slip::LetterIgnored,
                ),
                (
                    |case| (1.0 - chance_in(case)) * surprise(0.0),
                    Slip::SurpriseOfTheTruth,
                ),
            ],
        )
    }

    fn slip_in_every_case(&self, board: &Board, slips: &[(Formula, Slip)]) -> Option<Slip> {
        let answers_with = |formula: &Formula| {
            self.cases.iter().all(|case| {
                let actual = self.first_result(board, case);
                actual.is_some_and(|actual| agree(formula(case), actual))
            })
        };
        let (_, slip) = slips.iter().find(|(formula, _)| answers_with(formula))?;
        Some(*slip)
    }

    fn slip_in_average(&self, board: &Board, chances: &Value, actual: f64) -> Option<Slip> {
        let weighed = PartKind::EntropyMeter.outputs(slice::from_ref(chances), &[]);
        if agree(-weighed[0].single()?, actual) {
            return Some(wrong_sign_on(board));
        }
        let mut shares_of_plain_total = self.cases.iter().map(|case| {
            let surprises = case[0].numbers().iter().copied().map(surprise);
            Some(self.first_result(board, case)? / surprises.sum::<f64>())
        });
        let share = shares_of_plain_total.next()??;
        let is_same_everywhere =
            shares_of_plain_total.all(|other| other.is_some_and(|other| agree(share, other)));
        if !is_same_everywhere || share.abs() <= TOLERANCE {
            return None;
        }
        Some(Slip::EverySymbolAlike {
            letter_before: self.inputs[0].letter_before(chances)?,
        })
    }

    fn wrong_blame(&self, blamed: &Blamed, place: usize, case: &[Value]) -> Fault<'_> {
        let error_after = |nudge| self.error_after(blamed, place, case, nudge);
        let change_for = |nudge| error_after(nudge) - error_after(0.0);
        Fault::WrongBlame {
            input: match blamed {
                Blamed::Input { input, .. } => self.inputs[*input].name.clone(),
                _ => blamed.dial_names().swap_remove(place),
            },
            change_for_one: change_for(1.0),
            slope_from_nudge: change_for(NUDGE) / NUDGE,
        }
    }

    fn cancelling(&self, board: &Board, case: &[Value], actual: f64) -> Option<Fault<'_>> {
        let &[Value::Number(guess), Value::Number(answer)] = case else {
            return None;
        };
        let mirrored =
            self.first_result(board, &[2.0 * answer - guess, answer].map(Value::Number))?;
        if actual.abs() <= TOLERANCE || !agree(-actual, mirrored) {
            return None;
        }
        let (when_low, when_high) = if guess > answer {
            (mirrored, actual)
        } else {
            (actual, mirrored)
        };
        Some(Fault::Cancelling {
            distance: (guess - answer).abs(),
            when_low,
            when_high,
        })
    }

    fn expected(&self, output: usize, case_index: usize) -> Value {
        let case = &self.cases[case_index];
        let number = match &self.task {
            Task::BackwardSide(blamed) => {
                let blamed = &blamed[output];
                let blame_at =
                    |place| slope_by_nudging(|nudge| self.error_after(blamed, place, case, nudge));
                match blamed.shape() {
                    Shape::Number => blame_at(0),
                    Shape::List(length) => return Value::List((0..length).map(blame_at).collect()),
                }
            }
            Task::MatchPattern(pattern) => pattern.answer(case),
            Task::Tune { answers, .. } => answers[case_index],
            Task::Descend { .. } => self.spots[case_index].curve.bottom(),
            Task::MatchCounts { .. } => return PartKind::CountTable.outputs(case, &[]).remove(0),
            Task::LearnNames { .. } => {
                let counted = counts_after(case[0].numbers(), self.task.names_that_decide());
                let chances = counted.map_or([0.0; SYMBOLS], chances_counted_in);
                return Value::List(chances.to_vec());
            }
            Task::Build(parts) => {
                let part = parts[output];
                let ingredients = &case[..part.built_from().len()];
                let (inputs, dials) = ingredients.split_at(part.input_count());
                let dials: Vec<f64> = dials.iter().flat_map(Value::numbers).copied().collect();
                let result = part.outputs(inputs, &dials).remove(0);
                return match self.outputs[output].shape {
                    Shape::Number => result,
                    Shape::List(length) => Value::List(result.numbers()[..length].to_vec()),
                };
            }
        };
        Value::Number(number)
    }

    fn error_after(&self, blamed: &Blamed, place: usize, case: &[Value], nudge: f64) -> f64 {
        let (part, nudged_input) = match blamed {
            Blamed::Input { part, input } => (*part, *input),
            Blamed::NeuronDials(dials) => {
                return error_of_whole_neuron(case, dials.start + place, nudge);
            }
            Blamed::SharedDial => return error_on_both_roads(case, [nudge; 2]),
            Blamed::Scores => return error_of_scores(case, place, nudge),
        };
        let mut forward = Vec::new();
        let mut incoming_blame = 1.0;
        for (index, (input, value)) in self.inputs.iter().zip(case).enumerate() {
            let number = value.numbers()[0];
            match input.signal {
                Signal::Forward if index == nudged_input => {
                    forward.push(Value::Number(number + nudge));
                }
                Signal::Forward => forward.push(Value::Number(number)),
                Signal::Blame => incoming_blame = number,
            }
        }
        part.outputs(&forward, &[])[0].numbers()[0] * incoming_blame
    }

    fn praise(&self, parts_used: usize) -> String {
        let count = self.cases.len();
        let cases = match count - self.visible_cases {
            0 => format!("All {count} cases pass."),
            unseen => format!("All {count} cases pass, including {unseen} you hadn’t seen."),
        };
        let verdict = self.parts_verdict(parts_used);
        let builds_entropy_meter =
            matches!(&self.task, Task::Build(parts) if parts.contains(&PartKind::EntropyMeter));
        if !builds_entropy_meter {
            return format!("{cases} {verdict}");
        }
        format!(
            "{cases} {verdict} Over every letter in the names, the average surprise comes to {}. \
             That is the best possible score for a machine that sees only one letter.",
            score_text(count_table_error(pair_counts()))
        )
    }

    pub fn parts_verdict(&self, parts_used: usize) -> String {
        let fewest = self.fewest_parts;
        if parts_used <= fewest {
            format!("You used the fewest parts possible: {parts_used}.")
        } else {
            format!("You used {parts_used} parts. Optional goal: do it with {fewest}.")
        }
    }
}

fn wrong_sign_on(board: &Board) -> Slip {
    if board.parts().any(|(_, kind)| kind == PartKind::Log) {
        Slip::SignLeftAsItIs
    } else {
        Slip::SignTurnedBack
    }
}

fn average_surprise(chances: &[Value]) -> f64 {
    let after_letters = pair_counts().iter().zip(chances);
    let total: f64 = after_letters
        .flat_map(|(counts, chances)| counts.next.iter().zip(chances.numbers()))
        .filter(|(count, _)| **count > 0.0)
        .map(|(count, chance)| count * surprise(*chance))
        .sum();
    total / letter_count(pair_counts())
}

fn chance_in(case: &[Value]) -> f64 {
    match case {
        [chances, letter] => chances.numbers()[letter.numbers()[0] as usize],
        _ => case[0].numbers()[0],
    }
}

fn error_of_scores(case: &[Value], nudged_score: usize, nudge: f64) -> f64 {
    let mut scores = case[0].numbers().to_vec();
    scores[nudged_score] += nudge;
    let chances = PartKind::Softmax.outputs(&[Value::List(scores)], &[]);
    let guess_and_truth = [chances, case[1..].to_vec()].concat();
    PartKind::LetterError.outputs(&guess_and_truth, &[])[0].numbers()[0]
}

fn slope_by_nudging(error_after: impl Fn(f64) -> f64) -> f64 {
    (error_after(TINY_NUDGE) - error_after(-TINY_NUDGE)) / (2.0 * TINY_NUDGE)
}

fn error_on_both_roads(case: &[Value], dial_nudges: [f64; 2]) -> f64 {
    let (roads, _) = case.as_chunks::<2>();
    roads
        .iter()
        .zip(dial_nudges)
        .map(|([clue, blame_for_guess], nudge)| {
            let miss = blame_for_guess.numbers()[0] / 2.0;
            squared_error(miss + clue.numbers()[0] * nudge, 0.0)
        })
        .sum()
}

fn lost_road(case: &[Value], actual: f64) -> Option<Fault<'static>> {
    let blames = [[1.0, 0.0], [0.0, 1.0]].map(|road: [f64; 2]| {
        slope_by_nudging(|nudge| error_on_both_roads(case, road.map(|share| share * nudge)))
    });
    let kept = blames.iter().position(|blame| agree(*blame, actual))?;
    let lost = 1 - kept;
    Some(Fault::LostRoad {
        kept: ROADS[kept],
        lost: ROADS[lost],
        lost_blame: blames[lost],
    })
}

fn error_of_whole_neuron(case: &[Value], nudged_dial: usize, nudge: f64) -> f64 {
    let [clues, weights, guess, answer] = case else {
        return f64::NAN;
    };
    let guess_with =
        |dials: &[f64]| PartKind::Neuron.outputs(slice::from_ref(clues), dials)[0].numbers()[0];
    let mut dials = [weights.numbers(), &[0.0]].concat();
    dials[NEURON_CLUES] = guess.numbers()[0] - guess_with(&dials);
    dials[nudged_dial] += nudge;
    squared_error(guess_with(&dials), answer.numbers()[0])
}

fn neuron_dial_name(dial: usize) -> String {
    if dial < NEURON_CLUES {
        format!("dial {}", dial + 1)
    } else {
        "the start".to_owned()
    }
}

fn agree(expected: f64, actual: f64) -> bool {
    (actual - expected).abs() <= TOLERANCE * expected.abs().max(1.0)
}

fn read_file<File: DeserializeOwned>(file_name: &str, text: &str) -> Result<File, LevelProblem> {
    toml::from_str(text).map_err(|error| LevelProblem {
        file_name: file_name.to_owned(),
        line: error.span().map(|span| line_at(text, span.start)),
        problem: error.message().to_owned(),
    })
}

fn is_solved_without_a_board(text: &str) -> bool {
    toml::from_str::<BoardlessMark>(text).is_ok_and(|file| {
        [file.training_loop, file.picking, file.speaking]
            .iter()
            .any(Option::is_some)
    })
}

fn line_at(text: &str, position: usize) -> usize {
    text.bytes()
        .take(position)
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

#[derive(Deserialize)]
struct BoardlessMark {
    training_loop: Option<IgnoredAny>,
    picking: Option<IgnoredAny>,
    speaking: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoardlessFile {
    title: String,
    story: Vec<String>,
    goal: String,
    #[serde(default)]
    ending: Vec<String>,
    hints: [String; 3],
    training_loop: Option<TrainingLoop>,
    picking: Option<PickingEntry>,
    speaking: Option<SpeakingEntry>,
}

impl BoardlessFile {
    fn into_level(self) -> Result<Level, String> {
        let tasks = [
            self.training_loop.is_some(),
            self.picking.is_some(),
            self.speaking.is_some(),
        ];
        if tasks.iter().filter(|is_there| **is_there).count() > 1 {
            return Err("it can only have one of training_loop, picking, and speaking".to_owned());
        }
        if let Some(lesson) = &self.training_loop {
            lesson.check()?;
        }
        let picking = self.picking.map(PickingEntry::read).transpose()?;
        let speaking = self.speaking.map(SpeakingEntry::read).transpose()?;
        let visible_cases = picking.as_ref().map(Picking::visible_cases);
        let visible_cases = visible_cases.or(speaking.as_ref().map(Speaking::visible_cases));
        Ok(Level {
            title: self.title,
            story: self.story,
            goal: self.goal,
            ending: self.ending,
            hints: self.hints,
            parts: Vec::new(),
            unlocks: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            training_loop: self.training_loop,
            visible_cases: visible_cases.unwrap_or_default(),
            picking,
            speaking,
            contest: None,
            map: None,
            fewest_parts: 0,
            task: Task::Build(Vec::new()),
            cases: Vec::new(),
            spots: Vec::new(),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelFile {
    title: String,
    story: Vec<String>,
    goal: String,
    #[serde(default)]
    ending: Vec<String>,
    hints: [String; 3],
    parts: Vec<String>,
    unlocks: Vec<String>,
    fewest_parts: usize,
    builds: Option<Vec<String>>,
    backward_side_of: Option<String>,
    pattern: Option<PatternEntry>,
    error_limit: Option<f64>,
    training: Option<TrainingEntry>,
    curve: Option<CurveEntry>,
    map: Option<MapEntry>,
    shown_cases: Option<usize>,
    cases: Vec<BTreeMap<String, Value>>,
    #[serde(default)]
    inputs: Vec<InputEntry>,
    outputs: Vec<OutputEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputEntry {
    name: String,
    signal: SignalName,
    length: Option<usize>,
    symbols: Option<usize>,
    lowest: Option<f64>,
    highest: Option<f64>,
    steps_per_unit: Option<f64>,
    #[serde(default)]
    chances_after_letters: bool,
    #[serde(default)]
    scores_after_letters: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SignalName {
    Forward,
    Blame,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputEntry {
    name: String,
    blame_for: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PatternEntry {
    weights: BTreeMap<String, Value>,
    start: f64,
    #[serde(default)]
    noise: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrainingEntry {
    beats: Option<String>,
    step_size: f64,
    rounds: usize,
    #[serde(default)]
    random_start: bool,
    #[serde(default)]
    holds_out_names: bool,
    when_straight: Option<String>,
    largest_gap: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapEntry {
    corners: [String; 3],
    kinds: [String; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CurveEntry {
    answers: Vec<f64>,
    steps: Option<usize>,
    #[serde(default)]
    hides_slope: bool,
}

struct Puzzle {
    task: Task,
    inputs: Vec<Input>,
    cases: Vec<Vec<Value>>,
    visible_cases: usize,
    spots: Vec<Spot>,
}

impl LevelFile {
    fn into_level(mut self) -> Result<Level, String> {
        let parts = parts_named(&self.parts)?;
        let unlocks = parts_named(&self.unlocks)?;
        if self.outputs.is_empty() {
            return Err("there are no outputs, so there is nothing to solve".to_owned());
        }
        if self.cases.is_empty() {
            return Err("there are no cases to show".to_owned());
        }
        let puzzle = match self.curve.take() {
            Some(curve) => self.curve_puzzle(curve)?,
            None => self.board_puzzle()?,
        };
        let has_largest_gap = self.largest_gap().is_some();
        let contest = self
            .training
            .map(|training| training.read(&puzzle.task))
            .transpose()?;
        if contest.is_none() && matches!(puzzle.task, Task::LearnNames { .. }) {
            return Err("the last letters need a training table".to_owned());
        }
        let can_train = match puzzle.task {
            Task::Tune { .. } | Task::LearnNames { .. } => !has_largest_gap,
            Task::MatchCounts { .. } => true,
            _ => false,
        };
        if contest.is_some() && !can_train {
            return Err(
                "training needs a pattern and an error_limit, or only a largest_gap".to_owned(),
            );
        }
        let map = match (self.map.take(), &puzzle.task) {
            (None, _) => None,
            (Some(map), Task::Tune { answers, .. }) => Some(MixMap::read(
                map.corners,
                map.kinds,
                &puzzle.cases,
                answers,
            )?),
            (Some(_), _) => return Err("a map needs an error_limit".to_owned()),
        };

        let output_shape = |index| puzzle.task.output_shape(index, &puzzle.inputs);

        Ok(Level {
            title: self.title,
            story: self.story,
            goal: self.goal,
            ending: self.ending,
            hints: self.hints,
            parts,
            unlocks,
            outputs: self
                .outputs
                .into_iter()
                .enumerate()
                .map(|(index, output)| Output {
                    shape: output_shape(index),
                    signal: match output.blame_for {
                        Some(_) => Signal::Blame,
                        None => Signal::Forward,
                    },
                    name: output.name,
                })
                .collect(),
            inputs: puzzle.inputs,
            training_loop: None,
            picking: None,
            speaking: None,
            contest,
            map,
            fewest_parts: self.fewest_parts,
            task: puzzle.task,
            cases: puzzle.cases,
            visible_cases: puzzle.visible_cases,
            spots: puzzle.spots,
        })
    }

    fn board_puzzle(&self) -> Result<Puzzle, String> {
        let inputs = self
            .inputs
            .iter()
            .map(InputEntry::read)
            .collect::<Result<Vec<_>, _>>()?;
        let outputs = &self.outputs;
        let names = inputs.iter().map(|input| &input.name);
        refuse_repeats(names.chain(outputs.iter().map(|output| &output.name)))?;
        let mut task = match (&self.builds, &self.backward_side_of, &self.pattern) {
            (None, None, None) if let Some(largest_gap) = self.largest_gap() => {
                match_counts(largest_gap, &inputs, outputs)?
            }
            (None, None, None) if inputs.iter().any(Input::is_last_letters) => {
                learn_names(self.error_limit, self.holds_out_names(), &inputs, outputs)?
            }
            (None, None, None) if self.gives_answers() => return self.answered_puzzle(inputs),
            _ if self.shown_cases.is_some() => {
                return Err("shown_cases needs an answer in the cases".to_owned());
            }
            (Some(parts), None, None) => build(parts_named(parts)?, &inputs, outputs)?,
            (None, Some(part), None) => backward_side(part, &inputs, outputs)?,
            (None, None, Some(pattern)) => Task::MatchPattern(pattern.read(&inputs, outputs)?),
            _ => {
                return Err(
                    "it needs exactly one of builds, backward_side_of, or a pattern".to_owned(),
                );
            }
        };

        let mut cases = self
            .cases
            .iter()
            .enumerate()
            .map(|(index, case)| {
                input_values(case, &inputs)
                    .map_err(|problem| format!("case {} {problem}", index + 1))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if matches!(task, Task::LearnNames { .. }) {
            let is_unknown = |case: &Vec<Value>| {
                counts_after(case[0].numbers(), task.names_that_decide()).is_none()
            };
            if let Some(index) = cases.iter().position(is_unknown) {
                return Err(format!(
                    "case {} has letters for “{}” that never come up in the names",
                    index + 1,
                    inputs[0].name
                ));
            }
        }
        let visible_cases = cases.len();
        cases.extend(unseen_cases(&inputs, &cases));
        let noise = self.pattern.as_ref().map_or(0.0, |pattern| pattern.noise);
        task = with_error_limit(task, self.error_limit, noise, &cases)?;
        Ok(Puzzle {
            task,
            inputs,
            cases,
            visible_cases,
            spots: Vec::new(),
        })
    }

    fn largest_gap(&self) -> Option<f64> {
        self.training.as_ref()?.largest_gap
    }

    fn holds_out_names(&self) -> bool {
        let training = self.training.as_ref();
        training.is_some_and(|training| training.holds_out_names)
    }

    fn gives_answers(&self) -> bool {
        self.cases.iter().any(|case| case.contains_key(ANSWER))
    }

    fn answered_puzzle(&self, inputs: Vec<Input>) -> Result<Puzzle, String> {
        if self.outputs.len() != 1 {
            return Err("cases with answers need exactly one output".to_owned());
        }
        check_forward_only("a level with answers in its cases", &inputs, &self.outputs)?;
        let error_limit = self
            .error_limit
            .ok_or("answers in the cases need an error_limit")?;
        let visible_cases = self.shown_cases.unwrap_or(self.cases.len());
        if !(1..=self.cases.len()).contains(&visible_cases) {
            return Err(format!(
                "shown_cases needs to be from 1 to {}, the number of cases",
                self.cases.len()
            ));
        }
        let mut answers = Vec::new();
        let mut cases = Vec::new();
        for (index, case) in self.cases.iter().enumerate() {
            let in_case = |problem: String| format!("case {} {problem}", index + 1);
            let mut values = case.clone();
            let answer = values.remove(ANSWER).and_then(|answer| answer.single());
            answers.push(
                answer
                    .filter(|answer| answer.is_finite())
                    .ok_or_else(|| in_case("needs an answer that is one number".to_owned()))?,
            );
            cases.push(input_values(&values, &inputs).map_err(in_case)?);
        }
        Ok(Puzzle {
            task: Task::Tune {
                answers,
                error_limit: sound_error_limit(error_limit)?,
            },
            inputs,
            cases,
            visible_cases,
            spots: Vec::new(),
        })
    }

    fn curve_puzzle(&self, entry: CurveEntry) -> Result<Puzzle, String> {
        if !self.inputs.is_empty() {
            return Err("a curve works out its own inputs, so it can’t list any".to_owned());
        }
        if self.pattern.is_some() || self.backward_side_of.is_some() || self.error_limit.is_some() {
            return Err(
                "a curve can’t be combined with a pattern, backward_side_of, or error_limit"
                    .to_owned(),
            );
        }
        if self.outputs.len() != 1 {
            return Err("a curve needs exactly one output".to_owned());
        }
        if entry.hides_slope && entry.steps.is_none() {
            return Err("hides_slope needs a number of steps".to_owned());
        }
        let curve = Curve::read(entry.answers)?;
        let (task, inputs) = match (entry.steps, &self.builds) {
            (Some(0), _) => return Err("the curve needs at least 1 step".to_owned()),
            (Some(steps), None) => {
                let for_step = PartKind::Step.input_names();
                let names = if entry.hides_slope {
                    [&for_step[..1], PartKind::Nudge.input_names()].concat()
                } else {
                    for_step.to_vec()
                };
                let inputs: Vec<Input> = names.into_iter().map(any_number).collect();
                check_forward_only("a curve", &inputs, &self.outputs)?;
                let task = Task::Descend {
                    steps,
                    label: format!("after {steps} steps"),
                    hides_slope: entry.hides_slope,
                };
                (task, inputs)
            }
            (None, Some(parts)) if *parts == [PartKind::Nudge.name()] => {
                let inputs = PartKind::Nudge
                    .input_names()
                    .iter()
                    .copied()
                    .map(any_number);
                let inputs: Vec<Input> = inputs.collect();
                let task = build(vec![PartKind::Nudge], &inputs, &self.outputs)?;
                (task, inputs)
            }
            _ => {
                return Err(
                    "a curve needs either builds = [\"nudge\"] or a number of steps".to_owned(),
                );
            }
        };
        let spots = spots(&self.cases, &curve)?;
        Ok(Puzzle {
            cases: spots
                .iter()
                .map(|spot| task.readings(&spot.curve, spot.setting))
                .collect(),
            task,
            inputs,
            visible_cases: self.cases.len(),
            spots,
        })
    }
}

fn number_between(name: &str, limit: f64) -> Input {
    Input {
        name: name.to_owned(),
        signal: Signal::Forward,
        shape: Shape::Number,
        range: InputRange::Between {
            lowest: -limit,
            highest: limit,
            steps_per_unit: GENERATED_STEPS_PER_UNIT,
        },
    }
}

fn any_number(name: &str) -> Input {
    number_between(name, f64::MAX)
}

fn spots(cases: &[BTreeMap<String, Value>], curve: &Curve) -> Result<Vec<Spot>, String> {
    let setting = number_between("setting", DIAL_LIMIT);
    let bottom = number_between("bottom", GENERATED_BOTTOM_LIMIT);
    let asked = [setting];
    let mut spots = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let values = input_values(case, &asked)
            .map_err(|problem| format!("case {} {problem}", index + 1))?;
        let setting = values[0].numbers()[0];
        if setting.abs() > DIAL_LIMIT {
            return Err(format!(
                "case {} has a setting out of the dial’s reach",
                index + 1
            ));
        }
        spots.push(Spot {
            setting,
            curve: curve.clone(),
        });
    }
    let [setting] = asked;
    spots.extend(
        generated_cases(&[setting, bottom])
            .iter()
            .map(|values| Spot {
                setting: values[0].numbers()[0],
                curve: curve.with_bottom(values[1].numbers()[0]),
            }),
    );
    Ok(spots)
}

impl TrainingEntry {
    fn read(self, task: &Task) -> Result<Contest, String> {
        let learns_names = matches!(task, Task::LearnNames { .. });
        if self.holds_out_names && !learns_names {
            return Err("only training on the last letters can have holds_out_names".to_owned());
        }
        let has_rival = self.beats.is_some() || self.when_straight.is_some();
        if learns_names && (has_rival || !self.random_start) {
            return Err(
                "training on the last letters needs random_start, and can’t have beats or \
                 when_straight"
                    .to_owned(),
            );
        }
        let has_other_goal =
            self.beats.is_some() || self.random_start || self.when_straight.is_some();
        if self.largest_gap.is_some() && has_other_goal {
            return Err(
                "training with a largest_gap can’t have beats, random_start, or when_straight"
                    .to_owned(),
            );
        }
        let read_settings = match self.largest_gap {
            Some(_) => Settings::for_letters,
            None if learns_names => Settings::for_names,
            None => Settings::read,
        };
        Ok(Contest {
            rival: self.beats,
            settings: read_settings(self.step_size, self.rounds)?,
            has_random_start: self.random_start,
            when_straight: self.when_straight,
        })
    }
}

impl InputEntry {
    fn read(&self) -> Result<Input, String> {
        let name = self.name.clone();
        let has_length_or_steps = self.length.is_some() || self.steps_per_unit.is_some();
        let steps_per_unit = self.steps_per_unit.unwrap_or(GENERATED_STEPS_PER_UNIT);
        if !(steps_per_unit.is_finite() && steps_per_unit > 0.0) {
            return Err(format!("“{name}” needs a steps_per_unit above 0"));
        }
        let after_letters = match (self.chances_after_letters, self.scores_after_letters) {
            (false, false) => None,
            (true, false) => Some((InputRange::ChancesAfterLetters, "chances")),
            (false, true) => Some((InputRange::ScoresAfterLetters, "scores")),
            (true, true) => {
                return Err(format!(
                    "“{name}” can’t hold both the chances and the scores after a letter"
                ));
            }
        };
        let range = match (self.symbols, self.lowest, self.highest) {
            (None, None, None) if !has_length_or_steps && let Some((range, _)) = after_letters => {
                range
            }
            _ if let Some((_, held)) = after_letters => {
                return Err(format!(
                    "“{name}” holds the {held} after a letter, so it can’t have symbols, a length, lowest, highest, or steps_per_unit"
                ));
            }
            (Some(SYMBOLS), None, None)
                if self.length == Some(CONTEXT_LETTERS) && self.steps_per_unit.is_none() =>
            {
                InputRange::LastLetters
            }
            (Some(symbols), None, None) if !has_length_or_steps => {
                if !(2..=SYMBOLS).contains(&symbols) {
                    return Err(format!("“{name}” needs from 2 to {SYMBOLS} symbols"));
                }
                InputRange::Symbols(symbols)
            }
            (Some(_), ..) => {
                return Err(format!(
                    "“{name}” is a letter, so it can’t have a length, lowest, highest, or steps_per_unit. Only the last {CONTEXT_LETTERS} letters, with all {SYMBOLS} symbols, can have a length"
                ));
            }
            (None, Some(lowest), Some(highest))
                if lowest.is_finite() && highest.is_finite() && lowest < highest =>
            {
                InputRange::Between {
                    lowest,
                    highest,
                    steps_per_unit,
                }
            }
            _ => {
                return Err(format!(
                    "“{name}” needs a lowest value below its highest value"
                ));
            }
        };
        if self.length == Some(0) {
            return Err(format!("“{name}” needs a length of at least 1"));
        }
        Ok(Input {
            name,
            shape: match range {
                InputRange::ChancesAfterLetters | InputRange::ScoresAfterLetters => {
                    Shape::List(SYMBOLS)
                }
                InputRange::Between { .. } | InputRange::Symbols(_) | InputRange::LastLetters => {
                    self.length.map_or(Shape::Number, Shape::List)
                }
            },
            signal: match self.signal {
                SignalName::Forward => Signal::Forward,
                SignalName::Blame => Signal::Blame,
            },
            range,
        })
    }
}

impl OutputEntry {
    fn blamed_input(&self, inputs: &[Input]) -> Result<usize, String> {
        let Some(blamed) = &self.blame_for else {
            return Err(format!("“{}” needs a blame_for", self.name));
        };
        inputs
            .iter()
            .position(|input| input.signal == Signal::Forward && input.name == *blamed)
            .ok_or_else(|| {
                format!(
                    "“{}” wants the blame for “{blamed}”, which is not a forward input",
                    self.name
                )
            })
    }

    fn blamed_dials(&self) -> Result<Blamed, String> {
        match self.blame_for.as_deref() {
            Some("dials") => Ok(Blamed::NeuronDials(0..NEURON_CLUES)),
            Some("start") => Ok(Blamed::NeuronDials(NEURON_CLUES..NEURON_CLUES + 1)),
            _ => Err(format!(
                "“{}” needs a blame_for that is either dials or start",
                self.name
            )),
        }
    }
}

impl PatternEntry {
    fn read(&self, inputs: &[Input], outputs: &[OutputEntry]) -> Result<Pattern, String> {
        if outputs.len() != 1 {
            return Err("a pattern needs exactly one output".to_owned());
        }
        check_forward_only("a pattern", inputs, outputs)?;
        if !self.start.is_finite() {
            return Err("the pattern needs an ordinary number for its start".to_owned());
        }
        if !(self.noise.is_finite() && self.noise >= 0.0) {
            return Err("the pattern needs a noise of 0 or more".to_owned());
        }
        Ok(Pattern {
            weights: input_values(&self.weights, inputs)
                .map_err(|problem| format!("the pattern {problem}"))?
                .iter()
                .flat_map(Value::numbers)
                .copied()
                .collect(),
            start: self.start,
        })
    }
}

fn with_error_limit(
    task: Task,
    error_limit: Option<f64>,
    noise: f64,
    cases: &[Vec<Value>],
) -> Result<Task, String> {
    match (task, error_limit) {
        (Task::MatchPattern(pattern), Some(error_limit)) => Ok(Task::Tune {
            answers: noisy_answers(&pattern, noise, cases),
            error_limit: sound_error_limit(error_limit)?,
        }),
        (task @ Task::LearnNames { .. }, _) => Ok(task),
        (_, Some(_)) => Err("an error_limit needs a pattern".to_owned()),
        (_, None) if noise > 0.0 => {
            Err("a pattern with noise can’t be matched, so it needs an error_limit".to_owned())
        }
        (task, None) => Ok(task),
    }
}

fn sound_error_limit(error_limit: f64) -> Result<f64, String> {
    if error_limit.is_finite() && error_limit > 0.0 {
        Ok(error_limit)
    } else {
        Err("the error_limit needs to be above 0".to_owned())
    }
}

fn noisy_answers(pattern: &Pattern, noise: f64, cases: &[Vec<Value>]) -> Vec<f64> {
    let mut random = Random::from_seed(NOISE_SEED);
    cases
        .iter()
        .map(|case| {
            let answer = pattern.answer(case) + random.between(-noise, noise);
            (answer * NOISY_ANSWER_STEPS_PER_UNIT).round() / NOISY_ANSWER_STEPS_PER_UNIT
        })
        .collect()
}

fn check_forward_only(what: &str, inputs: &[Input], outputs: &[OutputEntry]) -> Result<(), String> {
    if outputs.iter().any(|output| output.blame_for.is_some()) {
        return Err(format!("{what} needs outputs without a blame_for"));
    }
    if inputs.iter().any(|input| input.signal == Signal::Blame) {
        return Err(format!("{what} can only use forward inputs"));
    }
    Ok(())
}

fn refuse_lists(what: &str, inputs: &[Input]) -> Result<(), String> {
    match inputs.iter().find(|input| input.shape != Shape::Number) {
        Some(input) => Err(format!(
            "{what} can only use single numbers, but “{}” is a list",
            input.name
        )),
        None => Ok(()),
    }
}

fn match_counts(
    largest_gap: f64,
    inputs: &[Input],
    outputs: &[OutputEntry],
) -> Result<Task, String> {
    check_forward_only("a level with a largest_gap", inputs, outputs)?;
    let has_only_a_letter = inputs.len() == 1 && inputs[0].symbols() == Some(SYMBOLS);
    if !has_only_a_letter || outputs.len() != 1 {
        return Err(format!(
            "a largest_gap needs one input with {SYMBOLS} symbols and one output"
        ));
    }
    if !(largest_gap > 0.0 && largest_gap < 1.0) {
        return Err("the largest_gap needs to be between 0 and 1".to_owned());
    }
    Ok(Task::MatchCounts { largest_gap })
}

fn learn_names(
    error_limit: Option<f64>,
    holds_out_names: bool,
    inputs: &[Input],
    outputs: &[OutputEntry],
) -> Result<Task, String> {
    check_forward_only("a level with the last letters", inputs, outputs)?;
    if inputs.len() != 1 || outputs.len() != 1 {
        return Err("the last letters need to be the only input, with one output".to_owned());
    }
    let error_limit = error_limit.ok_or("the last letters need an error_limit")?;
    Ok(Task::LearnNames {
        error_limit: sound_error_limit(error_limit)?,
        holds_out_names,
    })
}

fn build(parts: Vec<PartKind>, inputs: &[Input], outputs: &[OutputEntry]) -> Result<Task, String> {
    check_forward_only("building a part", inputs, outputs)?;
    if parts.len() != outputs.len() {
        return Err(format!(
            "builds needs one part for each output, not {} for {}",
            parts.len(),
            outputs.len()
        ));
    }
    for part in &parts {
        check_ingredients(*part, inputs)?;
    }
    let used = parts.iter().map(|part| part.built_from().len()).max();
    if let Some(unused) = inputs.get(used.unwrap_or_default()) {
        return Err(format!("no part here is built from “{}”", unused.name));
    }
    Ok(Task::Build(parts))
}

fn check_ingredients(part: PartKind, inputs: &[Input]) -> Result<(), String> {
    let name = part.name();
    let needed = part.built_from();
    if needed.is_empty() {
        return Err(format!("“{name}” is not a part a level can ask for"));
    }
    let given = inputs.iter().take(needed.len());
    if !given
        .map(|input| input.name.as_str())
        .eq(needed.iter().copied())
    {
        return Err(format!(
            "“{name}” needs these inputs in this order: {}",
            needed.join(", ")
        ));
    }
    if part == PartKind::LetterInput && inputs[0].symbols().is_none() {
        return Err(format!("“{name}” needs an input with symbols"));
    }
    let letter = match part {
        PartKind::CountTable => Some(&inputs[0]),
        PartKind::LetterError => Some(&inputs[1]),
        _ => None,
    };
    if letter.is_some_and(|letter| letter.symbols() != Some(SYMBOLS)) {
        return Err(format!(
            "“{name}” needs an input with all {SYMBOLS} symbols"
        ));
    }
    if part == PartKind::Surprise {
        refuse_lists(&format!("“{name}”"), &inputs[..1])?;
    }
    if part == PartKind::EntropyMeter && !matches!(inputs[0].range, InputRange::ChancesAfterLetters)
    {
        return Err(format!(
            "“{name}” needs an input with chances_after_letters"
        ));
    }
    let (arriving, dials) = inputs[..needed.len()].split_at(part.input_count());
    let shapes: Vec<_> = arriving.iter().map(|input| Some(input.shape)).collect();
    part.output_shapes(&shapes)
        .map_err(|conflict| conflict.to_string())?;
    let dial_count: usize = dials
        .iter()
        .map(|input| match input.shape {
            Shape::Number => 1,
            Shape::List(length) => length,
        })
        .sum();
    if dial_count != part.dial_count() {
        return Err(format!(
            "“{name}” has {} dials, but these inputs give it {dial_count}",
            part.dial_count()
        ));
    }
    Ok(())
}

fn backward_side(name: &str, inputs: &[Input], outputs: &[OutputEntry]) -> Result<Task, String> {
    if name == SPLIT {
        check_shared_dial(inputs, outputs)?;
        return Ok(Task::BackwardSide(vec![Blamed::SharedDial]));
    }
    let part = part_named(name)?;
    if part == PartKind::LetterError {
        check_scores_and_letter(inputs, outputs)?;
        return Ok(Task::BackwardSide(vec![Blamed::Scores]));
    }
    let blamed = if part == PartKind::Neuron {
        check_whole_machine(inputs)?;
        let blamed = outputs.iter().map(OutputEntry::blamed_dials);
        blamed.collect::<Result<_, _>>()?
    } else {
        let blamed = outputs
            .iter()
            .map(|output| {
                let input = output.blamed_input(inputs)?;
                Ok(Blamed::Input { part, input })
            })
            .collect::<Result<_, String>>()?;
        refuse_lists("a backward side", inputs)?;
        check_signals(part, inputs)?;
        blamed
    };
    Ok(Task::BackwardSide(blamed))
}

fn check_shared_dial(inputs: &[Input], outputs: &[OutputEntry]) -> Result<(), String> {
    let needed = [
        ("clue A", Signal::Forward),
        ("blame for guess A", Signal::Blame),
        ("clue B", Signal::Forward),
        ("blame for guess B", Signal::Blame),
    ];
    let given = inputs
        .iter()
        .map(|input| (input.name.as_str(), input.signal));
    if !given.eq(needed) {
        return Err(
            "the backward side of “split” needs these inputs in this order: clue A, blame for guess A, clue B, blame for guess B"
                .to_owned(),
        );
    }
    refuse_lists("the backward side of “split”", inputs)?;
    match outputs {
        [only] if only.blame_for.as_deref() == Some("dial") => Ok(()),
        _ => Err(
            "the backward side of “split” needs exactly one output, with a blame_for that is dial"
                .to_owned(),
        ),
    }
}

fn check_scores_and_letter(inputs: &[Input], outputs: &[OutputEntry]) -> Result<(), String> {
    let is_sound = match inputs {
        [scores, letter] => {
            [scores, letter]
                .map(|input| input.name.as_str())
                .eq(PartKind::LetterErrorBackward.input_names())
                && [scores, letter]
                    .iter()
                    .all(|input| input.signal == Signal::Forward)
                && scores.shape == Shape::List(SYMBOLS)
                && letter.symbols() == Some(SYMBOLS)
        }
        _ => false,
    };
    if !is_sound {
        return Err(format!(
            "the backward side of “letter_error” needs these forward inputs in this order: scores, a list of {SYMBOLS}, and next letter, with all {SYMBOLS} symbols"
        ));
    }
    match outputs {
        [only] if only.blame_for.as_deref() == Some("scores") => Ok(()),
        _ => Err(
            "the backward side of “letter_error” needs exactly one output, with a blame_for that is scores"
                .to_owned(),
        ),
    }
}

fn check_whole_machine(inputs: &[Input]) -> Result<(), String> {
    let list = Shape::List(NEURON_CLUES);
    let needed = [
        ("clues", list),
        ("dials", list),
        ("guess", Shape::Number),
        ("answer", Shape::Number),
    ];
    let given = inputs
        .iter()
        .map(|input| (input.name.as_str(), input.shape));
    if given.eq(needed) && inputs.iter().all(|input| input.signal == Signal::Forward) {
        return Ok(());
    }
    Err(format!(
        "the backward side of “neuron” needs these forward inputs in this order: clues and dials, each {list}, then guess and answer"
    ))
}

fn part_named(name: &str) -> Result<PartKind, String> {
    PartKind::from_name(name).ok_or_else(|| format!("there is no part called “{name}”"))
}

fn parts_named(names: &[String]) -> Result<Vec<PartKind>, String> {
    names.iter().map(|name| part_named(name)).collect()
}

fn refuse_repeats<'a>(names: impl Iterator<Item = &'a String>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(format!("two inputs or outputs are called “{name}”"));
        }
    }
    Ok(())
}

fn check_signals(part: PartKind, inputs: &[Input]) -> Result<(), String> {
    let name = part.name();
    let backward = part.backward_side();
    let Some(backward) = backward.filter(|side| side.is_built_by_player()) else {
        return Err(format!("“{name}” has no backward side to build"));
    };
    let ingredients = backward.built_from();
    let count = |signal| inputs.iter().filter(|input| input.signal == signal).count();
    let (forward, blame) = (count(Signal::Forward), count(Signal::Blame));
    let forward_needed = part.input_count();
    let blame_needed = usize::from(ingredients.contains(&INCOMING_BLAME));
    if (forward, blame) != (forward_needed, blame_needed) {
        return Err(format!(
            "the backward side of “{name}” needs {forward_needed} forward inputs and {blame_needed} for blame, not {forward} and {blame}"
        ));
    }
    let is_given = |ingredient: &&str| inputs.iter().any(|input| input.name == **ingredient);
    match ingredients.iter().find(|ingredient| !is_given(ingredient)) {
        Some(missing) => Err(format!(
            "the backward side of “{name}” needs an input called “{missing}”"
        )),
        None => Ok(()),
    }
}

fn input_values(values: &BTreeMap<String, Value>, inputs: &[Input]) -> Result<Vec<Value>, String> {
    if let Some(name) = values
        .keys()
        .find(|name| !inputs.iter().any(|input| input.name == **name))
    {
        return Err(format!("gives a value for “{name}”, which is not an input"));
    }
    inputs
        .iter()
        .map(|input| {
            let (name, needed) = (&input.name, input.shape);
            let Some(value) = values.get(name) else {
                return Err(format!("has no value for “{name}”"));
            };
            match (value, input.letters_to_try()) {
                (Value::Letter(symbol), Some(symbols)) if *symbol >= symbols as f64 => {
                    return Err(format!(
                        "needs one of the first {symbols} symbols for “{name}”"
                    ));
                }
                (Value::Number(_) | Value::List(_), Some(_)) => {
                    return Err(format!("needs a letter for “{name}”"));
                }
                (Value::Letters(_), _) if input.is_last_letters() => {}
                (_, _) if input.is_last_letters() => {
                    return Err(format!("needs {CONTEXT_LETTERS} letters for “{name}”"));
                }
                (Value::Letters(_), _) => {
                    return Err(format!("needs {needed} for “{name}”, not several letters"));
                }
                (Value::Letter(_), None) => {
                    return Err(format!("needs {needed} for “{name}”, not a letter"));
                }
                _ => {}
            }
            let value = input.value_from(value);
            let given = value.shape();
            if given != needed {
                return Err(format!("needs {needed} for “{name}”, not {given}"));
            }
            if !value.numbers().iter().all(|number| number.is_finite()) {
                return Err(format!("needs ordinary numbers for “{name}”"));
            }
            Ok(value)
        })
        .collect()
}

fn unseen_cases(inputs: &[Input], seen: &[Vec<Value>]) -> Vec<Vec<Value>> {
    let [only] = inputs else {
        return generated_cases(inputs);
    };
    if only.is_last_letters() {
        return Vec::new();
    }
    let Some(letters) = only.letters_to_try() else {
        return generated_cases(inputs);
    };
    (0..letters)
        .map(|letter| vec![only.value_from(&Value::Letter(letter as f64))])
        .filter(|case| !seen.contains(case))
        .collect()
}

fn generated_cases(inputs: &[Input]) -> Vec<Vec<Value>> {
    let mut random = Random::from_seed(GENERATED_SEED);
    (0..GENERATED_CASES)
        .map(|_| {
            inputs
                .iter()
                .map(|input| generated_value(input, &mut random))
                .collect()
        })
        .collect()
}

fn generated_value(input: &Input, random: &mut Random) -> Value {
    if let Some(letters) = input.letters_to_try() {
        let letter = Value::Letter(random.between(0.0, letters as f64).floor());
        return input.value_from(&letter);
    }
    let InputRange::Between {
        lowest,
        highest,
        steps_per_unit,
    } = input.range
    else {
        unreachable!("letters are generated above");
    };
    let mut number = || {
        let value = random.between(lowest, highest);
        (value * steps_per_unit).round() / steps_per_unit
    };
    match input.shape {
        Shape::Number => Value::Number(number()),
        Shape::List(length) => Value::List((0..length).map(|_| number()).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Outlet, Socket};
    use crate::letter_model::chances_counted_in;
    use crate::names::spell;

    const BLAME_THE_INPUTS: &str = include_str!("../../../game/levels/2-04.toml");
    const ONE_DIAL: &str = include_str!("../../../game/levels/1-01.toml");
    const A_HEAD_START: &str = include_str!("../../../game/levels/1-02.toml");
    const HOW_WRONG: &str = include_str!("../../../game/levels/1-03.toml");
    const THE_WHOLE_PILE: &str = include_str!("../../../game/levels/1-04.toml");
    const MORE_CLUES: &str = include_str!("../../../game/levels/1-05.toml");
    const BUNDLES: &str = include_str!("../../../game/levels/1-06.toml");
    const TUNE_IT_BY_HAND: &str = include_str!("../../../game/levels/1-07.toml");
    const WHICH_WAY_IS_DOWN: &str = include_str!("../../../game/levels/2-01.toml");
    const HOW_BIG_A_STEP: &str = include_str!("../../../game/levels/2-02.toml");
    const SLOPES_AND_STEPS: &str = include_str!("../../../game/levels/skip-2-01-and-2-02.toml");
    const PASS_IT_ON: &str = include_str!("../../../game/levels/2-03.toml");
    const WHERE_BLAME_BEGINS: &str = include_str!("../../../game/levels/2-05.toml");
    const THE_CHAIN: &str = include_str!("../../../game/levels/2-06.toml");
    const TWO_ROADS: &str = include_str!("../../../game/levels/2-07.toml");
    const LETTERS_IN: &str = include_str!("../../../game/levels/3-01.toml");
    const WHAT_COMES_NEXT: &str = include_str!("../../../game/levels/3-02.toml");
    const SURPRISE: &str = include_str!("../../../game/levels/3-04.toml");
    const BEST_POSSIBLE_SCORE: &str = include_str!("../../../game/levels/3-05.toml");
    const SURPRISE_AND_ENTROPY: &str = include_str!("../../../game/levels/skip-3-04-and-3-05.toml");
    const SCORES_TO_CHANCES: &str = include_str!("../../../game/levels/3-06.toml");
    const GRADE_THE_GUESS: &str = include_str!("../../../game/levels/3-07.toml");
    const BLAME_THE_SCORES: &str = include_str!("../../../game/levels/3-08.toml");
    const A: usize = 0;
    const B: usize = 1;
    const BLAME: usize = 2;

    fn blame_the_inputs() -> Level {
        Level::parse("2-04.toml", BLAME_THE_INPUTS).unwrap()
    }

    fn with_only_the_first_case() -> Level {
        let mut level = blame_the_inputs();
        level.cases.drain(1..level.visible_cases);
        level.visible_cases = 1;
        level
    }

    fn combine(board: &mut Board, kind: PartKind, sources: [impl Into<Outlet>; 2]) -> NodeId {
        let part = board.add_part(kind);
        for (slot, source) in sources.into_iter().enumerate() {
            board.connect(source, Socket { node: part, slot }).unwrap();
        }
        part
    }

    fn deliver(board: &mut Board, source: impl Into<Outlet>, output: usize) {
        let node = board.outputs().nth(output).unwrap();
        board.connect(source, Socket { node, slot: 0 }).unwrap();
    }

    fn one_dial_machine(level: &Level) -> (Board, NodeId) {
        let mut board = level.empty_board();
        let seconds = board.inputs().next().unwrap();
        let dial = board.add_part(PartKind::Dial);
        let product = combine(&mut board, PartKind::Multiply, [seconds, dial]);
        deliver(&mut board, product, 0);
        (board, dial)
    }

    fn wired(level: &Level, for_a: (PartKind, [usize; 2]), for_b: (PartKind, [usize; 2])) -> Board {
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        for (output, (kind, sources)) in [for_a, for_b].into_iter().enumerate() {
            let part = combine(&mut board, kind, sources.map(|index| inputs[index]));
            deliver(&mut board, part, output);
        }
        board
    }

    #[test]
    fn the_right_wiring_passes_and_meets_the_optional_goal() {
        let level = blame_the_inputs();
        let mut board = wired(
            &level,
            (PartKind::Multiply, [B, BLAME]),
            (PartKind::Multiply, [BLAME, A]),
        );
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.starts_with("All 24 cases pass"));
        assert!(report.message.contains("fewest parts possible: 2"));

        board.add_part(PartKind::Add);
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("You used 3 parts"));
    }

    #[test]
    fn an_add_in_place_of_a_multiply_fails_with_the_case_and_both_values() {
        let level = blame_the_inputs();
        let board = wired(
            &level,
            (PartKind::Add, [B, BLAME]),
            (PartKind::Multiply, [A, BLAME]),
        );
        let report = level.test(&board);
        assert_eq!(report.missed[0], 0);
        assert_eq!(
            report.message,
            "Case 1: raising a by 1 changes the error by 10, but your board says 7. \
             That is too little blame for a."
        );
    }

    #[test]
    fn wiring_that_only_fits_the_visible_case_fails_on_a_generated_one() {
        let level = with_only_the_first_case();
        let mut board = level.empty_board();
        let [a, b, blame] = [A, B, BLAME].map(|index| board.inputs().nth(index).unwrap());
        let lucky = combine(&mut board, PartKind::Add, [a, b]);
        let lucky = combine(&mut board, PartKind::Add, [lucky, blame]);
        deliver(&mut board, lucky, 0);
        let honest = combine(&mut board, PartKind::Multiply, [a, blame]);
        deliver(&mut board, honest, 1);

        let report = level.test(&board);
        let first = report.missed[0];
        assert!(first >= level.visible_cases());
        assert!(report.message.starts_with(&format!("Case {}:", first + 1)));
        assert_eq!(
            level.case_text(0),
            "a\u{a0}3, b\u{a0}5, incoming blame\u{a0}2"
        );
    }

    #[test]
    fn an_output_with_nothing_wired_to_it_is_named() {
        let level = blame_the_inputs();
        let report = level.test(&level.empty_board());
        assert_eq!(report.missed.len(), 24);
        assert_eq!(report.message, "Nothing is reaching “blame for a” yet.");
    }

    #[test]
    fn each_kind_of_miss_is_explained() {
        let explanations = [
            (10.0, 12.0, "too much blame"),
            (-10.0, -7.0, "too little blame"),
            (10.0, -10.0, "pushes the error up"),
            (-10.0, 10.0, "pushes the error down"),
            (0.0, 3.0, "should get no blame"),
            (3.0, 0.0, "does affect the error"),
            (3.0, f64::INFINITY, "too big"),
            (3.0, f64::NAN, "too big"),
        ];
        for (expected, actual, meaning) in explanations {
            assert!(!agree(expected, actual));
            let miss = Miss::Wrong {
                fault: Fault::WrongBlame {
                    input: "a".to_owned(),
                    change_for_one: expected,
                    slope_from_nudge: expected,
                },
                output: "blame for a".to_owned(),
                expected,
                actual,
            };
            let explanation = miss.explanation(4);
            assert!(explanation.starts_with("Case 5:"));
            assert!(explanation.contains(meaning), "{explanation}");
        }
    }

    #[test]
    fn nudging_matches_the_product_rule_on_every_case() {
        let level = blame_the_inputs();
        for case in 0..level.cases.len() {
            let number = |index: usize| level.cases[case][index].single().unwrap();
            let nudged = |output| level.expected(output, case).single().unwrap();
            assert!(agree(number(B) * number(BLAME), nudged(0)));
            assert!(agree(number(A) * number(BLAME), nudged(1)));
        }
    }

    fn with_backward_part(level: &Level, kind: PartKind) -> Board {
        let mut board = level.empty_board();
        let node = board.add_part(kind);
        for (slot, name) in kind.built_from().iter().enumerate() {
            let input = level.inputs.iter().position(|input| input.name == *name);
            let source = board.inputs().nth(input.unwrap()).unwrap();
            board.connect(source, Socket { node, slot }).unwrap();
        }
        for slot in 0..kind.output_count() {
            deliver(&mut board, Outlet { node, slot }, slot);
        }
        board
    }

    #[test]
    fn every_backward_part_solves_the_level_that_builds_it() {
        for (text, kind) in [
            (PASS_IT_ON, PartKind::AddBackward),
            (BLAME_THE_INPUTS, PartKind::MultiplyBackward),
            (WHERE_BLAME_BEGINS, PartKind::ErrorBackward),
        ] {
            let level = Level::parse("2-04.toml", text).unwrap();
            assert_eq!(level.unlocks, [kind]);
            assert_eq!(level.test(&with_backward_part(&level, kind)).missed, []);
        }
    }

    #[test]
    fn two_wires_pass_blame_back_through_add() {
        let level = Level::parse("2-03.toml", PASS_IT_ON).unwrap();
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        for output in [0, 1] {
            deliver(&mut board, inputs[BLAME], output);
        }
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 0"));

        deliver(&mut board, inputs[A], 0);
        assert_eq!(
            level.test(&board).message,
            "Case 1: raising a by 1 changes the error by 2, but your board says 3. \
             That is too much blame for a."
        );
    }

    #[test]
    fn doubling_the_miss_builds_the_first_blame() {
        let level = Level::parse("2-05.toml", WHERE_BLAME_BEGINS).unwrap();
        let mut board = level.empty_board();
        let miss = difference(&mut board, 0);
        deliver(&mut board, miss, 0);
        assert_eq!(
            level.test(&board).message,
            "Case 1: the blame for guess should be 6, but yours is 3. That is too little blame for guess."
        );
        let doubled = scaled(&mut board, miss, 2.0);
        deliver(&mut board, doubled, 0);
        assert_eq!(level.test(&board).missed, []);

        let several = with_one_part(&level, PartKind::SeveralDials, &[2.0, -1.0, -1.0]);
        let report = level.test(&several);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 1"));
    }

    #[test]
    fn each_kind_of_wrong_first_blame_is_explained() {
        let explanations = [
            (
                6.0,
                7.0,
                7.0,
                "when guess goes up by a whole 1, and the curve bends",
            ),
            (
                0.0,
                1.0,
                1.0,
                "when guess goes up by a whole 1, and the curve bends",
            ),
            (
                0.0,
                1.0,
                3.0,
                "barely moves the error here, so it should get no blame",
            ),
            (
                -6.0,
                -5.0,
                6.0,
                "Raising guess pushes the error down, and your board says the opposite",
            ),
            (
                6.0,
                7.0,
                0.0,
                "gives guess no blame, but it does affect the error",
            ),
        ];
        for (expected, change_for_one, actual, meaning) in explanations {
            let miss = Miss::Wrong {
                fault: Fault::WrongBlame {
                    input: "guess".to_owned(),
                    change_for_one,
                    slope_from_nudge: expected + NUDGE,
                },
                output: "blame for guess".to_owned(),
                expected,
                actual,
            };
            let explanation = miss.explanation(0);
            assert!(explanation.starts_with("Case 1: the blame for guess should be"));
            assert!(explanation.contains(meaning), "{explanation}");
        }
        let level = Level::parse("2-05.toml", WHERE_BLAME_BEGINS).unwrap();
        let mut board = level.empty_board();
        let miss = difference(&mut board, 0);
        let doubled = scaled(&mut board, miss, 2.0);
        let extra = board.add_part(PartKind::Dial);
        let sum = combine(&mut board, PartKind::Add, [doubled, extra]);
        deliver(&mut board, sum, 0);
        for (setting, meaning) in [
            (1.0, "by a whole 1"),
            (0.1, "the slope from a nudge of 0.1"),
        ] {
            board.turn_dial(extra, 0, setting);
            let message = level.test(&board).message;
            assert!(message.contains(meaning), "{message}");
        }
    }

    #[test]
    fn passing_an_input_along_in_2_5_is_never_mistaken_for_a_whole_step() {
        let level = Level::parse("2-05.toml", WHERE_BLAME_BEGINS).unwrap();
        for (input, meaning) in [(0, "too much blame"), (1, "too little blame")] {
            let mut board = level.empty_board();
            let source = board.inputs().nth(input).unwrap();
            deliver(&mut board, source, 0);
            let message = level.test(&board).message;
            assert!(message.contains(meaning), "{message}");
        }
    }

    const CLUES: usize = 0;
    const DIALS: usize = 1;
    const GUESS: usize = 2;
    const ANSWER: usize = 3;
    const FOR_DIALS: usize = 0;
    const FOR_START: usize = 1;

    fn outlet(node: NodeId, slot: usize) -> Outlet {
        Outlet { node, slot }
    }

    struct Chain {
        level: Level,
        board: Board,
        inputs: Vec<NodeId>,
        first_blame: NodeId,
    }

    impl Chain {
        fn new() -> Self {
            let level = Level::parse("2-06.toml", THE_CHAIN).unwrap();
            let mut board = level.empty_board();
            let inputs: Vec<NodeId> = board.inputs().collect();
            let ends = [inputs[GUESS], inputs[ANSWER]];
            let first_blame = combine(&mut board, PartKind::ErrorBackward, ends);
            Self {
                level,
                board,
                inputs,
                first_blame,
            }
        }

        fn add(&mut self, kind: PartKind, sources: &[Outlet]) -> NodeId {
            let node = self.board.add_part(kind);
            for (slot, source) in sources.iter().enumerate() {
                self.board.connect(*source, Socket { node, slot }).unwrap();
            }
            node
        }

        fn wire_every_part(&mut self) -> [NodeId; 3] {
            let sum = self.add(PartKind::AddBackward, &[self.first_blame.into()]);
            let total = self.add(PartKind::TotalBackward, &[outlet(sum, 0)]);
            let sources = [
                self.inputs[CLUES].into(),
                self.inputs[DIALS].into(),
                total.into(),
            ];
            let products = self.add(PartKind::MultiplyBackward, &sources);
            deliver(&mut self.board, outlet(products, 1), FOR_DIALS);
            deliver(&mut self.board, outlet(sum, 1), FOR_START);
            [sum, total, products]
        }

        fn message(&self) -> String {
            self.level.test(&self.board).message
        }
    }

    #[test]
    fn the_wired_chain_the_shortest_chain_and_the_fast_neuron_match_nudges_of_every_dial() {
        let mut wired = Chain::new();
        wired.wire_every_part();

        let mut shortest = Chain::new();
        let blame = shortest.first_blame;
        let total = shortest.add(PartKind::TotalBackward, &[blame.into()]);
        let sources = [shortest.inputs[CLUES].into(), total.into()];
        let for_dials = shortest.add(PartKind::Multiply, &sources);
        deliver(&mut shortest.board, for_dials, FOR_DIALS);
        deliver(&mut shortest.board, blame, FOR_START);

        let mut fast = Chain::new();
        let sources = [fast.inputs[CLUES].into(), fast.first_blame.into()];
        let neuron = fast.add(PartKind::NeuronBackward, &sources);
        for output in [FOR_DIALS, FOR_START] {
            deliver(&mut fast.board, outlet(neuron, output), output);
        }

        for chain in [&wired, &shortest, &fast] {
            assert_eq!(chain.level.test(&chain.board).missed, []);
        }
        assert!(wired.message().contains("Optional goal: do it with 3"));
        assert!(shortest.message().contains("fewest parts possible: 3"));
        let unlocks = [PartKind::TotalBackward, PartKind::NeuronBackward];
        assert_eq!(wired.level.unlocks, unlocks);
    }

    #[test]
    fn nudging_the_whole_machine_matches_the_chain_rule_on_every_case() {
        let level = Chain::new().level;
        for (index, case) in level.cases.iter().enumerate() {
            let number = |input: usize| case[input].single().unwrap();
            let blame = 2.0 * (number(GUESS) - number(ANSWER));
            let for_dials = level.expected(FOR_DIALS, index);
            assert_eq!(for_dials.shape(), Shape::List(3));
            for (clue, nudged) in case[CLUES].numbers().iter().zip(for_dials.numbers()) {
                assert!(agree(clue * blame, *nudged));
            }
            let for_start = level.expected(FOR_START, index).single().unwrap();
            assert!(agree(blame, for_start));
        }
    }

    #[test]
    fn a_missing_link_names_every_dial_that_gets_no_blame() {
        let no_blame_for_dials = "Nothing is reaching “blame for dials” yet, so dial 1, dial 2, and dial 3 get no blame.";
        let mut chain = Chain::new();
        assert_eq!(chain.message(), no_blame_for_dials);
        let [_, total, _] = chain.wire_every_part();
        let into_total = Socket {
            node: total,
            slot: 0,
        };
        let broken_link = chain.board.source(into_total).unwrap();
        chain.board.disconnect(into_total);
        assert_eq!(chain.message(), no_blame_for_dials);

        chain.board.connect(broken_link, into_total).unwrap();
        let start = chain.board.outputs().nth(FOR_START).unwrap();
        chain.board.disconnect(Socket {
            node: start,
            slot: 0,
        });
        assert_eq!(
            chain.message(),
            "Nothing is reaching “blame for start” yet, so the start gets no blame."
        );
    }

    #[test]
    fn a_wrong_list_names_the_first_dial_with_the_wrong_blame() {
        let mut chain = Chain::new();
        let [_, total, products] = chain.wire_every_part();
        deliver(&mut chain.board, total, FOR_DIALS);
        assert_eq!(
            chain.message(),
            "Case 1: the blame for dial 1 should be 8, but yours is 2. That is too little blame for dial 1."
        );
        deliver(&mut chain.board, outlet(products, 0), FOR_DIALS);
        assert_eq!(
            chain.message(),
            "Case 1: the blame for dial 1 should be 8, but yours is 3. That is too little blame for dial 1."
        );
        deliver(&mut chain.board, outlet(products, 1), FOR_DIALS);
        let guess = chain.inputs[GUESS];
        deliver(&mut chain.board, guess, FOR_START);
        assert_eq!(
            chain.message(),
            "Case 1: the blame for start should be 2, but yours is 13. That is too much blame for the start."
        );
    }

    #[test]
    fn a_dial_whose_clue_is_0_should_get_no_blame() {
        let mut chain = Chain::new();
        let [_, total, _] = chain.wire_every_part();
        deliver(&mut chain.board, total, FOR_DIALS);
        chain.level.cases = vec![
            [vec![0.0, 1.0, 1.0], vec![1.0, 1.0, 1.0]]
                .map(Value::List)
                .into_iter()
                .chain([5.0, 3.0].map(Value::Number))
                .collect(),
        ];
        assert_eq!(
            chain.message(),
            "Case 1: raising dial 1 by 1 changes the error by 0, but your board says 4. \
             Here dial 1 doesn’t affect the error, so it should get no blame."
        );
    }

    struct Roads {
        level: Level,
        board: Board,
        blames: [NodeId; 2],
    }

    fn two_roads() -> Roads {
        let level = Level::parse("2-07.toml", TWO_ROADS).unwrap();
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        let blames = [[inputs[0], inputs[1]], [inputs[2], inputs[3]]]
            .map(|road| combine(&mut board, PartKind::Multiply, road));
        Roads {
            level,
            board,
            blames,
        }
    }

    #[test]
    fn a_value_that_feeds_two_places_gets_the_sum_of_both_blames() {
        for kind in [PartKind::Add, PartKind::SplitBackward] {
            let mut roads = two_roads();
            let sum = combine(&mut roads.board, kind, roads.blames);
            deliver(&mut roads.board, sum, 0);
            let report = roads.level.test(&roads.board);
            assert_eq!(report.missed, []);
            assert!(report.message.contains("fewest parts possible: 3"));
        }
        assert_eq!(two_roads().level.unlocks, [PartKind::SplitBackward]);
    }

    #[test]
    fn nudging_a_dial_wired_to_two_guesses_confirms_the_sum() {
        let level = two_roads().level;
        for (index, case) in level.cases.iter().enumerate() {
            let number = |input: usize| case[input].single().unwrap();
            let mut machine = Board::default();
            let dial = machine.add_part(PartKind::Dial);
            let setting = 0.7;
            let errors = [0, 2].map(|road| {
                let [clue, answer] = [(); 2].map(|()| machine.add_part(PartKind::Dial));
                let miss = number(road + 1) / 2.0;
                machine.set_dial(clue, 0, number(road));
                machine.set_dial(answer, 0, number(road) * setting - miss);
                let guess = combine(&mut machine, PartKind::Multiply, [clue, dial]);
                combine(&mut machine, PartKind::Error, [guess, answer])
            });
            let both = combine(&mut machine, PartKind::Add, errors);
            let slope = slope_by_nudging(|nudge| {
                let mut nudged = machine.clone();
                nudged.set_dial(dial, 0, setting + nudge);
                nudged.evaluate(&BTreeMap::new())[&both.into()]
                    .single()
                    .unwrap()
            });
            let expected = level.expected(0, index).single().unwrap();
            assert!(agree(expected, slope), "{expected}, {slope}");
            let by_hand = number(0) * number(1) + number(2) * number(3);
            assert!(agree(expected, by_hand), "{expected}, {by_hand}");
        }
    }

    #[test]
    fn a_lost_road_is_named_with_the_blame_that_went_missing() {
        let mut roads = two_roads();
        assert_eq!(
            roads.level.test(&roads.board).message,
            "Nothing is reaching “blame for dial” yet, so the dial gets no blame."
        );
        for (road, message) in [
            (
                0,
                "Case 1: the blame for dial should be 10, but yours is 6. \
                 That is only the blame from road A. The blame from road B, 4, got lost.",
            ),
            (
                1,
                "Case 1: the blame for dial should be 10, but yours is 4. \
                 That is only the blame from road B. The blame from road A, 6, got lost.",
            ),
        ] {
            deliver(&mut roads.board, roads.blames[road], 0);
            assert_eq!(roads.level.test(&roads.board).message, message);
        }

        let blames_for_guesses = [1, 3].map(|input| roads.board.inputs().nth(input).unwrap());
        let without_clues = combine(&mut roads.board, PartKind::Add, blames_for_guesses);
        deliver(&mut roads.board, without_clues, 0);
        assert_eq!(
            roads.level.test(&roads.board).message,
            "Case 1: the blame for dial should be 10, but yours is 3. \
             That is too little blame for the dial."
        );
    }

    #[test]
    fn a_malformed_split_is_explained() {
        for (sound, broken, problem) in [
            (
                "name = \"clue B\"\nsignal = \"forward\"",
                "name = \"clue B\"\nsignal = \"blame\"",
                "in this order: clue A, blame for guess A, clue B, blame for guess B",
            ),
            (
                "name = \"clue B\"",
                "name = \"clue B\"\nlength = 3",
                "can only use single numbers, but “clue B” is a list",
            ),
            (
                "blame_for = \"dial\"",
                "blame_for = \"clue A\"",
                "exactly one output, with a blame_for that is dial",
            ),
        ] {
            assert!(TWO_ROADS.contains(sound), "{sound}");
            let text = TWO_ROADS.replacen(sound, broken, 1);
            let message = Level::parse("2-07.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    #[test]
    fn a_malformed_whole_machine_is_explained() {
        for (sound, broken, problem) in [
            (
                "name = \"guess\"",
                "name = \"estimate\"",
                "clues and dials, each a list of 3, then guess and answer",
            ),
            (
                "length = 3",
                "length = 4",
                "clues and dials, each a list of 3, then guess and answer",
            ),
            (
                "blame_for = \"start\"",
                "blame_for = \"clues\"",
                "“blame for start” needs a blame_for that is either dials or start",
            ),
        ] {
            assert!(THE_CHAIN.contains(sound), "{sound}");
            let text = THE_CHAIN.replacen(sound, broken, 1);
            let message = Level::parse("2-06.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    #[test]
    fn a_malformed_backward_side_is_explained() {
        for (text, sound, broken, problem) in [
            (
                PASS_IT_ON,
                "backward_side_of = \"add\"",
                "backward_side_of = \"total\"",
                "“total” has no backward side to build",
            ),
            (
                WHERE_BLAME_BEGINS,
                "backward_side_of = \"error\"",
                "backward_side_of = \"multiply\"",
                "needs 2 forward inputs and 1 for blame, not 2 and 0",
            ),
        ] {
            let text = text.replacen(sound, broken, 1);
            let message = Level::parse("2-03.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
        let renamed = PASS_IT_ON.replace("incoming blame", "blame");
        let message = Level::parse("2-03.toml", &renamed).unwrap_err().to_string();
        assert!(
            message.contains("needs an input called “incoming blame”"),
            "{message}"
        );
    }

    #[test]
    fn a_malformed_file_reports_its_name_and_the_problem() {
        let breakages = [
            ("title = ", "titel = ", "line 1: unknown field `titel`"),
            ("goal = \"", "goal = ", "line 6"),
            ("fewest_parts = 2\n", "", "missing field `fewest_parts`"),
            (
                "\"multiply\", \"add\"",
                "\"juggle\"",
                "no part called “juggle”",
            ),
            (
                "signal = \"blame\"",
                "signal = \"loud\"",
                "unknown variant `loud`",
            ),
            ("signal = \"blame\"", "signal = \"forward\"", "not 3 and 0"),
            (
                "lowest = -4",
                "lowest = 4",
                "“incoming blame” needs a lowest",
            ),
            (
                "highest = 4",
                "highest = inf",
                "“incoming blame” needs a lowest",
            ),
            (
                "blame_for = \"b\"",
                "blame_for = \"c\"",
                "“c”, which is not a forward",
            ),
            ("name = \"blame for b\"", "name = \"a\"", "are called “a”"),
            ("{ a = 4, b", "{ b", "case 2 has no value for “a”"),
            (
                "{ a = 4, b",
                "{ c = 1, a = 4, b",
                "case 2 gives a value for “c”",
            ),
            (
                "{ a = 4, b",
                "{ a = nan, b",
                "case 2 needs ordinary numbers",
            ),
        ];
        for (sound, broken, problem) in breakages {
            assert!(BLAME_THE_INPUTS.contains(sound), "{sound}");
            let text = BLAME_THE_INPUTS.replacen(sound, broken, 1);
            let message = Level::parse("2-04.toml", &text).unwrap_err().to_string();
            assert!(message.starts_with("The level file 2-04.toml"), "{message}");
            assert!(message.contains(problem), "{message}");
        }
    }

    #[test]
    fn a_dial_that_fits_the_pattern_passes_and_a_wrong_one_says_how_far_off_it_is() {
        let level = Level::parse("1-01.toml", ONE_DIAL).unwrap();
        let (mut board, dial) = one_dial_machine(&level);
        for (setting, meaning) in [
            (
                2.0,
                "Case 1: the answer is 5, but your guess is 4. That is 1 too low.",
            ),
            (
                3.5,
                "Case 1: the answer is 5, but your guess is 7. That is 2 too high.",
            ),
        ] {
            board.turn_dial(dial, 0, setting);
            assert_eq!(level.test(&board).message, meaning);
        }
        board.turn_dial(dial, 0, 2.5);
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 2"));
    }

    #[test]
    fn a_head_start_needs_a_second_dial() {
        let level = Level::parse("1-02.toml", A_HEAD_START).unwrap();
        let (mut board, speed) = one_dial_machine(&level);
        board.turn_dial(speed, 0, 1.5);
        assert_eq!(level.test(&board).missed.len(), 24);

        let product = board.source(Socket {
            node: board.outputs().next().unwrap(),
            slot: 0,
        });
        let start = board.add_part(PartKind::Dial);
        let sum = combine(&mut board, PartKind::Add, [product.unwrap(), start.into()]);
        deliver(&mut board, sum, 0);
        board.turn_dial(start, 0, 4.0);
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 4"));
    }

    #[test]
    fn guesses_are_compared_with_answers_only_where_the_answers_are_no_secret() {
        let level = Level::parse("1-01.toml", ONE_DIAL).unwrap();
        let compare = |board: &Board, case| {
            let [comparison] = &level.comparisons(board, case)[..] else {
                panic!("one output makes one comparison");
            };
            let actual = comparison.actual.as_ref();
            (
                comparison.wanted.single().unwrap(),
                actual.map(|actual| actual.single().unwrap()),
            )
        };
        assert_eq!(compare(&level.empty_board(), 0), (5.0, None));
        let (mut board, dial) = one_dial_machine(&level);
        board.turn_dial(dial, 0, 3.0);
        assert_eq!(compare(&board, 0), (5.0, Some(6.0)));
        assert_eq!(compare(&board, 1), (10.0, Some(12.0)));

        let secret = blame_the_inputs();
        assert_eq!(secret.comparisons(&secret.empty_board(), 0), []);
    }

    #[test]
    fn a_malformed_pattern_is_explained() {
        let breakages = [
            ("weights = { seconds", "weights = { minutes", "“minutes”"),
            ("start = 0", "start = nan", "ordinary number for its start"),
            (
                "signal = \"forward\"",
                "signal = \"blame\"",
                "only use forward",
            ),
            (
                "name = \"guess\"",
                "name = \"guess\"\nblame_for = \"seconds\"",
                "outputs without a blame_for",
            ),
            (
                "[pattern]\nweights = { seconds = 2.5 }\nstart = 0\n",
                "",
                "exactly one of builds",
            ),
        ];
        for (sound, broken, problem) in breakages {
            assert!(ONE_DIAL.contains(sound), "{sound}");
            let text = ONE_DIAL.replacen(sound, broken, 1);
            let message = Level::parse("1-01.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    fn scaled(board: &mut Board, source: impl Into<Outlet>, setting: f64) -> NodeId {
        let dial = board.add_part(PartKind::Dial);
        board.turn_dial(dial, 0, setting);
        combine(board, PartKind::Multiply, [source.into(), dial.into()])
    }

    fn difference(board: &mut Board, high_side: usize) -> NodeId {
        let inputs: Vec<NodeId> = board.inputs().collect();
        let opposite = scaled(board, inputs[1 - high_side], -1.0);
        combine(board, PartKind::Add, [inputs[high_side], opposite])
    }

    #[test]
    fn squaring_the_difference_either_way_around_builds_error() {
        let level = Level::parse("1-03.toml", HOW_WRONG).unwrap();
        for high_side in [0, 1] {
            let mut board = level.empty_board();
            let gap = difference(&mut board, high_side);
            let square = combine(&mut board, PartKind::Multiply, [gap, gap]);
            deliver(&mut board, square, 0);
            let report = level.test(&board);
            assert_eq!(report.missed, []);
            assert!(report.message.contains("fewest parts possible: 4"));
        }
    }

    #[test]
    fn an_error_that_lets_misses_cancel_fails_and_is_shown_cancelling() {
        let level = Level::parse("1-03.toml", HOW_WRONG).unwrap();
        let explanations = [
            (
                "Case 1: the error should be 9, but yours is 3. ",
                "A guess 3 too high gives 3 and one 3 too low gives −3. ",
            ),
            (
                "Case 1: the error should be 9, but yours is −3. ",
                "A guess 3 too high gives −3 and one 3 too low gives 3. ",
            ),
        ];
        for (high_side, (comparison, meaning)) in explanations.into_iter().enumerate() {
            let mut board = level.empty_board();
            let gap = difference(&mut board, high_side);
            deliver(&mut board, gap, 0);
            let report = level.test(&board);
            assert_eq!(report.missed[..2], [0, 1]);
            assert_eq!(
                report.message,
                format!(
                    "{comparison}{meaning}Added up they cancel out to 0, as if both guesses were right."
                )
            );
        }
    }

    #[test]
    fn an_error_that_is_wrong_without_cancelling_says_how_far_off_it_is() {
        let level = Level::parse("1-03.toml", HOW_WRONG).unwrap();
        let mut board = level.empty_board();
        let guess = board.inputs().next().unwrap();
        deliver(&mut board, guess, 0);
        assert_eq!(
            level.test(&board).message,
            "Case 1: the error should be 9, but yours is 7. That is 2 too low."
        );
        assert_eq!(
            level.comparisons(&board, 0),
            [Comparison {
                wanted_name: "needed",
                wanted: Value::Number(9.0),
                output: "error",
                actual: Some(Value::Number(7.0)),
            }]
        );
    }

    fn total_error(board: &mut Board) -> NodeId {
        let inputs: Vec<NodeId> = board.inputs().collect();
        let errors = [[inputs[0], inputs[1]], [inputs[2], inputs[3]]]
            .map(|example| combine(board, PartKind::Error, example));
        combine(board, PartKind::Add, errors)
    }

    #[test]
    fn two_errors_and_a_half_build_average_error() {
        let level = Level::parse("1-04.toml", THE_WHOLE_PILE).unwrap();
        let mut board = level.empty_board();
        let total = total_error(&mut board);
        deliver(&mut board, total, 0);
        assert_eq!(
            level.test(&board).message,
            "Case 1: the average error should be 9, but yours is 18. That is 9 too high."
        );

        let average = scaled(&mut board, total, 0.5);
        deliver(&mut board, average, 0);
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 5"));
    }

    #[test]
    fn a_weighted_sum_of_three_clues_matches_its_fast_equivalent() {
        let level = Level::parse("1-05.toml", MORE_CLUES).unwrap();
        let settings = [1.5, 0.7, -0.4];
        let mut wired = level.empty_board();
        let clues: Vec<NodeId> = wired.inputs().collect();
        let weighted = [0, 1, 2].map(|clue| scaled(&mut wired, clues[clue], settings[clue]));
        let sum = combine(&mut wired, PartKind::Add, [weighted[0], weighted[1]]);
        deliver(&mut wired, sum, 0);
        assert!(!level.test(&wired).missed.is_empty());
        let sum = combine(&mut wired, PartKind::Add, [sum, weighted[2]]);
        deliver(&mut wired, sum, 0);
        let report = level.test(&wired);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 8"));

        let mut fast = level.empty_board();
        let part = fast.add_part(PartKind::SeveralDials);
        for (slot, clue) in clues.into_iter().enumerate() {
            fast.connect(clue, Socket { node: part, slot }).unwrap();
            fast.turn_dial(part, slot, settings[slot]);
        }
        deliver(&mut fast, part, 0);
        assert_eq!(level.test(&fast).missed, []);
    }

    #[test]
    fn a_malformed_part_to_build_is_explained() {
        let breakages = [
            (
                "builds = [\"error\"]",
                "builds = [\"dial\"]",
                "“dial” is not a part a level can ask for",
            ),
            (
                "builds = [\"error\"]",
                "builds = [\"average_error\"]",
                "in this order: guess A, answer A,",
            ),
            (
                "name = \"error\"",
                "name = \"error\"\nblame_for = \"guess\"",
                "outputs without a blame_for",
            ),
            (
                "builds = [\"error\"]",
                "builds = [\"error\", \"error\"]",
                "one part for each output, not 2 for 1",
            ),
        ];
        for (sound, broken, problem) in breakages {
            assert!(HOW_WRONG.contains(sound), "{sound}");
            let text = HOW_WRONG.replacen(sound, broken, 1);
            let message = Level::parse("1-03.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    struct Bundles {
        level: Level,
        board: Board,
        products: NodeId,
        total: NodeId,
        neuron: NodeId,
    }

    fn bundles() -> Bundles {
        let level = Level::parse("1-06.toml", BUNDLES).unwrap();
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        let products = combine(&mut board, PartKind::Multiply, [inputs[0], inputs[1]]);
        let total = board.add_part(PartKind::Total);
        let slot = Socket {
            node: total,
            slot: 0,
        };
        board.connect(products, slot).unwrap();
        let neuron = combine(&mut board, PartKind::Add, [total, inputs[2]]);
        deliver(&mut board, total, 0);
        deliver(&mut board, neuron, 1);
        Bundles {
            level,
            board,
            products,
            total,
            neuron,
        }
    }

    #[test]
    fn dot_and_neuron_are_built_on_one_board() {
        let Bundles {
            level,
            mut board,
            products,
            total,
            neuron,
        } = bundles();
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert!(report.message.contains("fewest parts possible: 3"));
        assert_eq!(
            level.case_text(1),
            "clues\u{a0}[0, 1, 0], dials\u{a0}[5, 3, 7], start\u{a0}0"
        );
        let values = board.evaluate(&level.values_on(&board, 0));
        assert_eq!(values[&products.into()], Value::List(vec![6.0, 7.0, -2.0]));
        assert_eq!(values[&neuron.into()], Value::Number(13.0));

        deliver(&mut board, total, 1);
        assert_eq!(
            level.test(&board).message,
            "Case 1: the neuron should be 13, but yours is 11. That is 2 too low."
        );
    }

    #[test]
    fn fast_dot_and_neuron_match_the_wired_versions_on_every_case() {
        let Bundles { level, board, .. } = bundles();
        for case in &level.cases {
            let mut fast = level.empty_board();
            let inputs: Vec<NodeId> = fast.inputs().collect();
            let dot = combine(&mut fast, PartKind::Dot, [inputs[0], inputs[1]]);
            let neuron = fast.add_part(PartKind::Neuron);
            let clues = Socket {
                node: neuron,
                slot: 0,
            };
            fast.connect(inputs[0], clues).unwrap();
            let settings = case[1].numbers().iter().chain(case[2].numbers());
            for (dial, setting) in settings.enumerate() {
                fast.turn_dial(neuron, dial, *setting);
            }
            deliver(&mut fast, dot, 0);
            deliver(&mut fast, neuron, 1);
            for (fast, wired) in level.results(&fast, case).zip(level.results(&board, case)) {
                let [wired, fast] = [wired, fast].map(|result| result.unwrap().single().unwrap());
                assert!(agree(wired, fast));
            }
        }
    }

    fn tuned_neuron(settings: [f64; 4]) -> (Level, Board) {
        let level = Level::parse("1-07.toml", TUNE_IT_BY_HAND).unwrap();
        let mut board = level.empty_board();
        let clues = board.inputs().next().unwrap();
        let node = board.add_part(PartKind::Neuron);
        board.connect(clues, Socket { node, slot: 0 }).unwrap();
        for (dial, setting) in settings.into_iter().enumerate() {
            board.turn_dial(node, dial, setting);
        }
        deliver(&mut board, node, 0);
        (level, board)
    }

    #[test]
    fn tuning_passes_below_the_error_limit_without_matching_every_answer() {
        let (level, board) = tuned_neuron([1.7, -0.3, -0.6, 6.2]);
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert_eq!(
            report.message,
            "Your average error over all 24 cases is 0.28, below the limit of 1. \
             You used the fewest parts possible: 1."
        );
        let wanted = level.comparisons(&board, 0)[0].wanted.clone();
        assert_ne!(level.comparisons(&board, 0)[0].actual, Some(wanted));
    }

    #[test]
    fn tuning_above_the_error_limit_shows_the_biggest_miss() {
        let (level, board) = tuned_neuron([0.0; 4]);
        let report = level.test(&board);
        assert_eq!(report.missed, [3]);
        assert_eq!(report.biggest_miss, Some(3));
        assert!(report.message.starts_with("Your average error is "));
        assert!(report.message.ends_with(
            "but it has to be below 1. The biggest miss is on the board. \
             Case 4: the answer is 15.2, but your guess is 0. That is 15.2 too low."
        ));

        let unwired = level.empty_board();
        assert_eq!(level.average_error(&unwired), None);
        assert_eq!(
            level.test(&unwired).message,
            "Nothing is reaching “guess” yet."
        );
    }

    #[test]
    fn the_average_error_is_the_mean_of_squared_misses() {
        let (level, board) = tuned_neuron([0.0; 4]);
        let answers = (0..level.cases.len())
            .map(|case| level.comparisons(&board, case)[0].wanted.single().unwrap());
        let squares: f64 = answers.map(|answer| answer * answer).sum();
        assert!(agree(squares / 24.0, level.average_error(&board).unwrap()));
        assert_eq!(blame_the_inputs().average_error(&board), None);
    }

    #[test]
    fn a_malformed_error_limit_is_explained() {
        let breakages = [
            (
                TUNE_IT_BY_HAND,
                "error_limit = 1",
                "error_limit = 0",
                "above 0",
            ),
            (
                TUNE_IT_BY_HAND,
                "error_limit = 1",
                "",
                "needs an error_limit",
            ),
            (
                TUNE_IT_BY_HAND,
                "noise = 1.2",
                "noise = -1",
                "noise of 0 or more",
            ),
            (
                TUNE_IT_BY_HAND,
                "[1.7, -0.3, -0.6]",
                "[1.7, -0.3]",
                "the pattern needs a list of 3 for “clues”",
            ),
            (
                BUNDLES,
                "fewest_parts = 3",
                "fewest_parts = 3\nerror_limit = 1",
                "an error_limit needs a pattern",
            ),
        ];
        for (text, sound, broken, problem) in breakages {
            assert!(text.contains(sound), "{sound}");
            let text = text.replacen(sound, broken, 1);
            let message = Level::parse("1-07.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    #[test]
    fn malformed_training_is_explained() {
        const HANDS_OFF: &str = include_str!("../../../game/levels/2-09.toml");
        for (sound, broken, problem) in [
            (
                "step_size = 0.1",
                "step_size = 0",
                "step size has to be above 0",
            ),
            ("rounds = 500", "rounds = 0", "whole number from 1 to 5000"),
            ("rounds = 500\n", "", "missing field `rounds`"),
            ("error_limit = 1\n", "", "needs an error_limit"),
        ] {
            assert!(HANDS_OFF.contains(sound), "{sound}");
            let text = HANDS_OFF.replacen(sound, broken, 1);
            let message = Level::parse("2-09.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
        let exact = HANDS_OFF
            .replace("error_limit = 1\n", "")
            .replace("noise = 1.2\n", "");
        let message = Level::parse("2-09.toml", &exact).unwrap_err().to_string();
        assert!(message.contains("training needs a pattern and an error_limit"));
    }

    #[test]
    fn malformed_training_on_letters_is_explained() {
        const LETTERS: &str = include_str!("../../../game/levels/3-09.toml");
        for (sound, broken, problem) in [
            ("largest_gap = 0.01", "largest_gap = 0", "between 0 and 1"),
            ("largest_gap = 0.01", "largest_gap = nan", "between 0 and 1"),
            ("largest_gap = 0.01\n", "", "exactly one of builds"),
            (
                "symbols = 27",
                "symbols = 26",
                "one input with 27 symbols and one output",
            ),
            (
                "rounds = 1000",
                "rounds = 100001",
                "whole number from 1 to 100000",
            ),
            ("step_size = 0.1", "step_size = 101", "at most 100"),
            (
                "step_size = 0.1",
                "step_size = 0.1\nrandom_start = true",
                "can’t have beats, random_start, or when_straight",
            ),
            (
                "fewest_parts = 3",
                "fewest_parts = 3\nerror_limit = 1",
                "an error_limit needs a pattern",
            ),
        ] {
            assert!(LETTERS.contains(sound), "{sound}");
            let text = LETTERS.replacen(sound, broken, 1);
            let message = Level::parse("3-09.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
        let tuned = include_str!("../../../game/levels/2-09.toml");
        let both = tuned.replacen("beats = \"1-07\"", "largest_gap = 0.01", 1);
        let message = Level::parse("2-09.toml", &both).unwrap_err().to_string();
        assert!(message.contains("or only a largest_gap"), "{message}");
        let held_out = tuned.replacen("beats = \"1-07\"", "holds_out_names = true", 1);
        let message = Level::parse("2-09.toml", &held_out)
            .unwrap_err()
            .to_string();
        assert!(message.contains("can have holds_out_names"), "{message}");
    }

    #[test]
    fn malformed_training_on_names_is_explained() {
        const NAMES: &str = include_str!("../../../game/levels/3-10.toml");
        for (sound, broken, problem) in [
            (
                "\"cqu\"",
                "\"qu\"",
                "case 1 needs a list of 3 for “last letters”",
            ),
            (
                "\"cqu\"",
                "\"q\"",
                "case 1 needs 3 letters for “last letters”",
            ),
            ("\"cqu\"", "[3, 17, 21]", "case 1 needs 3 letters for"),
            ("\"cqu\"", "\"zqx\"", "that never come up in the names"),
            ("\"cqu\"", "\"cQu\"", "letters from a to z"),
            ("length = 3", "length = 2", "Only the last 3 letters"),
            ("symbols = 27", "symbols = 26", "Only the last 3 letters"),
            ("error_limit = 2.05\n", "", "need an error_limit"),
            ("error_limit = 2.05", "error_limit = 0", "above 0"),
            ("random_start = true", "", "needs random_start"),
            (
                "random_start = true",
                "random_start = true\nbeats = \"3-09\"",
                "can’t have beats",
            ),
            ("rounds = 500", "rounds = 5001", "from 1 to 5000"),
            (
                "random_start = true",
                "random_start = true\nholds_out_names = 1",
                "invalid type",
            ),
            (
                "[training]\nstep_size = 0.5\nrounds = 500\nrandom_start = true\n",
                "",
                "the last letters need a training table",
            ),
            (
                "[[outputs]]",
                "[[outputs]]\nname = \"more\"\n\n[[outputs]]",
                "the only input, with one output",
            ),
        ] {
            assert!(NAMES.contains(sound), "{sound}");
            let text = NAMES.replacen(sound, broken, 1);
            let message = Level::parse("3-10.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    #[test]
    fn cases_of_last_letters_are_compared_with_what_came_next_in_the_names() {
        let level =
            Level::parse("3-10.toml", include_str!("../../../game/levels/3-10.toml")).unwrap();
        assert_eq!((level.case_count(), level.visible_cases()), (3, 3));
        assert_eq!(level.case_text(1), "last letters\u{a0}end, end, q");
        let comparison = level.comparisons(&level.empty_board(), 0).remove(0);
        assert_eq!(comparison.wanted.text(), "most e 0.7");
        assert_eq!(
            (comparison.wanted_name, comparison.actual),
            ("counted", None)
        );
        assert_eq!(
            level.missing_wire(&level.empty_board()).unwrap(),
            "Nothing is reaching “chances” yet."
        );
    }

    #[test]
    fn cases_with_held_out_names_are_compared_with_those_names_only() {
        const HELD_OUT: &str = include_str!("../../../game/levels/3-11.toml");
        let level = Level::parse("3-11.toml", HELD_OUT).unwrap();
        assert!(level.learns_names() && level.holds_out_names() && !level.learns_every_name());
        assert_eq!(level.case_text(0), "last letters\u{a0}a, d, e");
        let comparison = level.comparisons(&level.empty_board(), 0).remove(0);
        assert_eq!(
            (comparison.wanted_name, comparison.wanted.text().as_str()),
            ("held out", "most end 0.5")
        );
        let only_in_training = counts_after_three_letters()
            .iter()
            .map(|counted| &counted.context)
            .find(|context| {
                let letters: Vec<f64> = context.iter().map(|letter| f64::from(*letter)).collect();
                counts_after(&letters, counts_in_held_out_names()).is_none()
            })
            .unwrap();
        let text = HELD_OUT.replacen("ade\" }", &format!("{}\" }}", spell(only_in_training)), 1);
        let problem = Level::parse("3-11.toml", &text).unwrap_err();
        assert!(
            problem.to_string().contains("case 1 has letters"),
            "{problem}"
        );
    }

    const THE_BEND: &str = include_str!("../../../game/levels/2-10.toml");

    #[test]
    fn a_level_can_give_its_answers_and_show_only_the_first_cases() {
        let level = Level::parse("2-10.toml", THE_BEND).unwrap();
        assert_eq!((level.visible_cases(), level.case_count()), (3, 24));
        let kinds = [0, 1, 2].map(|case| level.is_first_kind(case));
        assert_eq!(kinds, [true, false, true]);
        assert_eq!(level.mix_in_case(0), Some([0.4, 0.1, 0.5]));

        let mut board = level.empty_board();
        assert_eq!(level.guesses_across_map(&board), []);
        assert_eq!(level.cases_on_the_right_side(&board), None);
        let neuron = board.add_part(PartKind::Neuron);
        let clues = board.inputs().next().unwrap();
        let socket = Socket {
            node: neuron,
            slot: 0,
        };
        board.connect(clues, socket).unwrap();
        deliver(&mut board, neuron, 0);
        assert_eq!(level.average_error(&board), Some(0.5));
        assert_eq!(level.cases_on_the_right_side(&board), Some(12));
        board.turn_dial(neuron, 1, 0.2);
        let guesses = level.guesses_across_map(&board);
        assert_eq!(guesses.len(), mix_map::spots().len());
        assert!(agree(1.0, guesses[0]) && agree(0.0, guesses[guesses.len() - 1]));
    }

    #[test]
    fn malformed_answers_and_maps_are_explained() {
        let first_case = "{ clues = [2, 0.5, 2.5], answer = 0 }";
        for (sound, broken, problem) in [
            (
                "answer = 0 }",
                "}",
                "case 1 needs an answer that is one number",
            ),
            ("answer = 0 }", "answer = [0] }", "case 1 needs an answer"),
            ("answer = 0 }", "answer = 2 }", "answers that are 0 or 1"),
            (
                first_case,
                "{ answer = 0 }",
                "case 1 has no value for “clues”",
            ),
            ("[2, 0.5, 2.5]", "[2, 0.5, 2]", "add up to the same total"),
            ("[2, 0.5, 2.5]", "[6, 0.5, -1.5]", "never below 0"),
            ("shown_cases = 3", "shown_cases = 25", "from 1 to 24"),
            ("shown_cases = 3", "shown_cases = 0", "from 1 to 24"),
            ("error_limit = 0.05\n", "", "need an error_limit"),
            ("error_limit = 0.05", "error_limit = 0", "above 0"),
            ("\"milk\", ", "", "line "),
        ] {
            assert!(THE_BEND.contains(sound), "{sound}");
            let text = THE_BEND.replacen(sound, broken, 1);
            let message = Level::parse("2-10.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{broken}: {message}");
        }
        let hidden = BUNDLES.replace("fewest_parts = 3", "fewest_parts = 3\nshown_cases = 1");
        let message = Level::parse("1-06.toml", &hidden).unwrap_err().to_string();
        assert!(message.contains("shown_cases needs an answer"), "{message}");
        let map = "\n[map]\ncorners = [\"a\", \"b\", \"c\"]\nkinds = [\"d\", \"e\"]\n";
        let message = Level::parse("1-06.toml", &(BUNDLES.to_owned() + map))
            .unwrap_err()
            .to_string();
        assert!(message.contains("a map needs an error_limit"), "{message}");
    }

    #[test]
    fn a_malformed_list_is_explained() {
        let breakages = [
            (
                "[4, 10, 5]",
                "[4, 10]",
                "case 1 needs a list of 3 for “clues”, not a list of 2",
            ),
            ("[4, 10, 5]", "4", "not a single number"),
            (
                "[4, 10, 5]",
                "\"4\"",
                "a number, a list of numbers, or letters",
            ),
            (
                "[4, 10, 5]",
                "\"d\"",
                "a list of 3 for “clues”, not a letter",
            ),
            ("[4, 10, 5]", "[4, nan, 5]", "ordinary numbers for “clues”"),
            (
                "length = 3",
                "length = 0",
                "“clues” needs a length of at least 1",
            ),
            ("length = 3", "length = 2", "a list of 2 and a list of 3"),
            (
                "\"dot\", \"neuron\"]\nunlocks",
                "\"dot\", \"dot\"]\nunlocks",
                "built from “start”",
            ),
        ];
        for (sound, broken, problem) in breakages {
            assert!(BUNDLES.contains(sound), "{sound}");
            let text = BUNDLES.replacen(sound, broken, 1);
            let message = Level::parse("1-06.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
        let too_long = BUNDLES.replace("length = 3", "length = 4");
        let message = Level::parse("1-06.toml", &too_long)
            .unwrap_err()
            .to_string();
        assert!(message.contains("Neuron takes a list of 3"), "{message}");
    }

    fn combination_of_inputs<const INPUTS: usize>(level: &Level, weights: [f64; INPUTS]) -> Board {
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        let sum = inputs
            .into_iter()
            .zip(weights)
            .map(|(input, weight)| scaled(&mut board, input, weight))
            .collect::<Vec<_>>()
            .into_iter()
            .reduce(|sum, term| combine(&mut board, PartKind::Add, [sum, term]))
            .unwrap();
        deliver(&mut board, sum, 0);
        board
    }

    fn with_one_part(level: &Level, kind: PartKind, settings: &[f64]) -> Board {
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        let node = board.add_part(kind);
        for slot in 0..kind.input_count() {
            let source = inputs[slot.min(inputs.len() - 1)];
            board.connect(source, Socket { node, slot }).unwrap();
        }
        for (dial, setting) in settings.iter().enumerate() {
            board.turn_dial(node, dial, *setting);
        }
        deliver(&mut board, node, 0);
        board
    }

    #[test]
    fn two_errors_a_nudge_apart_give_the_slope() {
        let level = Level::parse("2-01.toml", WHICH_WAY_IS_DOWN).unwrap();
        assert_eq!(
            level.case_text(0),
            "setting\u{a0}2, error\u{a0}7.5, nudged error\u{a0}7.11"
        );
        let wired = combination_of_inputs(&level, [-10.0, 10.0]);
        let fast = with_one_part(&level, PartKind::Nudge, &[]);
        let several = with_one_part(&level, PartKind::SeveralDials, &[-10.0, 10.0, 0.0]);
        for board in [&wired, &fast, &several] {
            assert_eq!(level.test(board).missed, []);
        }
        assert!(
            level
                .test(&several)
                .message
                .contains("fewest parts possible: 1")
        );
    }

    #[test]
    fn each_kind_of_wrong_slope_is_explained() {
        let level = Level::parse("2-01.toml", WHICH_WAY_IS_DOWN).unwrap();
        let explanations = [
            (
                [10.0, -10.0],
                "Case 1: the slope should be −3.9, but yours is 3.9. Turning the dial up makes the \
                 error fall here, so the slope has to be below 0. Yours says the error rises.",
            ),
            (
                [-1.0, 1.0],
                "Case 1: the slope should be −3.9, but yours is −0.39. That is how far the error \
                 moves in a nudge of 0.1. The slope is for a turn of 1.",
            ),
            (
                [0.0, 0.0],
                "Case 1: the slope should be −3.9, but yours is 0. That is 3.9 too high.",
            ),
        ];
        for (weights, message) in explanations {
            let board = combination_of_inputs(&level, weights);
            assert_eq!(level.test(&board).message, message);
        }
        assert!(slope_meaning(6.1, -6.1).contains("makes the error rise here"));
    }

    #[test]
    fn the_slope_line_passes_through_the_marker_with_the_slope_on_the_board() {
        let level = Level::parse("2-01.toml", WHICH_WAY_IS_DOWN).unwrap();
        assert_eq!(level.slope_line(&level.empty_board(), 0, 2.0), None);
        let board = with_one_part(&level, PartKind::Nudge, &[]);
        let [left, right] = level.slope_line(&board, 0, 7.0).unwrap();
        assert!(agree(6.1, (right.1 - left.1) / (right.0 - left.0)));
        assert!(agree(12.5, f64::midpoint(left.1, right.1)));
        assert!(agree(7.0, f64::midpoint(left.0, right.0)));
    }

    #[test]
    fn a_step_size_in_the_middle_reaches_the_bottom_from_everywhere() {
        let level = Level::parse("2-02.toml", HOW_BIG_A_STEP).unwrap();
        for step_size in [0.2, 0.3, 0.5, 0.7] {
            let wired = combination_of_inputs(&level, [1.0, -step_size]);
            let fast = with_one_part(&level, PartKind::Step, &[step_size]);
            let several = with_one_part(&level, PartKind::SeveralDials, &[1.0, -step_size, 0.0]);
            for board in [&wired, &fast, &several] {
                assert_eq!(level.test(board).missed, [], "{step_size}");
            }
        }
    }

    #[test]
    fn each_kind_of_wrong_step_is_explained() {
        let level = Level::parse("2-02.toml", HOW_BIG_A_STEP).unwrap();
        let explanations = [
            (
                0.1,
                "Case 1: after 10 steps from −6 the dial is at 2.88, but the bottom is at 4. \
                 The steps go the right way but are too small to get there in time.",
            ),
            (
                1.0,
                "Case 1: after 10 steps from −6 the dial is at −6, but the bottom is at 4. \
                 Step 1 jumped over the bottom, from −6 to 13.9. The steps are too big to settle there.",
            ),
            (
                0.0,
                "Case 1: after 10 steps from −6 the dial is at −6, but the bottom is at 4. \
                 The first step doesn’t move the dial at all.",
            ),
        ];
        for (step_size, message) in explanations {
            let board = with_one_part(&level, PartKind::Step, &[step_size]);
            assert_eq!(level.test(&board).message, message);
        }
        let uphill = with_one_part(&level, PartKind::Step, &[-0.3]);
        assert!(level.test(&uphill).message.ends_with(
            "The slope there is −19.9, so the error falls when the dial goes up. \
             Your first step turned it down."
        ));
        let runaway = with_one_part(&level, PartKind::Step, &[10.0]);
        assert!(level.test(&runaway).message.contains("too big to settle"));
        assert_eq!(
            level.test(&level.empty_board()).message,
            "Nothing is reaching “next setting” yet."
        );
    }

    #[test]
    fn always_answering_with_the_visible_bottom_fails_on_another_curve() {
        let level = Level::parse("2-02.toml", HOW_BIG_A_STEP).unwrap();
        let mut board = level.empty_board();
        let dial = board.add_part(PartKind::Dial);
        board.turn_dial(dial, 0, 4.0);
        deliver(&mut board, dial, 0);
        assert!(level.test(&board).missed[0] >= level.visible_cases());
    }

    #[test]
    fn steps_land_on_the_curve_and_match_the_comparison() {
        let level = Level::parse("2-02.toml", HOW_BIG_A_STEP).unwrap();
        assert_eq!(level.steps_from(&level.empty_board(), 0, -6.0).len(), 1);
        let board = with_one_part(&level, PartKind::Step, &[0.3]);
        let steps = level.steps_from(&board, 0, -6.0);
        assert_eq!(steps.len(), 11);
        let curve = &level.spot(0).unwrap().curve;
        assert!(
            steps
                .iter()
                .all(|(setting, error)| curve.error_at(*setting) == *error)
        );
        assert!(steps.windows(2).all(|pair| pair[1].1 < pair[0].1));
        assert_eq!(
            level.comparisons(&board, 0),
            [Comparison {
                wanted_name: "bottom",
                wanted: Value::Number(4.0),
                output: "after 10 steps",
                actual: Some(Value::Number(steps[10].0)),
            }]
        );
    }

    fn step_after_nudge(level: &Level, step_size: f64) -> Board {
        let mut board = level.empty_board();
        let [setting, error, nudged_error] = board.inputs().collect::<Vec<_>>().try_into().unwrap();
        let slope = combine(&mut board, PartKind::Nudge, [error, nudged_error]);
        let next = combine(&mut board, PartKind::Step, [setting, slope]);
        board.turn_dial(next, 0, step_size);
        deliver(&mut board, next, 0);
        board
    }

    #[test]
    fn the_slopes_challenge_takes_a_nudge_and_a_step_on_one_board() {
        let level = Level::parse("skip-2-01-and-2-02.toml", SLOPES_AND_STEPS).unwrap();
        assert_eq!(
            level.case_text(0),
            "setting\u{a0}5, error\u{a0}66, nudged error\u{a0}67.61"
        );
        for step_size in [0.2, 0.3, 0.5, 0.7] {
            let per_nudge = step_size / NUDGE;
            let weights = [1.0, per_nudge, -per_nudge];
            let wired = combination_of_inputs(&level, weights);
            let fast = step_after_nudge(&level, step_size);
            let several = with_one_part(&level, PartKind::SeveralDials, &weights);
            for board in [&wired, &fast, &several] {
                assert_eq!(level.test(board).missed, [], "{step_size}");
            }
            let praise = level.test(&several).message;
            assert!(praise.contains("fewest parts possible: 1"), "{praise}");
        }
    }

    #[test]
    fn half_of_the_slopes_challenge_is_not_enough() {
        let level = Level::parse("skip-2-01-and-2-02.toml", SLOPES_AND_STEPS).unwrap();
        let explanations = [
            ([0.0, -10.0, 10.0], "Your first step turned it up."),
            (
                [1.0, 0.3, -0.3],
                "The steps go the right way but are too small to get there in time.",
            ),
            (
                [1.0, -3.0, 3.0],
                "The slope there is 16.1, so the error falls when the dial goes down. \
                 Your first step turned it up.",
            ),
        ];
        for (weights, explanation) in explanations {
            let message = level.test(&combination_of_inputs(&level, weights)).message;
            assert!(message.contains(explanation), "{message}");
        }
    }

    #[test]
    fn a_malformed_curve_is_explained() {
        let breakages = [
            ("answers = [2, 3, 4, 7]", "answers = []", "ordinary numbers"),
            (
                "answers = [2, 3, 4, 7]",
                "answers = [90]",
                "out of the dial’s reach",
            ),
            ("steps = 10", "steps = 0", "at least 1 step"),
            (
                "steps = 10",
                "",
                "builds = [\"nudge\"] or a number of steps",
            ),
            (
                "steps = 10",
                "hides_slope = true",
                "hides_slope needs a number of steps",
            ),
            ("setting = 9", "setting = 90", "case 2 has a setting out of"),
            ("setting = 9", "dial = 9", "case 2 gives a value for “dial”"),
            (
                "name = \"next setting\"",
                "name = \"next setting\"\nblame_for = \"slope\"",
                "without a blame_for",
            ),
            (
                "fewest_parts = 1",
                "fewest_parts = 1\nerror_limit = 1",
                "can’t be combined",
            ),
        ];
        for (sound, broken, problem) in breakages {
            assert!(HOW_BIG_A_STEP.contains(sound), "{sound}");
            let text = HOW_BIG_A_STEP.replacen(sound, broken, 1);
            let message = Level::parse("2-02.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    fn matches_in_a_bundle(level: &Level, settings: [f64; 3]) -> Board {
        let mut board = level.empty_board();
        let letter = board.inputs().next().unwrap();
        let bundle = board.add_part(PartKind::Bundle);
        for (slot, setting) in settings.into_iter().enumerate() {
            let node = board.add_part(PartKind::Match);
            board.turn_dial(node, 0, setting);
            board.connect(letter, Socket { node, slot: 0 }).unwrap();
            board.connect(node, Socket { node: bundle, slot }).unwrap();
        }
        deliver(&mut board, bundle, 0);
        board
    }

    #[test]
    fn a_match_for_every_place_turns_letters_into_lists() {
        let level = Level::parse("3-01.toml", LETTERS_IN).unwrap();
        let board = matches_in_a_bundle(&level, [0.0, 1.0, 2.0]);
        let report = level.test(&board);
        assert_eq!(report.missed, []);
        assert_eq!(
            report.message,
            "All 3 cases pass. You used the fewest parts possible: 4."
        );
        let texts = [0, 1, 2].map(|case| level.case_text(case));
        let texts = texts.each_ref().map(|text| text.replace('\u{a0}', " "));
        assert_eq!(texts, ["letter b (2)", "letter end (0)", "letter a (1)"]);
        assert_eq!(
            level.comparisons(&board, 0)[0].wanted,
            Value::List(vec![0.0, 0.0, 1.0])
        );
    }

    #[test]
    fn each_kind_of_wrong_list_is_explained() {
        let level = Level::parse("3-01.toml", LETTERS_IN).unwrap();
        for (settings, message) in [
            (
                [0.0, 2.0, 1.0],
                "Case 1: “b” should become [0, 0, 1], but yours is [0, 1, 0]. \
                 The 1 is in the place for “a”, so Babbage would take it for “a”.",
            ),
            (
                [0.0, 0.0, 0.0],
                "Case 1: “b” should become [0, 0, 1], but yours is [0, 0, 0]. \
                 No place is 1, so Babbage can’t tell that it was “b”.",
            ),
            (
                [0.0, 2.0, 2.0],
                "Case 1: “b” should become [0, 0, 1], but yours is [0, 1, 1]. \
                 The places for “a” and “b” are both 1, so Babbage can’t tell which it was.",
            ),
            (
                [2.0, 2.0, 2.0],
                "Case 1: “b” should become [0, 0, 1], but yours is [1, 1, 1]. \
                 The places for the end mark, “a”, and “b” are all 1, so Babbage can’t tell which it was.",
            ),
            (
                [1.0, 0.0, 2.0],
                "Case 2: the end mark should become [1, 0, 0], but yours is [0, 1, 0]. \
                 The 1 is in the place for “a”, so Babbage would take it for “a”.",
            ),
        ] {
            let board = matches_in_a_bundle(&level, settings);
            assert_eq!(level.test(&board).message, message);
        }

        let mut board = level.empty_board();
        let letter = board.inputs().next().unwrap();
        let node = board.add_part(PartKind::Bundle);
        for slot in 0..3 {
            board.connect(letter, Socket { node, slot }).unwrap();
        }
        deliver(&mut board, node, 0);
        assert_eq!(
            level.test(&board).message,
            "Case 1: “b” should become [0, 0, 1], but yours is [2, 2, 2]. \
             The place for the end mark is 2, but a place can only be 0 or 1."
        );
        assert_eq!(
            level.test(&level.empty_board()).message,
            "Nothing is reaching “list” yet."
        );
    }

    #[test]
    fn the_whole_alphabet_is_tried_when_only_some_of_it_is_shown() {
        let text = LETTERS_IN.replace("symbols = 3", "symbols = 27");
        let level = Level::parse("3-01.toml", &text).unwrap();
        let board = with_one_part(&level, PartKind::LetterInput, &[]);
        assert!(
            level
                .test(&board)
                .message
                .starts_with("All 27 cases pass, including 24 you hadn’t seen.")
        );
    }

    #[test]
    fn malformed_letters_are_explained() {
        for (sound, broken, problem) in [
            ("\"b\"", "\"c\"", "case 1 needs one of the first 3 symbols"),
            ("\"b\"", "2", "case 1 needs a letter for “letter”"),
            ("\"b\"", "\"B\"", "letters from a to z"),
            ("\"b\"", "\"ab\"", "not several letters"),
            ("symbols = 3", "symbols = 1", "from 2 to 27 symbols"),
            ("symbols = 3", "symbols = 28", "from 2 to 27 symbols"),
            (
                "symbols = 3",
                "symbols = 3\nlowest = 0",
                "it can’t have a length, lowest, highest, or steps_per_unit",
            ),
            (
                "symbols = 3",
                "lowest = 0",
                "a lowest value below its highest",
            ),
        ] {
            assert!(LETTERS_IN.contains(sound), "{sound}");
            let text = LETTERS_IN.replacen(sound, broken, 1);
            let message = Level::parse("3-01.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
        let numbered = LETTERS_IN
            .replace("symbols = 3", "lowest = 0\nhighest = 2")
            .replace("\"b\"", "2")
            .replace("\".\"", "0")
            .replace("\"a\"", "1");
        let message = Level::parse("3-01.toml", &numbered)
            .unwrap_err()
            .to_string();
        assert!(message.contains("needs an input with symbols"), "{message}");
    }

    fn tallied(level: &Level) -> (Board, NodeId) {
        let mut board = level.empty_board();
        let letter = board.inputs().next().unwrap();
        let node = board.add_part(PartKind::Tally);
        board.connect(letter, Socket { node, slot: 0 }).unwrap();
        (board, node)
    }

    fn divided(level: &Level, divisor: impl FnOnce(&mut Board, NodeId) -> NodeId) -> Board {
        let (mut board, tally) = tallied(level);
        let divisor = divisor(&mut board, tally);
        let divide = combine(&mut board, PartKind::Divide, [tally, divisor]);
        deliver(&mut board, divide, 0);
        board
    }

    fn total_of(board: &mut Board, list: NodeId) -> NodeId {
        let node = board.add_part(PartKind::Total);
        board.connect(list, Socket { node, slot: 0 }).unwrap();
        node
    }

    fn dial_at(board: &mut Board, setting: f64) -> NodeId {
        let dial = board.add_part(PartKind::Dial);
        board.turn_dial(dial, 0, setting);
        dial
    }

    #[test]
    fn dividing_every_count_by_their_total_matches_the_fast_count_table() {
        let level = Level::parse("3-02.toml", WHAT_COMES_NEXT).unwrap();
        let wired = divided(&level, total_of);
        assert_eq!(
            level.test(&wired).message,
            "All 27 cases pass, including 24 you hadn’t seen. You used the fewest parts possible: 3."
        );
        let fast = with_one_part(&level, PartKind::CountTable, &[]);
        assert_eq!(level.test(&fast).missed, []);
        assert_eq!(level.case_text(0), "letter\u{a0}q (17)");
        assert_eq!(level.comparisons(&wired, 0)[0].wanted.text(), "most u 0.97");
    }

    #[test]
    fn each_kind_of_wrong_chances_is_explained() {
        let level = Level::parse("3-02.toml", WHAT_COMES_NEXT).unwrap();
        let (mut counts, tally) = tallied(&level);
        deliver(&mut counts, tally, 0);
        let mut squares = level.empty_board();
        let letter = squares.inputs().next().unwrap();
        let node = squares.add_part(PartKind::LetterInput);
        squares.connect(letter, Socket { node, slot: 0 }).unwrap();
        deliver(&mut squares, node, 0);
        for (board, message) in [
            (
                counts,
                "Case 1: these are still the counts after “q”, and they add up to 59. \
                 The chances in a list have to add up to 1.",
            ),
            (
                divided(&level, |board, _| dial_at(board, 10.0)),
                "Case 1: your list adds up to 5.9, but the chances in a list have to add up to 1. \
                 Every count was divided by 10, and the counts after “q” add up to 59.",
            ),
            (
                divided(&level, |board, _| {
                    let [tens, rest] = [10.0, 5.9].map(|setting| dial_at(board, setting));
                    combine(board, PartKind::Multiply, [tens, rest])
                }),
                "Case 2: your list adds up to 116.22, but the chances in a list have to add up to 1. \
                 Every count was divided by 59, and the counts after the end mark add up to 6857.",
            ),
            (
                divided(&level, |board, tally| {
                    let total = total_of(board, tally);
                    let guard = dial_at(board, 0.01);
                    combine(board, PartKind::Add, [total, guard])
                }),
                "Case 1: your list adds up to 0.9998, but the chances in a list have to add up to 1. \
                 Every count was divided by 59.01, and the counts after “q” add up to 59.",
            ),
            (
                divided(&level, |board, _| dial_at(board, 0.0)),
                "Case 1: your board divides by 0 here, and no number is the answer to that.",
            ),
            (
                squares,
                "Case 1: the chance of “q” after “q” should be 0, but yours is 1. \
                 That is 1 too high.",
            ),
            (level.empty_board(), "Nothing is reaching “chances” yet."),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
    }

    #[test]
    fn a_count_table_needs_every_symbol() {
        let text = WHAT_COMES_NEXT.replace("symbols = 27", "symbols = 26");
        let message = Level::parse("3-02.toml", &text).unwrap_err().to_string();
        assert!(message.contains("all 27 symbols"), "{message}");
    }

    fn wired_from(level: &Level, wire: impl FnOnce(&mut Board, NodeId) -> NodeId) -> Board {
        let mut board = level.empty_board();
        let given = board.inputs().next().unwrap();
        let last = wire(&mut board, given);
        deliver(&mut board, last, 0);
        board
    }

    fn one_input(board: &mut Board, kind: PartKind, source: NodeId) -> NodeId {
        let node = board.add_part(kind);
        board.connect(source, Socket { node, slot: 0 }).unwrap();
        node
    }

    #[test]
    fn a_logarithm_with_its_sign_turned_around_is_a_surprise() {
        let level = Level::parse("3-04.toml", SURPRISE).unwrap();
        let turned_around = wired_from(&level, |board, chance| {
            let log = one_input(board, PartKind::Log, chance);
            scaled(board, log, -1.0)
        });
        assert_eq!(
            level.test(&turned_around).message,
            "All 23 cases pass, including 20 you hadn’t seen. You used 3 parts. \
             Optional goal: do it with 2."
        );
        let of_one_in_how_many = wired_from(&level, |board, chance| {
            let one = dial_at(board, 1.0);
            let share = combine(board, PartKind::Divide, [one, chance]);
            one_input(board, PartKind::Log, share)
        });
        let shortest = wired_from(&level, |board, chance| {
            let log = one_input(board, PartKind::Log, chance);
            let node = combine(board, PartKind::SeveralDials, [log, log]);
            board.connect(log, Socket { node, slot: 2 }).unwrap();
            board.turn_dial(node, 0, -1.0);
            node
        });
        let fast = with_one_part(&level, PartKind::Surprise, &[]);
        for board in [of_one_in_how_many, shortest, fast] {
            assert_eq!(level.test(&board).missed, []);
        }
    }

    #[test]
    fn no_chance_in_3_4_is_ever_0() {
        let level = Level::parse("3-04.toml", SURPRISE).unwrap();
        let chances: Vec<f64> = level.cases.iter().map(|it| it[0].numbers()[0]).collect();
        assert!(chances.iter().all(|chance| (0.01..=1.0).contains(chance)));
        let is_whole_half = |chance: &&f64| (**chance * 2.0).fract() == 0.0;
        assert!(chances.iter().filter(is_whole_half).count() < 5);
    }

    #[test]
    fn each_kind_of_wrong_surprise_is_explained() {
        let level = Level::parse("3-04.toml", SURPRISE).unwrap();
        for (board, message) in [
            (
                with_one_part(&level, PartKind::Log, &[]),
                "Case 2: the surprise should be 0.69, but yours is −0.69. A surprise is never \
                 below 0. The logarithm of a chance is, so its sign has to be turned around.",
            ),
            (
                wired_from(&level, |_, chance| chance),
                "Case 1: the surprise should be 0, but yours is 1. That is the chance itself. It \
                 gets smaller the rarer a letter is, but its surprise has to get bigger.",
            ),
            (
                wired_from(&level, |board, chance| {
                    let less = scaled(board, chance, -1.0);
                    let one = dial_at(board, 1.0);
                    combine(board, PartKind::Add, [one, less])
                }),
                "Case 2: the surprise should be 0.69, but yours is 0.5. That measures how far the \
                 chance is from 1, so it can never go above 1. A letter with a chance of 0.01 and \
                 one with 0.0001 would be almost equally surprising.",
            ),
            (
                wired_from(&level, |board, chance| {
                    let one = dial_at(board, 1.0);
                    combine(board, PartKind::Error, [chance, one])
                }),
                "Case 2: the surprise should be 0.69, but yours is 0.25. That measures how far the \
                 chance is from 1, so it can never go above 1. A letter with a chance of 0.01 and \
                 one with 0.0001 would be almost equally surprising.",
            ),
            (
                wired_from(&level, |board, chance| {
                    let one = dial_at(board, 1.0);
                    combine(board, PartKind::Divide, [one, chance])
                }),
                "Case 1: the surprise should be 0, but yours is 1. That is 1 ÷ chance. It is \
                 bigger for a rarer letter, but even a certain letter gets 1, and surprises like \
                 these multiply instead of adding up.",
            ),
            (
                wired_from(&level, |board, chance| {
                    let below = scaled(board, chance, -1.0);
                    one_input(board, PartKind::Log, below)
                }),
                "Case 1: Log gets a number below 0 here, and those have no logarithm.",
            ),
            (
                wired_from(&level, |board, chance| {
                    let zero = dial_at(board, 0.0);
                    combine(board, PartKind::Divide, [chance, zero]);
                    let below = scaled(board, chance, -1.0);
                    one_input(board, PartKind::Log, below)
                }),
                "Case 1: Log gets a number below 0 here, and those have no logarithm.",
            ),
            (
                wired_from(&level, |board, chance| {
                    let log = one_input(board, PartKind::Log, chance);
                    scaled(board, log, -2.0)
                }),
                "Case 2: the surprise should be 0.69, but yours is 1.39. That is 0.69 too high.",
            ),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
    }

    #[test]
    fn weighing_every_surprise_by_its_chance_gives_the_best_possible_score() {
        let level = Level::parse("3-05.toml", BEST_POSSIBLE_SCORE).unwrap();
        let wired = wired_from(&level, |board, chances| {
            let surprises = one_input(board, PartKind::Surprise, chances);
            combine(board, PartKind::Dot, [chances, surprises])
        });
        assert_eq!(
            level.test(&wired).message,
            "All 27 cases pass, including 24 you hadn’t seen. You used the fewest parts possible: \
             2. Over every letter in the names, the average surprise comes to 2.3939. That is the \
             best possible score for a machine that sees only one letter."
        );
        let fast = with_one_part(&level, PartKind::EntropyMeter, &[]);
        assert_eq!(level.test(&fast).missed, []);

        let letters_seen = pair_counts()
            .iter()
            .map(|counts| counts.next.iter().sum::<f64>());
        let weighed_by_letter: f64 = letters_seen
            .clone()
            .zip(pair_counts())
            .map(|(seen, counts)| {
                let chances = Value::List(chances_counted_in(counts).to_vec());
                seen * level.first_result(&wired, &[chances]).unwrap()
            })
            .sum();
        let average = weighed_by_letter / letters_seen.sum::<f64>();
        assert!((average - count_table_error(pair_counts())).abs() < 1e-12);
    }

    #[test]
    fn cases_of_chances_say_which_letter_they_come_after() {
        let level = Level::parse("3-05.toml", BEST_POSSIBLE_SCORE).unwrap();
        let texts: Vec<String> = (0..level.case_count())
            .map(|case| level.case_text(case))
            .collect();
        assert_eq!(
            texts[..3],
            ["“q”", "the end mark", "“a”"].map(|letter| format!("chances\u{a0}after {letter}"))
        );
        assert_eq!(texts.iter().collect::<BTreeSet<_>>().len(), SYMBOLS);
    }

    #[test]
    fn each_kind_of_wrong_average_is_explained() {
        let level = Level::parse("3-05.toml", BEST_POSSIBLE_SCORE).unwrap();
        let unweighed = |share: Option<f64>| {
            wired_from(&level, |board, chances| {
                let surprises = one_input(board, PartKind::Surprise, chances);
                let total = total_of(board, surprises);
                share.map_or(total, |share| scaled(board, total, share))
            })
        };
        let counted_equally = "That counts the surprise of every symbol equally, even of those \
            that never come after “q”. Each one should count as often as its symbol comes up, so \
            it has to be weighed by its chance.";
        for (board, message) in [
            (
                unweighed(None),
                format!(
                    "Case 1: the average surprise should be 0.17, but yours is 2408.19. {counted_equally}"
                ),
            ),
            (
                unweighed(Some(0.04)),
                format!(
                    "Case 1: the average surprise should be 0.17, but yours is 96.33. {counted_equally}"
                ),
            ),
            (
                wired_from(&level, |board, chances| {
                    let surprises = one_input(board, PartKind::Surprise, chances);
                    let average = combine(board, PartKind::Dot, [chances, surprises]);
                    scaled(board, average, -1.0)
                }),
                "Case 1: the average surprise should be 0.17, but yours is −0.17. A surprise is \
                 never below 0, and the Surprise part has already turned the sign of the logarithm \
                 around. Your board turns it back."
                    .to_owned(),
            ),
            (
                wired_from(&level, |board, chances| {
                    let total = total_of(board, chances);
                    one_input(board, PartKind::Surprise, total)
                }),
                "Case 1: the average surprise should be 0.17, but yours is 0. That is 0.17 too low."
                    .to_owned(),
            ),
            (
                unweighed(Some(0.0)),
                "Case 1: the average surprise should be 0.17, but yours is 0. That is 0.17 too low."
                    .to_owned(),
            ),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
    }

    #[test]
    fn the_surprise_challenge_goes_from_chances_to_the_average_with_a_logarithm() {
        let level = Level::parse("skip-3-04-and-3-05.toml", SURPRISE_AND_ENTROPY).unwrap();
        let weighed = |board: &mut Board, chances: NodeId| {
            let logs = one_input(board, PartKind::Log, chances);
            combine(board, PartKind::Dot, [chances, logs])
        };
        let turned_around = wired_from(&level, |board, chances| {
            let average = weighed(board, chances);
            scaled(board, average, -1.0)
        });
        let shortest = wired_from(&level, |board, chances| {
            let average = weighed(board, chances);
            let node = combine(board, PartKind::SeveralDials, [average, average]);
            board.connect(average, Socket { node, slot: 2 }).unwrap();
            board.turn_dial(node, 0, -1.0);
            node
        });
        let best = " Over every letter in the names, the average surprise comes to 2.3939. That is \
            the best possible score for a machine that sees only one letter.";
        for (board, verdict) in [
            (
                turned_around,
                "You used 4 parts. Optional goal: do it with 3.",
            ),
            (shortest, "You used the fewest parts possible: 3."),
        ] {
            assert_eq!(
                level.test(&board).message,
                format!("All 27 cases pass, including 24 you hadn’t seen. {verdict}{best}")
            );
        }

        let sign_left = wired_from(&level, weighed);
        let unweighed = wired_from(&level, |board, chances| {
            let logs = one_input(board, PartKind::Log, chances);
            let total = total_of(board, logs);
            scaled(board, total, -1.0)
        });
        for (board, message) in [
            (
                sign_left,
                "Case 1: the average surprise should be 0.17, but yours is −0.17. A surprise is \
                 never below 0. The logarithm of a chance is, so its sign has to be turned around.",
            ),
            (
                unweighed,
                "Case 1: the average surprise should be 0.17, but yours is 2408.19. That counts \
                 the surprise of every symbol equally, even of those that never come after “q”. \
                 Each one should count as often as its symbol comes up, so it has to be weighed by \
                 its chance.",
            ),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
    }

    #[test]
    fn a_malformed_surprise_or_average_is_explained() {
        for (text, sound, broken, problem) in [
            (
                SURPRISE,
                "steps_per_unit = 100",
                "steps_per_unit = 0",
                "“chance” needs a steps_per_unit above 0",
            ),
            (
                SURPRISE,
                "lowest = 0.01\nhighest = 1\nsteps_per_unit = 100",
                "chances_after_letters = true",
                "“surprise” can only use single numbers, but “chance” is a list",
            ),
            (
                BEST_POSSIBLE_SCORE,
                "chances_after_letters = true",
                "chances_after_letters = true\nsymbols = 27",
                "“chances” holds the chances after a letter",
            ),
            (
                BEST_POSSIBLE_SCORE,
                "chances = \"q\"",
                "chances = 0.5",
                "case 1 needs a letter for “chances”",
            ),
        ] {
            assert!(text.contains(sound), "{sound}");
            let text = text.replacen(sound, broken, 1);
            let message = Level::parse("3-05.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    fn share_of_total(board: &mut Board, amounts: NodeId) -> NodeId {
        let total = total_of(board, amounts);
        combine(board, PartKind::Divide, [amounts, total])
    }

    fn squared(board: &mut Board, source: NodeId) -> NodeId {
        combine(board, PartKind::Multiply, [source, source])
    }

    #[test]
    fn sharing_out_what_exp_sends_matches_the_fast_softmax() {
        let level = Level::parse("3-06.toml", SCORES_TO_CHANCES).unwrap();
        let wired = wired_from(&level, |board, scores| {
            let amounts = one_input(board, PartKind::Exp, scores);
            share_of_total(board, amounts)
        });
        assert_eq!(
            level.test(&wired).message,
            "All 23 cases pass, including 20 you hadn’t seen. You used the fewest parts possible: 3."
        );
        let fast = with_one_part(&level, PartKind::Softmax, &[]);
        assert_eq!(level.test(&fast).missed, []);
        assert_eq!(level.unlocks, [PartKind::Softmax]);
        assert_eq!(level.case_text(0), "scores\u{a0}[1, −1, 2]");
    }

    #[test]
    fn each_kind_of_wrong_share_is_explained() {
        let level = Level::parse("3-06.toml", SCORES_TO_CHANCES).unwrap();
        let below_0_first = |scores: [f64; 3]| {
            let mut level = Level::parse("3-06.toml", SCORES_TO_CHANCES).unwrap();
            level.cases = vec![vec![Value::List(scores.to_vec())]];
            level
        };
        for (board, message) in [
            (
                wired_from(&level, share_of_total),
                "Case 1: your chance of “a” is −0.5, but a chance can’t be below 0. Its score is \
                 −1, and dividing leaves it below 0. First turn every score into a number above 0.",
            ),
            (
                wired_from(&level, |_, scores| scores),
                "Case 1: your chance of “a” is −1, but a chance can’t be below 0. Your list is \
                 still the scores themselves.",
            ),
            (
                with_one_part(&level, PartKind::Exp, &[]),
                "Case 1: every number is above 0 now, but they add up to 10.48. The chances in a \
                 list have to add up to 1.",
            ),
            (
                wired_from(&level, |board, scores| {
                    let amounts = one_input(board, PartKind::Exp, scores);
                    let total = total_of(board, scores);
                    combine(board, PartKind::Divide, [amounts, total])
                }),
                "Case 1: your list adds up to 5.24, but the chances in a list have to add up to 1. \
                 Every number from Exp was divided by 2, and those numbers add up to 10.48.",
            ),
            (
                wired_from(&level, |board, scores| {
                    let shares = share_of_total(board, scores);
                    one_input(board, PartKind::Exp, shares)
                }),
                "Case 1: your list adds up to 4.97, but the chances in a list have to add up to 1.",
            ),
            (
                wired_from(&level, |board, scores| {
                    let squares = squared(board, scores);
                    share_of_total(board, squares)
                }),
                "Case 1: the chance of “a” should be 0.04, but yours is 0.17. Your chances add up \
                 to 1, but a symbol whose score is 1 higher than another’s has to be 2.72 times as \
                 likely.",
            ),
            (level.empty_board(), "Nothing is reaching “chances” yet."),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
        let shared = wired_from(&level, share_of_total);
        assert_eq!(
            below_0_first([1.0, -2.0, -1.0]).test(&shared).message,
            "Case 1: your chance of the end mark is −0.5, but a chance can’t be below 0. The \
             scores add up to −2, and dividing by that turns every sign around. First turn every \
             score into a number above 0."
        );
        let turned_around = wired_from(&level, |board, scores| {
            let negative = dial_at(board, -1.0);
            combine(board, PartKind::Divide, [scores, negative])
        });
        assert_eq!(
            below_0_first([1.0, 2.0, 1.0]).test(&turned_around).message,
            "Case 1: your chance of the end mark is −1, but a chance can’t be below 0. Every score \
             was divided by −1, and that turns every sign around. First turn every score into a \
             number above 0."
        );
        assert_eq!(
            below_0_first([1.0, -1.0, 0.0]).test(&shared).message,
            "Case 1: your board divides by 0 here, and no number is the answer to that."
        );
    }

    fn graded(level: &Level, wire: impl FnOnce(&mut Board, NodeId, NodeId) -> NodeId) -> Board {
        let mut board = level.empty_board();
        let inputs: Vec<NodeId> = board.inputs().collect();
        let truth = one_input(&mut board, PartKind::LetterInput, inputs[1]);
        let last = wire(&mut board, inputs[0], truth);
        deliver(&mut board, last, 0);
        board
    }

    #[test]
    fn picking_out_one_surprise_matches_the_fast_letter_error() {
        let level = Level::parse("3-07.toml", GRADE_THE_GUESS).unwrap();
        let surprise_first = graded(&level, |board, chances, truth| {
            let surprises = one_input(board, PartKind::Surprise, chances);
            combine(board, PartKind::Dot, [surprises, truth])
        });
        assert_eq!(
            level.test(&surprise_first).message,
            "All 23 cases pass, including 20 you hadn’t seen. You used the fewest parts possible: 3."
        );
        let chance_first = graded(&level, |board, chances, truth| {
            let chance = combine(board, PartKind::Dot, [chances, truth]);
            one_input(board, PartKind::Surprise, chance)
        });
        let mut fast = level.empty_board();
        let inputs: Vec<NodeId> = fast.inputs().collect();
        let part = combine(&mut fast, PartKind::LetterError, [inputs[0], inputs[1]]);
        deliver(&mut fast, part, 0);
        for board in [chance_first, fast] {
            assert_eq!(level.test(&board).missed, []);
        }
        assert_eq!(
            [
                level.case_text(0),
                level.comparisons(&surprise_first, 2)[0].wanted.text()
            ],
            ["chances\u{a0}after “q”, next letter\u{a0}u (21)", "100"]
        );
    }

    #[test]
    fn each_kind_of_wrong_letter_error_is_explained() {
        let level = Level::parse("3-07.toml", GRADE_THE_GUESS).unwrap();
        let wrong = "Case 1: the error should be 0.03, but yours is";
        for (board, message) in [
            (
                graded(&level, |board, chances, truth| {
                    combine(board, PartKind::Dot, [chances, truth])
                }),
                format!(
                    "{wrong} 0.97. That is the chance the letter had. It goes up when the guess \
                     gets better, but an error has to go down."
                ),
            ),
            (
                graded(&level, |board, chances, _| {
                    let surprises = one_input(board, PartKind::Surprise, chances);
                    total_of(board, surprises)
                }),
                format!(
                    "{wrong} 2408.19. That adds up the surprise of every symbol. Only one of them \
                     really came next, and only its surprise counts."
                ),
            ),
            (
                graded(&level, |board, chances, _| {
                    one_input(board, PartKind::EntropyMeter, chances)
                }),
                format!(
                    "{wrong} 0.17. That is the average surprise to expect before the letter is \
                     known. Now it is known, so only the surprise of that letter counts."
                ),
            ),
            (
                graded(&level, |board, chances, truth| {
                    let surprises = one_input(board, PartKind::Surprise, truth);
                    combine(board, PartKind::Dot, [chances, surprises])
                }),
                format!(
                    "{wrong} 3.39. That takes the surprise of the list that says which letter came \
                     next. What needs a grade is how surprising the letter was for the chances."
                ),
            ),
            (
                graded(&level, |board, chances, truth| {
                    let chance = combine(board, PartKind::Dot, [chances, truth]);
                    let one = dial_at(board, 1.0);
                    combine(board, PartKind::Error, [chance, one])
                }),
                "Case 1: the error should be 0.03, but yours is 0.0011. That measures how far the \
                 chance is from 1, so it can never go above 1. A letter with a chance of 0.01 and \
                 one with 0.0001 would be almost equally surprising."
                    .to_owned(),
            ),
            (
                graded(&level, |board, chances, truth| {
                    let surprises = one_input(board, PartKind::Surprise, chances);
                    let error = combine(board, PartKind::Dot, [surprises, truth]);
                    scaled(board, error, -1.0)
                }),
                format!(
                    "{wrong} −0.03. A surprise is never below 0, and the Surprise part has already \
                     turned the sign of the logarithm around. Your board turns it back."
                ),
            ),
            (
                graded(&level, |board, chances, truth| {
                    let chance = combine(board, PartKind::Multiply, [chances, truth]);
                    one_input(board, PartKind::EntropyMeter, chance)
                }),
                "Case 1: the error should be 0.034, but yours is 0.033. That weighs the surprise by \
                 the letter’s chance, as an average does. But this letter really came next, so its \
                 surprise counts in full."
                    .to_owned(),
            ),
            (
                graded(&level, |board, chances, truth| {
                    let chance = combine(board, PartKind::Dot, [chances, truth]);
                    let one = dial_at(board, 1.0);
                    combine(board, PartKind::Subtract, [one, chance])
                }),
                "Case 1: the error should be 0.0345, but yours is 0.0339. That measures how far the \
                 chance is from 1, so it can never go above 1. A letter with a chance of 0.01 and \
                 one with 0.0001 would be almost equally surprising."
                    .to_owned(),
            ),
            (
                graded(&level, |board, chances, truth| {
                    let surprises = one_input(board, PartKind::Surprise, chances);
                    let error = combine(board, PartKind::Dot, [surprises, truth]);
                    scaled(board, error, 2.0)
                }),
                format!("{wrong} 0.07. That is 0.03 too high."),
            ),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
        assert_eq!(
            level.test(&level.empty_board()).message,
            "Nothing is reaching “error” yet."
        );
    }

    #[test]
    fn a_case_shows_enough_decimals_to_see_the_difference() {
        let level = Level::parse("3-07.toml", GRADE_THE_GUESS).unwrap();
        let shown = |board: &Board| level.comparisons(board, 0)[0].texts();
        let weighed = graded(&level, |board, chances, truth| {
            let chance = combine(board, PartKind::Multiply, [chances, truth]);
            one_input(board, PartKind::EntropyMeter, chance)
        });
        let right = graded(&level, |board, chances, truth| {
            let surprises = one_input(board, PartKind::Surprise, chances);
            combine(board, PartKind::Dot, [surprises, truth])
        });
        for (board, texts) in [
            (weighed, [Some("0.034"), Some("0.033")]),
            (right, [Some("0.03"), Some("0.03")]),
            (level.empty_board(), [Some("0.03"), None]),
        ] {
            assert_eq!(shown(&board), texts.map(|text| text.map(str::to_owned)));
        }
    }

    fn softmax_of(board: &mut Board, scores: NodeId) -> NodeId {
        one_input(board, PartKind::Softmax, scores)
    }

    #[test]
    fn chances_minus_the_truth_and_the_fast_part_match_nudges_of_every_score() {
        let level = Level::parse("3-08.toml", BLAME_THE_SCORES).unwrap();
        let wired = graded(&level, |board, scores, truth| {
            let chances = softmax_of(board, scores);
            combine(board, PartKind::Subtract, [chances, truth])
        });
        assert_eq!(
            level.test(&wired).message,
            "All 23 cases pass, including 20 you hadn’t seen. You used the fewest parts possible: 3."
        );
        let mut fast = level.empty_board();
        let inputs: Vec<NodeId> = fast.inputs().collect();
        let part = combine(
            &mut fast,
            PartKind::LetterErrorBackward,
            [inputs[0], inputs[1]],
        );
        deliver(&mut fast, part, 0);
        assert_eq!(level.test(&fast).missed, []);
        assert!(fast.carries_blame(part) && !wired.carries_blame(inputs[0]));

        for (index, case) in level.cases.iter().enumerate() {
            let nudged = level.expected(0, index);
            assert_eq!(nudged.shape(), Shape::List(SYMBOLS));
            for board in [&wired, &fast] {
                let sent = level.results(board, case).next().unwrap().unwrap();
                for (nudged, sent) in nudged.numbers().iter().zip(sent.numbers()) {
                    assert!((nudged - sent).abs() < 1e-7, "{nudged} {sent}");
                }
            }
        }
        let shown = level.results(&wired, &level.cases[0]).next().unwrap();
        assert_eq!(shown.unwrap().text(), "u\u{a0}−0.33 to end\u{a0}0.02");
        assert_eq!(
            level.case_text(1),
            "scores\u{a0}after “q”, next letter\u{a0}i (9)"
        );
        let unlocks = [PartKind::Subtract, PartKind::LetterErrorBackward];
        assert_eq!(level.unlocks, unlocks);
    }

    #[test]
    fn each_kind_of_wrong_blame_for_the_scores_is_explained() {
        let level = Level::parse("3-08.toml", BLAME_THE_SCORES).unwrap();
        for (board, message) in [
            (
                graded(&level, |board, scores, truth| {
                    let chances = softmax_of(board, scores);
                    combine(board, PartKind::Subtract, [truth, chances])
                }),
                "Case 1: your blame points the wrong way for every score. Raising the score of \
                 “u”, the letter that really came next, makes the error fall, so its blame has to \
                 be below 0. Yours is 0.33.",
            ),
            (
                graded(&level, |board, scores, _| softmax_of(board, scores)),
                "Case 1: those are just the chances. “u” really came next, so raising its score \
                 makes the error fall, and its blame should be −0.33. Yours is 0.67.",
            ),
            (
                graded(&level, |_, _, truth| truth),
                "Case 1: that only says which letter came next. The blame also depends on how \
                 likely Babbage thought each symbol was, and here “u” had a chance of 0.67.",
            ),
            (
                graded(&level, |board, scores, truth| {
                    combine(board, PartKind::Subtract, [scores, truth])
                }),
                "Case 1: that works with the scores as they are. Blame depends on the chances that \
                 those scores turn into.",
            ),
            (
                graded(&level, |board, scores, truth| {
                    let chances = softmax_of(board, scores);
                    combine(board, PartKind::Add, [chances, truth])
                }),
                "Case 1: the blame for the score of “u” should be −0.33, but yours is 1.67. \
                 Raising the score of “u” pushes the error down, and your board says the opposite.",
            ),
            (
                graded(&level, |board, scores, _| {
                    let chances = softmax_of(board, scores);
                    combine(board, PartKind::Subtract, [chances, chances])
                }),
                "Case 1: the blame for the score of “u” should be −0.33, but yours is 0. Your \
                 board gives the score of “u” no blame, but it does affect the error.",
            ),
            (
                level.empty_board(),
                "Nothing is reaching “blame for scores” yet.",
            ),
        ] {
            assert_eq!(level.test(&board).message, message);
        }
    }

    #[test]
    fn malformed_scores_and_letter_errors_are_explained() {
        for (text, sound, broken, problem) in [
            (
                SCORES_TO_CHANCES,
                "length = 3\n",
                "",
                "Softmax takes a list, but it would get a single number.",
            ),
            (
                GRADE_THE_GUESS,
                "symbols = 27",
                "symbols = 26",
                "“letter_error” needs an input with all 27 symbols",
            ),
            (
                GRADE_THE_GUESS,
                "chances_after_letters = true",
                "chances_after_letters = true\nscores_after_letters = true",
                "“chances” can’t hold both the chances and the scores after a letter",
            ),
            (
                BLAME_THE_SCORES,
                "scores_after_letters = true",
                "scores_after_letters = true\nlength = 27",
                "“scores” holds the scores after a letter",
            ),
            (
                BLAME_THE_SCORES,
                "symbols = 27",
                "symbols = 26",
                "needs these forward inputs in this order: scores, a list of 27",
            ),
            (
                BLAME_THE_SCORES,
                "blame_for = \"scores\"",
                "blame_for = \"chances\"",
                "with a blame_for that is scores",
            ),
        ] {
            assert!(text.contains(sound), "{sound}");
            let text = text.replacen(sound, broken, 1);
            let text = match sound {
                "length = 3\n" => [
                    ("[1, -1, 2]", "1"),
                    ("[2, 3, 2]", "0"),
                    ("[-2, -1, -2]", "2"),
                ]
                .iter()
                .fold(text, |text, (list, number)| text.replace(list, number)),
                _ => text,
            };
            let message = Level::parse("3-08.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    #[test]
    fn a_level_needs_exactly_three_hints() {
        let first_hint = BLAME_THE_INPUTS
            .lines()
            .find(|line| line.contains("Imagine a going up"))
            .unwrap();
        let text = BLAME_THE_INPUTS.replace(first_hint, "");
        let message = Level::parse("2-04.toml", &text).unwrap_err().to_string();
        assert!(message.contains("length"), "{message}");
    }
}
