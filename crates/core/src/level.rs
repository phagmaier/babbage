use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;

use crate::board::{Board, NodeId, PartKind, Signal};
use crate::number_text::number_text;
use crate::random::Random;
use crate::value::{Shape, Value};

const GENERATED_CASES: usize = 20;
const GENERATED_SEED: u64 = 1;
const GENERATED_STEPS_PER_UNIT: f64 = 2.0;
const NOISE_SEED: u64 = 2;
const NOISY_ANSWER_STEPS_PER_UNIT: f64 = 10.0;
const SHOWN_ERROR_STEPS_PER_UNIT: f64 = 100.0;
const NUDGE: f64 = 1e-4;
const TOLERANCE: f64 = 1e-6;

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
    fewest_parts: usize,
    task: Task,
    cases: Vec<Vec<Value>>,
    visible_cases: usize,
}

#[derive(Debug)]
enum Task {
    Build(Vec<PartKind>),
    BackwardSide {
        part: PartKind,
        blamed_inputs: Vec<usize>,
    },
    MatchPattern(Pattern),
    Tune {
        answers: Vec<f64>,
        error_limit: f64,
    },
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
    lowest: f64,
    highest: f64,
}

#[derive(Debug)]
pub struct Output {
    pub name: String,
}

#[derive(Debug, PartialEq)]
pub struct Comparison<'a> {
    pub wanted_name: &'static str,
    pub wanted: f64,
    pub output: &'a str,
    pub actual: Option<f64>,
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

struct Miss<'a> {
    fault: Fault<'a>,
    output: &'a str,
    expected: f64,
    actual: Option<f64>,
}

enum Fault<'a> {
    WrongBlame {
        input: &'a str,
    },
    WrongGuess,
    WrongResult,
    Cancelling {
        distance: f64,
        when_low: f64,
        when_high: f64,
    },
}

impl Miss<'_> {
    fn explanation(&self, case: usize) -> String {
        let Self {
            fault,
            output,
            expected,
            actual,
        } = self;
        let Some(actual) = *actual else {
            return format!("Nothing is reaching “{output}” yet.");
        };
        let case = case + 1;
        let (expected_text, actual_text) = (number_text(*expected), number_text(actual));
        let wrong_result =
            format!("the {output} should be {expected_text}, but yours is {actual_text}.");
        let (comparison, meaning) = match fault {
            Fault::WrongBlame { input } => (
                format!(
                    "raising {input} by 1 changes the error by {expected_text}, but your board says {actual_text}."
                ),
                blame_meaning(input, *expected, actual),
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
        };
        let meaning = if actual.is_finite() {
            meaning
        } else {
            "The numbers on your board grew too big to use.".to_owned()
        };
        format!("Case {case}: {comparison} {meaning}")
    }
}

fn cancelling_meaning(distance: f64, when_low: f64, when_high: f64) -> String {
    let [distance, when_low, when_high] = [distance, when_low, when_high].map(number_text);
    format!(
        "A guess {distance} too high gives {when_high} and one {distance} too low gives {when_low}. \
         Added up they cancel out to 0, as if both guesses were right."
    )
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
            board.add_input(input.signal, input.shape);
        }
        for _ in &self.outputs {
            board.add_output();
        }
        board
    }

    pub fn visible_cases(&self) -> usize {
        self.visible_cases
    }

    pub fn values_on(&self, board: &Board, case: usize) -> BTreeMap<NodeId, Value> {
        let values = self.cases.get(case).into_iter().flatten().cloned();
        board.inputs().zip(values).collect()
    }

    pub fn values_inside(
        &self,
        part: PartKind,
        arriving: impl IntoIterator<Item = Option<Value>>,
        dials: &[f64],
    ) -> Vec<Option<Value>> {
        let mut values: Vec<_> = arriving.into_iter().collect();
        let mut remaining = dials.iter().copied();
        let ingredients = self.inputs.iter().take(part.built_from().len());
        for input in ingredients.skip(values.len()) {
            values.push(match input.shape {
                Shape::Number => remaining.next().map(Value::Number),
                Shape::List(length) => Some(Value::List(remaining.by_ref().take(length).collect())),
            });
        }
        values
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
        self.inputs
            .iter()
            .zip(values)
            .map(|(input, value)| format!("{}\u{a0}{}", input.name, value.text()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn comparisons(&self, board: &Board, case: usize) -> Vec<Comparison<'_>> {
        let wanted_name = match self.task {
            Task::Build(_) => "needed",
            Task::MatchPattern(_) | Task::Tune { .. } => "answer",
            Task::BackwardSide { .. } => return Vec::new(),
        };
        let Some(values) = self.cases.get(case) else {
            return Vec::new();
        };
        self.outputs
            .iter()
            .zip(self.results(board, values))
            .enumerate()
            .map(|(index, (output, actual))| Comparison {
                wanted_name,
                wanted: self.expected(index, case),
                output: &output.name,
                actual,
            })
            .collect()
    }

    pub fn error_limit(&self) -> Option<f64> {
        match self.task {
            Task::Tune { error_limit, .. } => Some(error_limit),
            _ => None,
        }
    }

    pub fn average_error(&self, board: &Board) -> Option<f64> {
        self.error_limit()?;
        let misses = self.distances(board)?;
        let total: f64 = misses.iter().map(|distance| distance.powi(2)).sum();
        Some(total / misses.len() as f64)
    }

    fn distances(&self, board: &Board) -> Option<Vec<f64>> {
        (0..self.cases.len())
            .map(|case| {
                let guess = self.results(board, &self.cases[case]).next()??;
                Some((guess - self.expected(0, case)).abs())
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

    fn first_miss(&self, board: &Board, case: usize) -> Option<Miss<'_>> {
        let values = &self.cases[case];
        let (output, actual) =
            self.results(board, values)
                .enumerate()
                .find(|(output, actual)| {
                    let expected = self.expected(*output, case);
                    !actual.is_some_and(|actual| agree(expected, actual))
                })?;
        Some(Miss {
            fault: self.fault(board, output, values, actual),
            output: &self.outputs[output].name,
            expected: self.expected(output, case),
            actual,
        })
    }

    fn results(&self, board: &Board, case: &[Value]) -> impl Iterator<Item = Option<f64>> {
        let values = board.evaluate(&board.inputs().zip(case.iter().cloned()).collect());
        let outputs: Vec<NodeId> = board.outputs().collect();
        outputs
            .into_iter()
            .map(move |output| values.get(&output)?.single())
    }

    fn fault(
        &self,
        board: &Board,
        output: usize,
        case: &[Value],
        actual: Option<f64>,
    ) -> Fault<'_> {
        match &self.task {
            Task::BackwardSide { blamed_inputs, .. } => Fault::WrongBlame {
                input: &self.inputs[blamed_inputs[output]].name,
            },
            Task::MatchPattern(_) | Task::Tune { .. } => Fault::WrongGuess,
            Task::Build(parts) if parts[output] == PartKind::Error => self
                .cancelling(board, case, actual)
                .unwrap_or(Fault::WrongResult),
            Task::Build(_) => Fault::WrongResult,
        }
    }

    fn cancelling(&self, board: &Board, case: &[Value], actual: Option<f64>) -> Option<Fault<'_>> {
        let &[Value::Number(guess), Value::Number(answer)] = case else {
            return None;
        };
        let actual = actual?;
        let mirrored = self
            .results(board, &[2.0 * answer - guess, answer].map(Value::Number))
            .next()??;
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

    fn expected(&self, output: usize, case_index: usize) -> f64 {
        let case = &self.cases[case_index];
        match &self.task {
            Task::BackwardSide {
                part,
                blamed_inputs,
            } => self.blame_by_nudging(*part, blamed_inputs[output], case),
            Task::MatchPattern(pattern) => pattern.answer(case),
            Task::Tune { answers, .. } => answers[case_index],
            Task::Build(parts) => {
                let part = parts[output];
                let ingredients = &case[..part.built_from().len()];
                let (inputs, dials) = ingredients.split_at(part.input_count());
                let dials: Vec<f64> = dials.iter().flat_map(Value::numbers).copied().collect();
                part.output(inputs, &dials).numbers()[0]
            }
        }
    }

    fn blame_by_nudging(&self, part: PartKind, nudged_input: usize, case: &[Value]) -> f64 {
        let error_after = |nudge: f64| {
            let mut forward = Vec::new();
            let mut incoming_blame = 0.0;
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
            part.output(&forward, &[]).numbers()[0] * incoming_blame
        };
        (error_after(NUDGE) - error_after(-NUDGE)) / (2.0 * NUDGE)
    }

    fn praise(&self, parts_used: usize) -> String {
        let cases = format!(
            "All {} cases pass, including {GENERATED_CASES} you hadn’t seen.",
            self.cases.len()
        );
        format!("{cases} {}", self.parts_verdict(parts_used))
    }

    fn parts_verdict(&self, parts_used: usize) -> String {
        let fewest = self.fewest_parts;
        if parts_used <= fewest {
            format!("You used the fewest parts possible: {parts_used}.")
        } else {
            format!("You used {parts_used} parts. Optional goal: do it with {fewest}.")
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
    cases: Vec<BTreeMap<String, Value>>,
    inputs: Vec<InputEntry>,
    outputs: Vec<OutputEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputEntry {
    name: String,
    signal: SignalName,
    length: Option<usize>,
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

impl LevelFile {
    fn into_level(self) -> Result<Level, String> {
        let parts = parts_named(&self.parts)?;
        let unlocks = parts_named(&self.unlocks)?;
        let inputs = self
            .inputs
            .into_iter()
            .map(InputEntry::into_input)
            .collect::<Result<Vec<_>, _>>()?;
        let outputs = self.outputs;
        if outputs.is_empty() {
            return Err("there are no outputs, so there is nothing to solve".to_owned());
        }
        let names = inputs.iter().map(|input| &input.name);
        refuse_repeats(names.chain(outputs.iter().map(|output| &output.name)))?;
        let mut task = match (&self.builds, &self.backward_side_of, &self.pattern) {
            (Some(parts), None, None) => build(parts_named(parts)?, &inputs, &outputs)?,
            (None, Some(part), None) => backward_side(part_named(part)?, &inputs, &outputs)?,
            (None, None, Some(pattern)) => Task::MatchPattern(pattern.read(&inputs, &outputs)?),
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
        if cases.is_empty() {
            return Err("there are no cases to show".to_owned());
        }
        let visible_cases = cases.len();
        cases.extend(generated_cases(&inputs));
        let noise = self.pattern.map_or(0.0, |pattern| pattern.noise);
        task = with_error_limit(task, self.error_limit, noise, &cases)?;

        Ok(Level {
            title: self.title,
            story: self.story,
            goal: self.goal,
            ending: self.ending,
            hints: self.hints,
            parts,
            unlocks,
            inputs,
            outputs: outputs
                .into_iter()
                .map(|output| Output { name: output.name })
                .collect(),
            fewest_parts: self.fewest_parts,
            task,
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
        if self.length == Some(0) {
            return Err(format!("“{name}” needs a length of at least 1"));
        }
        Ok(Input {
            name,
            shape: self.length.map_or(Shape::Number, Shape::List),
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
        (Task::MatchPattern(pattern), Some(error_limit)) => {
            if !(error_limit.is_finite() && error_limit > 0.0) {
                return Err("the error_limit needs to be above 0".to_owned());
            }
            Ok(Task::Tune {
                answers: noisy_answers(&pattern, noise, cases),
                error_limit,
            })
        }
        (_, Some(_)) => Err("an error_limit needs a pattern".to_owned()),
        (_, None) if noise > 0.0 => {
            Err("a pattern with noise can’t be matched, so it needs an error_limit".to_owned())
        }
        (task, None) => Ok(task),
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

fn refuse_dials(kind: PartKind) -> Result<(), String> {
    if kind.dial_count() == 0 {
        return Ok(());
    }
    Err(format!(
        "“{}” has dials, so its settings would be unknown",
        kind.name()
    ))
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
    let (arriving, dials) = inputs[..needed.len()].split_at(part.input_count());
    let shapes: Vec<_> = arriving.iter().map(|input| Some(input.shape)).collect();
    part.output_shape(&shapes)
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

fn backward_side(
    part: PartKind,
    inputs: &[Input],
    outputs: &[OutputEntry],
) -> Result<Task, String> {
    let blamed_inputs = outputs
        .iter()
        .map(|output| output.blamed_input(inputs))
        .collect::<Result<_, _>>()?;
    refuse_dials(part)?;
    refuse_lists("a backward side", inputs)?;
    check_signals(part, inputs)?;
    Ok(Task::BackwardSide {
        part,
        blamed_inputs,
    })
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
            let given = value.shape();
            if given != needed {
                return Err(format!("needs {needed} for “{name}”, not {given}"));
            }
            if !value.numbers().iter().all(|number| number.is_finite()) {
                return Err(format!("needs ordinary numbers for “{name}”"));
            }
            Ok(value.clone())
        })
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
    let mut number = || {
        let value = random.between(input.lowest, input.highest);
        (value * GENERATED_STEPS_PER_UNIT).round() / GENERATED_STEPS_PER_UNIT
    };
    match input.shape {
        Shape::Number => Value::Number(number()),
        Shape::List(length) => Value::List((0..length).map(|_| number()).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Socket;

    const BLAME_THE_INPUTS: &str = include_str!("../../../game/levels/2-04.toml");
    const ONE_DIAL: &str = include_str!("../../../game/levels/1-01.toml");
    const A_HEAD_START: &str = include_str!("../../../game/levels/1-02.toml");
    const HOW_WRONG: &str = include_str!("../../../game/levels/1-03.toml");
    const THE_WHOLE_PILE: &str = include_str!("../../../game/levels/1-04.toml");
    const MORE_CLUES: &str = include_str!("../../../game/levels/1-05.toml");
    const BUNDLES: &str = include_str!("../../../game/levels/1-06.toml");
    const TUNE_IT_BY_HAND: &str = include_str!("../../../game/levels/1-07.toml");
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
            let miss = Miss {
                fault: Fault::WrongBlame { input: "a" },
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
        for case in 0..level.cases.len() {
            let number = |index: usize| level.cases[case][index].single().unwrap();
            assert!(agree(number(B) * number(BLAME), level.expected(0, case)));
            assert!(agree(number(A) * number(BLAME), level.expected(1, case)));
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
        let sum = combine(&mut board, PartKind::Add, [product.unwrap(), start]);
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
            (comparison.wanted, comparison.actual)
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

    fn scaled(board: &mut Board, source: NodeId, setting: f64) -> NodeId {
        let dial = board.add_part(PartKind::Dial);
        board.turn_dial(dial, 0, setting);
        combine(board, PartKind::Multiply, [source, dial])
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
                wanted: 9.0,
                output: "error",
                actual: Some(7.0),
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
        assert_eq!(values[&products], Value::List(vec![6.0, 7.0, -2.0]));
        assert_eq!(values[&neuron], Value::Number(13.0));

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
                assert!(agree(wired.unwrap(), fast.unwrap()));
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
        assert_ne!(level.comparisons(&board, 0)[0].actual, Some(14.6));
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
        let answers = (0..level.cases.len()).map(|case| level.comparisons(&board, case)[0].wanted);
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
    fn a_malformed_list_is_explained() {
        let breakages = [
            (
                "[4, 10, 5]",
                "[4, 10]",
                "case 1 needs a list of 3 for “clues”, not a list of 2",
            ),
            ("[4, 10, 5]", "4", "not a single number"),
            ("[4, 10, 5]", "\"4\"", "a number or a list of numbers"),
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
