use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;

use crate::board::{Board, NodeId, PartKind, Signal};
use crate::number_text::number_text;
use crate::random::Random;

const GENERATED_CASES: usize = 20;
const GENERATED_SEED: u64 = 1;
const GENERATED_STEPS_PER_UNIT: f64 = 2.0;
const NUDGE: f64 = 1e-4;
const TOLERANCE: f64 = 1e-6;

#[derive(Debug)]
pub struct Level {
    pub title: String,
    pub story: Vec<String>,
    pub goal: String,
    pub hints: [String; 3],
    pub parts: Vec<PartKind>,
    pub unlocks: Vec<PartKind>,
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
    fewest_parts: usize,
    backward_side_of: PartKind,
    cases: Vec<Vec<f64>>,
    visible_cases: usize,
}

#[derive(Debug)]
pub struct Input {
    pub name: String,
    signal: Signal,
    lowest: f64,
    highest: f64,
}

#[derive(Debug)]
pub struct Output {
    pub name: String,
    blamed_input: usize,
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub missed: Vec<usize>,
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

struct Miss<'a> {
    input: &'a str,
    output: &'a str,
    expected: f64,
    actual: Option<f64>,
}

impl Miss<'_> {
    fn explanation(&self, case: usize) -> String {
        let Self {
            input,
            output,
            expected,
            actual,
        } = self;
        let Some(actual) = *actual else {
            return format!("Nothing is reaching “{output}” yet.");
        };
        format!(
            "Case {}: raising {input} by 1 changes the error by {}, but your board says {}. {}",
            case + 1,
            number_text(*expected),
            number_text(actual),
            self.meaning(actual)
        )
    }

    fn meaning(&self, actual: f64) -> String {
        let Self {
            input, expected, ..
        } = self;
        let is_harmless = expected.abs() <= TOLERANCE;
        if !actual.is_finite() {
            "The numbers on your board grew too big to use.".to_owned()
        } else if is_harmless {
            format!("Here {input} doesn’t affect the error, so it should get no blame.")
        } else if actual.abs() <= TOLERANCE {
            format!("Your board gives {input} no blame, but it does affect the error.")
        } else if actual.signum() != expected.signum() {
            let direction = if *expected > 0.0 { "up" } else { "down" };
            format!(
                "Raising {input} pushes the error {direction}, and your board says the opposite."
            )
        } else if actual.abs() > expected.abs() {
            format!("That is too much blame for {input}.")
        } else {
            format!("That is too little blame for {input}.")
        }
    }
}

impl Level {
    pub fn parse(file_name: &str, text: &str) -> Result<Self, LevelProblem> {
        let file: LevelFile = toml::from_str(text).map_err(|error| LevelProblem {
            file_name: file_name.to_owned(),
            line: error.span().map(|span| line_at(text, span.start)),
            problem: error.message().to_owned(),
        })?;
        file.into_level()
            .map_err(|problem| LevelProblem::new(file_name, problem))
    }

    pub fn empty_board(&self) -> Board {
        let mut board = Board::default();
        for input in &self.inputs {
            board.add_input(input.signal);
        }
        for _ in &self.outputs {
            board.add_output();
        }
        board
    }

    pub fn visible_cases(&self) -> usize {
        self.visible_cases
    }

    pub fn values_on(&self, board: &Board, case: usize) -> BTreeMap<NodeId, f64> {
        let values = self.cases.get(case).into_iter().flatten().copied();
        board.inputs().zip(values).collect()
    }

    pub fn case_text(&self, case: usize) -> String {
        let values = self.cases.get(case).into_iter().flatten();
        self.inputs
            .iter()
            .zip(values)
            .map(|(input, value)| format!("{}\u{a0}{}", input.name, number_text(*value)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn test(&self, board: &Board) -> Report {
        let misses: Vec<(usize, Miss)> = (0..self.cases.len())
            .filter_map(|case| Some((case, self.first_miss(board, case)?)))
            .collect();
        Report {
            message: misses.first().map_or_else(
                || self.praise(board.part_count()),
                |(case, miss)| miss.explanation(*case),
            ),
            missed: misses.into_iter().map(|(case, _)| case).collect(),
        }
    }

    fn first_miss(&self, board: &Board, case: usize) -> Option<Miss<'_>> {
        let values = board.evaluate(&self.values_on(board, case));
        self.outputs
            .iter()
            .zip(board.outputs())
            .map(|(output, node)| Miss {
                input: &self.inputs[output.blamed_input].name,
                output: &output.name,
                expected: self.blame_by_nudging(output.blamed_input, &self.cases[case]),
                actual: values.get(&node).copied(),
            })
            .find(|miss| {
                !miss
                    .actual
                    .is_some_and(|actual| agree(miss.expected, actual))
            })
    }

    fn blame_by_nudging(&self, nudged_input: usize, case: &[f64]) -> f64 {
        let error_after = |nudge: f64| {
            let mut forward = Vec::new();
            let mut incoming_blame = 0.0;
            for (index, (input, value)) in self.inputs.iter().zip(case).enumerate() {
                match input.signal {
                    Signal::Forward if index == nudged_input => forward.push(value + nudge),
                    Signal::Forward => forward.push(*value),
                    Signal::Blame => incoming_blame = *value,
                }
            }
            self.backward_side_of.output(&forward) * incoming_blame
        };
        (error_after(NUDGE) - error_after(-NUDGE)) / (2.0 * NUDGE)
    }

    fn praise(&self, parts_used: usize) -> String {
        let cases = format!(
            "All {} cases pass, including {GENERATED_CASES} you hadn’t seen.",
            self.cases.len()
        );
        let fewest = self.fewest_parts;
        if parts_used <= fewest {
            format!("{cases} You used the fewest parts possible: {parts_used}.")
        } else {
            format!("{cases} You used {parts_used} parts. Optional goal: do it with {fewest}.")
        }
    }
}

fn agree(expected: f64, actual: f64) -> bool {
    (actual - expected).abs() <= TOLERANCE * expected.abs().max(1.0)
}

fn line_at(text: &str, position: usize) -> usize {
    text.bytes()
        .take(position)
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelFile {
    title: String,
    story: Vec<String>,
    goal: String,
    hints: [String; 3],
    parts: Vec<String>,
    unlocks: Vec<String>,
    fewest_parts: usize,
    backward_side_of: String,
    cases: Vec<BTreeMap<String, f64>>,
    inputs: Vec<InputEntry>,
    outputs: Vec<OutputEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputEntry {
    name: String,
    signal: SignalName,
    lowest: f64,
    highest: f64,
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
    blame_for: String,
}

impl LevelFile {
    fn into_level(self) -> Result<Level, String> {
        let parts = parts_named(&self.parts)?;
        let unlocks = parts_named(&self.unlocks)?;
        let inputs = self
            .inputs
            .into_iter()
            .map(InputEntry::into_input)
            .collect::<Result<Vec<_>, _>>()?;
        let outputs = self
            .outputs
            .into_iter()
            .map(|output| output.into_output(&inputs))
            .collect::<Result<Vec<_>, _>>()?;
        if outputs.is_empty() {
            return Err("there are no outputs, so there is nothing to solve".to_owned());
        }
        let names = inputs.iter().map(|input| &input.name);
        refuse_repeats(names.chain(outputs.iter().map(|output| &output.name)))?;
        let backward_side_of = part_named(&self.backward_side_of)?;
        check_signals(backward_side_of, &inputs)?;

        let mut cases = self
            .cases
            .iter()
            .enumerate()
            .map(|(index, case)| {
                case_values(case, &inputs)
                    .map_err(|problem| format!("case {} {problem}", index + 1))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if cases.is_empty() {
            return Err("there are no cases to show".to_owned());
        }
        let visible_cases = cases.len();
        cases.extend(generated_cases(&inputs));

        Ok(Level {
            title: self.title,
            story: self.story,
            goal: self.goal,
            hints: self.hints,
            parts,
            unlocks,
            inputs,
            outputs,
            fewest_parts: self.fewest_parts,
            backward_side_of,
            cases,
            visible_cases,
        })
    }
}

impl InputEntry {
    fn into_input(self) -> Result<Input, String> {
        let name = self.name;
        if !(self.lowest.is_finite() && self.highest.is_finite() && self.lowest < self.highest) {
            return Err(format!(
                "“{name}” needs a lowest value below its highest value"
            ));
        }
        Ok(Input {
            name,
            signal: match self.signal {
                SignalName::Forward => Signal::Forward,
                SignalName::Blame => Signal::Blame,
            },
            lowest: self.lowest,
            highest: self.highest,
        })
    }
}

impl OutputEntry {
    fn into_output(self, inputs: &[Input]) -> Result<Output, String> {
        let blamed_input = inputs
            .iter()
            .position(|input| input.signal == Signal::Forward && input.name == self.blame_for)
            .ok_or_else(|| {
                format!(
                    "“{}” wants the blame for “{}”, which is not a forward input",
                    self.name, self.blame_for
                )
            })?;
        Ok(Output {
            name: self.name,
            blamed_input,
        })
    }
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

fn check_signals(kind: PartKind, inputs: &[Input]) -> Result<(), String> {
    let count = |signal| inputs.iter().filter(|input| input.signal == signal).count();
    let (forward, blame) = (count(Signal::Forward), count(Signal::Blame));
    let needed = kind.input_count();
    if (forward, blame) == (needed, 1) {
        return Ok(());
    }
    Err(format!(
        "the backward side of “{}” needs {needed} forward inputs and 1 blame input, not {forward} and {blame}",
        kind.name()
    ))
}

fn case_values(case: &BTreeMap<String, f64>, inputs: &[Input]) -> Result<Vec<f64>, String> {
    if let Some(name) = case
        .keys()
        .find(|name| !inputs.iter().any(|input| input.name == **name))
    {
        return Err(format!("gives a value for “{name}”, which is not an input"));
    }
    inputs
        .iter()
        .map(|input| match case.get(&input.name) {
            Some(value) if value.is_finite() => Ok(*value),
            Some(_) => Err(format!("needs an ordinary number for “{}”", input.name)),
            None => Err(format!("has no value for “{}”", input.name)),
        })
        .collect()
}

fn generated_cases(inputs: &[Input]) -> Vec<Vec<f64>> {
    let mut random = Random::from_seed(GENERATED_SEED);
    (0..GENERATED_CASES)
        .map(|_| {
            inputs
                .iter()
                .map(|input| {
                    let value = random.between(input.lowest, input.highest);
                    (value * GENERATED_STEPS_PER_UNIT).round() / GENERATED_STEPS_PER_UNIT
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Socket;

    const BLAME_THE_INPUTS: &str = include_str!("../../../game/levels/2-04.toml");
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

    fn combine(board: &mut Board, kind: PartKind, sources: [NodeId; 2]) -> NodeId {
        let part = board.add_part(kind);
        for (slot, source) in sources.into_iter().enumerate() {
            board.connect(source, Socket { node: part, slot }).unwrap();
        }
        part
    }

    fn deliver(board: &mut Board, source: NodeId, output: usize) {
        let node = board.outputs().nth(output).unwrap();
        board.connect(source, Socket { node, slot: 0 }).unwrap();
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
            let miss = Miss {
                input: "a",
                output: "blame for a",
                expected,
                actual: Some(actual),
            };
            let explanation = miss.explanation(4);
            assert!(explanation.starts_with("Case 5:"));
            assert!(explanation.contains(meaning), "{explanation}");
        }
    }

    #[test]
    fn nudging_matches_the_product_rule_on_every_case() {
        let level = blame_the_inputs();
        for case in &level.cases {
            assert!(agree(
                case[B] * case[BLAME],
                level.blame_by_nudging(A, case)
            ));
            assert!(agree(
                case[A] * case[BLAME],
                level.blame_by_nudging(B, case)
            ));
        }
    }

    #[test]
    fn a_malformed_file_reports_its_name_and_the_problem() {
        let breakages = [
            ("title = ", "titel = ", "line 1: unknown field `titel`"),
            ("goal = \"", "goal = ", "line 6"),
            ("fewest_parts = 2\n", "", "missing field `fewest_parts`"),
            (
                "\"multiply\", \"add\"",
                "\"divide\"",
                "no part called “divide”",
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
                "case 2 needs an ordinary number",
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
