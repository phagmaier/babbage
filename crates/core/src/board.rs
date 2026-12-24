use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::slice;

use crate::letter_model::{chances_counted_in, softmax};
use crate::names::{CONTEXT_LETTERS, SYMBOLS, pair_counts};
use crate::value::{Shape, Value};

pub const DIAL_LIMIT: f64 = 10.0;
const DIAL_STEPS_PER_UNIT: f64 = 100.0;
pub const NEURON_CLUES: usize = 3;
pub const LAYER_NEURONS: usize = 3;
const NEURON_DIALS: usize = NEURON_CLUES + 1;
const CONTEXT_CLUES: usize = CONTEXT_LETTERS * SYMBOLS;
pub const HIDDEN_NEURONS: usize = 128;
const BUNDLE_PLACES: usize = 3;
const SAME_WITHIN: f64 = 1e-6;
const DARKEST_SHADE: u8 = 24;
const LOWEST_LOG: f64 = -100.0;
pub const NUDGE: f64 = 0.1;
pub const INCOMING_BLAME: &str = "incoming blame";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Socket {
    pub node: NodeId,
    pub slot: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Outlet {
    pub node: NodeId,
    pub slot: usize,
}

impl From<NodeId> for Outlet {
    fn from(node: NodeId) -> Self {
        Self { node, slot: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Forward,
    Blame,
}

#[derive(Debug, PartialEq)]
pub struct Blame {
    pub for_inputs: Vec<Value>,
    pub for_dials: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Dial,
    Multiply,
    Add,
    Error,
    AverageError,
    SeveralDials,
    Total,
    Dot,
    Neuron,
    Layer,
    Bend,
    Nudge,
    Step,
    AddBackward,
    MultiplyBackward,
    ErrorBackward,
    TotalBackward,
    NeuronBackward,
    SplitBackward,
    Match,
    Bundle,
    LetterInput,
    Tally,
    Divide,
    CountTable,
    Log,
    Surprise,
    EntropyMeter,
    Exp,
    Softmax,
    LetterError,
    Subtract,
    LetterErrorBackward,
    LetterLayer,
    ContextInput,
    HiddenLayer,
    ScoreLayer,
}

impl PartKind {
    const ALL: [Self; 37] = [
        Self::Dial,
        Self::Multiply,
        Self::Add,
        Self::Error,
        Self::AverageError,
        Self::SeveralDials,
        Self::Total,
        Self::Dot,
        Self::Neuron,
        Self::Layer,
        Self::Bend,
        Self::Nudge,
        Self::Step,
        Self::AddBackward,
        Self::MultiplyBackward,
        Self::ErrorBackward,
        Self::TotalBackward,
        Self::NeuronBackward,
        Self::SplitBackward,
        Self::Match,
        Self::Bundle,
        Self::LetterInput,
        Self::Tally,
        Self::Divide,
        Self::CountTable,
        Self::Log,
        Self::Surprise,
        Self::EntropyMeter,
        Self::Exp,
        Self::Softmax,
        Self::LetterError,
        Self::Subtract,
        Self::LetterErrorBackward,
        Self::LetterLayer,
        Self::ContextInput,
        Self::HiddenLayer,
        Self::ScoreLayer,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dial => "dial",
            Self::Multiply => "multiply",
            Self::Add => "add",
            Self::Error => "error",
            Self::AverageError => "average_error",
            Self::SeveralDials => "several_dials",
            Self::Total => "total",
            Self::Dot => "dot",
            Self::Neuron => "neuron",
            Self::Layer => "layer",
            Self::Bend => "bend",
            Self::Nudge => "nudge",
            Self::Step => "step",
            Self::AddBackward => "add_backward",
            Self::MultiplyBackward => "multiply_backward",
            Self::ErrorBackward => "error_backward",
            Self::TotalBackward => "total_backward",
            Self::NeuronBackward => "neuron_backward",
            Self::SplitBackward => "split_backward",
            Self::Match => "match",
            Self::Bundle => "bundle",
            Self::LetterInput => "letter_input",
            Self::Tally => "tally",
            Self::Divide => "divide",
            Self::CountTable => "count_table",
            Self::Log => "log",
            Self::Surprise => "surprise",
            Self::EntropyMeter => "entropy_meter",
            Self::Exp => "exp",
            Self::Softmax => "softmax",
            Self::LetterError => "letter_error",
            Self::Subtract => "subtract",
            Self::LetterErrorBackward => "letter_error_backward",
            Self::LetterLayer => "letter_layer",
            Self::ContextInput => "context_input",
            Self::HiddenLayer => "hidden_layer",
            Self::ScoreLayer => "score_layer",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Dial => "Dial",
            Self::Multiply => "Multiply ×",
            Self::Add => "Add +",
            Self::Error => "Error",
            Self::AverageError => "Average error",
            Self::SeveralDials => "Several dials",
            Self::Total => "Total",
            Self::Dot => "Dot",
            Self::Neuron => "Neuron",
            Self::Layer => "Layer",
            Self::Bend => "Bend",
            Self::Nudge => "Nudge",
            Self::Step => "Step",
            Self::AddBackward => "Add, backward",
            Self::MultiplyBackward => "Multiply, backward",
            Self::ErrorBackward => "Error, backward",
            Self::TotalBackward => "Total, backward",
            Self::NeuronBackward => "Neuron, backward",
            Self::SplitBackward => "Split, backward",
            Self::Match => "Match",
            Self::Bundle => "Bundle",
            Self::LetterInput => "Letter input",
            Self::Tally => "Tally",
            Self::Divide => "Divide ÷",
            Self::CountTable => "Count table",
            Self::Log => "Log",
            Self::Surprise => "Surprise",
            Self::EntropyMeter => "Entropy meter",
            Self::Exp => "Exp",
            Self::Softmax => "Softmax",
            Self::LetterError => "Letter error",
            Self::Subtract => "Subtract −",
            Self::LetterErrorBackward => "Letter error, backward",
            Self::LetterLayer => "Letter layer",
            Self::ContextInput => "Context input",
            Self::HiddenLayer => "Hidden layer",
            Self::ScoreLayer => "Score layer",
        }
    }

    pub fn backward_side(self) -> Option<Self> {
        match self {
            Self::Add => Some(Self::AddBackward),
            Self::Multiply => Some(Self::MultiplyBackward),
            Self::Error => Some(Self::ErrorBackward),
            Self::Total => Some(Self::TotalBackward),
            Self::Neuron => Some(Self::NeuronBackward),
            Self::LetterError => Some(Self::LetterErrorBackward),
            _ => None,
        }
    }

    fn sends_blame(self) -> bool {
        matches!(
            self,
            Self::AddBackward
                | Self::MultiplyBackward
                | Self::ErrorBackward
                | Self::TotalBackward
                | Self::NeuronBackward
                | Self::SplitBackward
                | Self::LetterErrorBackward
        )
    }

    fn needs(self) -> &'static [Need] {
        match self {
            Self::Dial => &[],
            Self::AddBackward | Self::Bend | Self::Log | Self::Surprise | Self::Exp => {
                &[Need::Anything]
            }
            Self::Multiply | Self::Add | Self::SplitBackward | Self::Subtract => {
                &[Need::Anything; 2]
            }
            Self::MultiplyBackward => &[Need::Anything; 3],
            Self::Error | Self::Nudge | Self::Step | Self::ErrorBackward => &[Need::Number; 2],
            Self::SeveralDials => &[Need::Number; 3],
            Self::Bundle => &[Need::Number; BUNDLE_PLACES],
            Self::AverageError => &[Need::Number; 4],
            Self::Total | Self::EntropyMeter | Self::Softmax => &[Need::AnyList],
            Self::Dot => &[Need::AnyList; 2],
            Self::Neuron | Self::Layer => &[Need::ListOf(NEURON_CLUES)],
            Self::TotalBackward
            | Self::Match
            | Self::LetterInput
            | Self::Tally
            | Self::CountTable => &[Need::Number],
            Self::Divide => &[Need::Anything, Need::Number],
            Self::NeuronBackward => &[Need::ListOf(NEURON_CLUES), Need::Number],
            Self::LetterError | Self::LetterErrorBackward => &[Need::ListOf(SYMBOLS), Need::Number],
            Self::LetterLayer => &[Need::ListOf(SYMBOLS)],
            Self::ContextInput => &[Need::ListOf(CONTEXT_LETTERS)],
            Self::HiddenLayer => &[Need::ListOf(CONTEXT_CLUES)],
            Self::ScoreLayer => &[Need::ListOf(HIDDEN_NEURONS)],
        }
    }

    pub fn input_count(self) -> usize {
        self.needs().len()
    }

    pub fn input_names(self) -> &'static [&'static str] {
        match self {
            Self::Error | Self::ErrorBackward => &["guess", "answer"],
            Self::AverageError => &["guess A", "answer A", "guess B", "answer B"],
            Self::Dot => &["list A", "list B"],
            Self::Neuron
            | Self::Layer
            | Self::LetterLayer
            | Self::HiddenLayer
            | Self::ScoreLayer => &["clues"],
            Self::ContextInput => &["letters"],
            Self::Nudge => &["error", "nudged error"],
            Self::Step => &["setting", "slope"],
            Self::AddBackward | Self::TotalBackward => &[INCOMING_BLAME],
            Self::MultiplyBackward => &["a", "b", INCOMING_BLAME],
            Self::NeuronBackward => &["clues", INCOMING_BLAME],
            Self::SplitBackward => &["road A", "road B"],
            Self::Match => &["number"],
            Self::LetterInput | Self::Tally | Self::CountTable => &["letter"],
            Self::Divide => &["amount", "divided by"],
            Self::Surprise => &["chance"],
            Self::EntropyMeter => &["chances"],
            Self::Softmax => &["scores"],
            Self::LetterError => &["chances", "next letter"],
            Self::LetterErrorBackward => &["scores", "next letter"],
            Self::Subtract => &["amount", "take away"],
            Self::Dial
            | Self::Multiply
            | Self::Add
            | Self::SeveralDials
            | Self::Total
            | Self::Bend
            | Self::Bundle
            | Self::Log
            | Self::Exp => &[],
        }
    }

    pub fn output_names(self) -> &'static [&'static str] {
        match self {
            Self::AddBackward | Self::MultiplyBackward => &["blame for a", "blame for b"],
            Self::ErrorBackward => &["blame for guess"],
            Self::TotalBackward => &["blame for list"],
            Self::NeuronBackward => &["blame for dials", "blame for start"],
            Self::SplitBackward => &["blame for value"],
            Self::LetterErrorBackward => &["blame for scores"],
            _ => &[],
        }
    }

    pub fn output_count(self) -> usize {
        self.output_names().len().max(1)
    }

    pub fn dial_count(self) -> usize {
        match self {
            Self::Dial | Self::Step | Self::Match => 1,
            Self::SeveralDials => 3,
            Self::Neuron => NEURON_DIALS,
            Self::Layer => LAYER_NEURONS * NEURON_DIALS,
            Self::LetterLayer => (SYMBOLS + 1) * SYMBOLS,
            Self::HiddenLayer => (CONTEXT_CLUES + 1) * HIDDEN_NEURONS,
            Self::ScoreLayer => (HIDDEN_NEURONS + 1) * SYMBOLS,
            Self::Multiply
            | Self::Add
            | Self::Error
            | Self::AverageError
            | Self::Total
            | Self::Dot
            | Self::Bend
            | Self::Nudge
            | Self::AddBackward
            | Self::MultiplyBackward
            | Self::ErrorBackward
            | Self::TotalBackward
            | Self::NeuronBackward
            | Self::SplitBackward
            | Self::Bundle
            | Self::LetterInput
            | Self::Tally
            | Self::Divide
            | Self::CountTable
            | Self::Log
            | Self::Surprise
            | Self::EntropyMeter
            | Self::Exp
            | Self::Softmax
            | Self::LetterError
            | Self::Subtract
            | Self::LetterErrorBackward
            | Self::ContextInput => 0,
        }
    }

    pub fn dial_names(self) -> &'static [&'static str] {
        match self {
            Self::Neuron => &["clue 1", "clue 2", "clue 3", "start"],
            Self::Layer => &[
                "clue 1 in neuron 1",
                "clue 1 in neuron 2",
                "clue 1 in neuron 3",
                "clue 2 in neuron 1",
                "clue 2 in neuron 2",
                "clue 2 in neuron 3",
                "clue 3 in neuron 1",
                "clue 3 in neuron 2",
                "clue 3 in neuron 3",
                "the start of neuron 1",
                "the start of neuron 2",
                "the start of neuron 3",
            ],
            Self::Step => &["step size"],
            _ => &[],
        }
    }

    pub fn is_start(self, dial: usize) -> bool {
        match self {
            Self::Neuron => dial == NEURON_CLUES,
            Self::Layer => dial >= NEURON_CLUES * LAYER_NEURONS,
            Self::LetterLayer | Self::HiddenLayer | Self::ScoreLayer => {
                dial >= self.dial_count() - self.neurons_side_by_side()
            }
            _ => false,
        }
    }

    pub fn neurons_side_by_side(self) -> usize {
        match self {
            Self::Layer => LAYER_NEURONS,
            Self::LetterLayer | Self::ScoreLayer => SYMBOLS,
            Self::HiddenLayer => HIDDEN_NEURONS,
            _ => 0,
        }
    }

    pub fn has_dial_picture(self) -> bool {
        matches!(
            self,
            Self::LetterLayer | Self::HiddenLayer | Self::ScoreLayer
        )
    }

    pub fn built_from(self) -> &'static [&'static str] {
        match self {
            Self::Error
            | Self::AverageError
            | Self::Nudge
            | Self::AddBackward
            | Self::MultiplyBackward
            | Self::ErrorBackward
            | Self::LetterInput
            | Self::CountTable
            | Self::Surprise
            | Self::EntropyMeter
            | Self::Softmax
            | Self::LetterError
            | Self::LetterErrorBackward => self.input_names(),
            Self::Dot => &["clues", "dials"],
            Self::Neuron => &["clues", "dials", "start"],
            Self::Dial
            | Self::Multiply
            | Self::Add
            | Self::SeveralDials
            | Self::Total
            | Self::Layer
            | Self::Bend
            | Self::Step
            | Self::TotalBackward
            | Self::NeuronBackward
            | Self::SplitBackward
            | Self::Match
            | Self::Bundle
            | Self::Tally
            | Self::Divide
            | Self::Log
            | Self::Exp
            | Self::Subtract
            | Self::LetterLayer
            | Self::ContextInput
            | Self::HiddenLayer
            | Self::ScoreLayer => &[],
        }
    }

    pub fn is_built_by_player(self) -> bool {
        match self {
            Self::Error
            | Self::AverageError
            | Self::SeveralDials
            | Self::Dot
            | Self::Neuron
            | Self::Nudge
            | Self::Step
            | Self::AddBackward
            | Self::MultiplyBackward
            | Self::ErrorBackward
            | Self::NeuronBackward
            | Self::SplitBackward
            | Self::LetterInput
            | Self::CountTable
            | Self::Surprise
            | Self::EntropyMeter
            | Self::Softmax
            | Self::LetterError
            | Self::LetterErrorBackward => true,
            Self::Dial
            | Self::Multiply
            | Self::Add
            | Self::Total
            | Self::Layer
            | Self::Bend
            | Self::TotalBackward
            | Self::Match
            | Self::Bundle
            | Self::Tally
            | Self::Divide
            | Self::Log
            | Self::Exp
            | Self::Subtract
            | Self::LetterLayer
            | Self::ContextInput
            | Self::HiddenLayer
            | Self::ScoreLayer => false,
        }
    }

    pub fn output_shapes(
        self,
        arriving: &[Option<Shape>],
    ) -> Result<Vec<Option<Shape>>, WiringError> {
        for (need, shape) in self.needs().iter().zip(arriving) {
            need.check(Some(self), *shape)?;
        }
        let each_clue = Some(Shape::List(NEURON_CLUES));
        Ok(match self {
            Self::Multiply
            | Self::Add
            | Self::Bend
            | Self::AddBackward
            | Self::MultiplyBackward
            | Self::SplitBackward
            | Self::Subtract => {
                vec![self.shared_shape(arriving)?; self.output_count()]
            }
            Self::Dot => {
                self.shared_shape(arriving)?;
                vec![Some(Shape::Number)]
            }
            Self::Layer => vec![Some(Shape::List(LAYER_NEURONS))],
            Self::TotalBackward => vec![each_clue],
            Self::Bundle => vec![Some(Shape::List(BUNDLE_PLACES))],
            Self::LetterInput
            | Self::Tally
            | Self::CountTable
            | Self::LetterErrorBackward
            | Self::LetterLayer
            | Self::ScoreLayer => vec![Some(Shape::List(SYMBOLS))],
            Self::ContextInput => vec![Some(Shape::List(CONTEXT_CLUES))],
            Self::HiddenLayer => vec![Some(Shape::List(HIDDEN_NEURONS))],
            Self::Divide | Self::Log | Self::Surprise | Self::Exp | Self::Softmax => {
                vec![arriving[0]]
            }
            Self::NeuronBackward => vec![each_clue, Some(Shape::Number)],
            _ => vec![Some(Shape::Number)],
        })
    }

    fn shared_shape(self, arriving: &[Option<Shape>]) -> Result<Option<Shape>, WiringError> {
        let mut known = arriving.iter().copied().flatten();
        let first = known.next();
        match (first, known.find(|shape| Some(*shape) != first)) {
            (Some(first), Some(other)) => Err(WiringError::Unequal {
                part: self,
                shapes: [first, other],
            }),
            _ => Ok(first),
        }
    }

    pub fn outputs(self, inputs: &[Value], dials: &[f64]) -> Vec<Value> {
        let numbers: Vec<f64> = inputs.iter().flat_map(Value::numbers).copied().collect();
        let times = |first: usize, second: usize| {
            inputs[first].place_by_place(&inputs[second], |a, b| a * b)
        };
        let only = Value::Number(match self {
            Self::Multiply => return vec![times(0, 1)],
            Self::Add | Self::SplitBackward => {
                return vec![inputs[0].place_by_place(&inputs[1], |a, b| a + b)];
            }
            Self::Bend => {
                return vec![inputs[0].each_place(|number| number.max(0.0))];
            }
            Self::Layer => {
                let results = neurons_in_layer(dials)
                    .map(|dials| Self::Neuron.outputs(inputs, &dials)[0].numbers()[0]);
                return vec![Value::List(results.collect())];
            }
            Self::AddBackward => return vec![inputs[0].clone(); 2],
            Self::MultiplyBackward => return vec![times(1, 2), times(0, 2)],
            Self::TotalBackward => return vec![Value::List(vec![numbers[0]; NEURON_CLUES])],
            Self::NeuronBackward => {
                let (clues, blame) = numbers.split_at(NEURON_CLUES);
                let for_dials = clues.iter().map(|clue| clue * blame[0]).collect();
                return vec![Value::List(for_dials), Value::Number(blame[0])];
            }
            Self::Bundle => return vec![Value::List(numbers)],
            Self::LetterInput => return vec![Value::List(one_hot(numbers[0]))],
            Self::Tally | Self::CountTable => {
                let counts = symbol_numbered(numbers[0]).map(|symbol| &pair_counts()[symbol]);
                let places = counts.map(|counts| match self {
                    Self::Tally => counts.next,
                    _ => chances_counted_in(counts),
                });
                return vec![Value::List(places.unwrap_or([0.0; SYMBOLS]).to_vec())];
            }
            Self::Divide => {
                let divisor = inputs[1].numbers()[0];
                return vec![inputs[0].each_place(|number| number / divisor)];
            }
            Self::Log => return vec![inputs[0].each_place(log)],
            Self::Surprise => return vec![inputs[0].each_place(surprise)],
            Self::Exp => return vec![inputs[0].each_place(f64::exp)],
            Self::Subtract => return vec![inputs[0].place_by_place(&inputs[1], |a, b| a - b)],
            Self::Softmax => {
                let mut chances = numbers;
                softmax(&mut chances);
                return vec![Value::List(chances)];
            }
            Self::LetterErrorBackward => {
                let (scores, letter) = numbers.split_at(SYMBOLS);
                let mut blame = scores.to_vec();
                softmax(&mut blame);
                for (blame, truth) in blame.iter_mut().zip(one_hot(letter[0])) {
                    *blame -= truth;
                }
                return vec![Value::List(blame)];
            }
            Self::LetterLayer | Self::HiddenLayer | Self::ScoreLayer => {
                let sums = sums_in_layer(&numbers, dials, self.neurons_side_by_side());
                return vec![Value::List(sums)];
            }
            Self::ContextInput => {
                let lists = numbers.iter().flat_map(|letter| one_hot(*letter));
                return vec![Value::List(lists.collect())];
            }
            Self::LetterError => {
                let (chances, letter) = numbers.split_at(SYMBOLS);
                surprise(symbol_numbered(letter[0]).map_or(0.0, |symbol| chances[symbol]))
            }
            Self::EntropyMeter => numbers
                .iter()
                .map(|chance| chance * surprise(*chance))
                .sum(),
            Self::Match => one_if_same(numbers[0], dials[0]),
            Self::Dial => dials[0],
            Self::Error => squared_error(numbers[0], numbers[1]),
            Self::ErrorBackward => 2.0 * (numbers[0] - numbers[1]),
            Self::AverageError => {
                let (examples, _) = numbers.as_chunks::<2>();
                let errors = examples
                    .iter()
                    .map(|[guess, answer]| squared_error(*guess, *answer));
                errors.sum::<f64>() / examples.len() as f64
            }
            Self::SeveralDials => dot(&numbers, dials),
            Self::Total => numbers.iter().sum(),
            Self::Dot => dot(inputs[0].numbers(), inputs[1].numbers()),
            Self::Neuron => {
                let (weights, start) = dials.split_at(NEURON_CLUES);
                dot(&numbers, weights) + start[0]
            }
            Self::Nudge => (numbers[1] - numbers[0]) / NUDGE,
            Self::Step => numbers[0] - dials[0] * numbers[1],
        });
        vec![only]
    }

    pub fn lets_blame_through(self) -> bool {
        matches!(
            self,
            Self::Dial
                | Self::Multiply
                | Self::Add
                | Self::SeveralDials
                | Self::Total
                | Self::Dot
                | Self::Neuron
                | Self::Layer
                | Self::Bend
        )
    }

    pub fn blame(self, inputs: &[Value], dials: &[f64], incoming: &Value) -> Blame {
        let numbers: Vec<f64> = inputs.iter().flat_map(Value::numbers).copied().collect();
        let share = |numbers: &[f64]| -> Vec<f64> {
            let blame = incoming.numbers()[0];
            numbers.iter().map(|number| number * blame).collect()
        };
        let (for_inputs, for_dials) = match self {
            Self::Dial => (Vec::new(), incoming.numbers().to_vec()),
            Self::Add => {
                let backward = Self::AddBackward;
                (backward.outputs(slice::from_ref(incoming), &[]), Vec::new())
            }
            Self::Multiply => {
                let arriving = [inputs, slice::from_ref(incoming)].concat();
                (Self::MultiplyBackward.outputs(&arriving, &[]), Vec::new())
            }
            Self::SeveralDials => {
                let for_clues = share(dials).into_iter().map(Value::Number);
                (for_clues.collect(), share(&numbers))
            }
            Self::Total => {
                let for_each_place = share(&vec![1.0; numbers.len()]);
                (vec![Value::List(for_each_place)], Vec::new())
            }
            Self::Dot => {
                let for_lists = [&inputs[1], &inputs[0]].map(|other| share(other.numbers()));
                (for_lists.map(Value::List).to_vec(), Vec::new())
            }
            Self::Neuron => {
                let (weights, _) = dials.split_at(NEURON_CLUES);
                let arriving = [inputs, slice::from_ref(incoming)].concat();
                let for_dials = Self::NeuronBackward.outputs(&arriving, &[]);
                (
                    vec![Value::List(share(weights))],
                    for_dials.iter().flat_map(Value::numbers).copied().collect(),
                )
            }
            Self::Layer => {
                let through_neurons: Vec<Blame> = neurons_in_layer(dials)
                    .zip(incoming.numbers())
                    .map(|(dials, blame)| {
                        Self::Neuron.blame(inputs, &dials, &Value::Number(*blame))
                    })
                    .collect();
                let for_clues = (0..NEURON_CLUES).map(|clue| {
                    let roads = through_neurons.iter();
                    roads.map(|it| it.for_inputs[0].numbers()[clue]).sum()
                });
                let for_dials = (0..NEURON_DIALS)
                    .flat_map(|dial| through_neurons.iter().map(move |it| it.for_dials[dial]));
                (vec![Value::List(for_clues.collect())], for_dials.collect())
            }
            Self::Bend => {
                let let_through = |number: f64, blame: f64| if number > 0.0 { blame } else { 0.0 };
                (
                    vec![inputs[0].place_by_place(incoming, let_through)],
                    Vec::new(),
                )
            }
            _ => unreachable!("{} lets no blame through", self.title()),
        };
        Blame {
            for_inputs,
            for_dials,
        }
    }
}

fn neurons_in_layer(dials: &[f64]) -> impl Iterator<Item = Vec<f64>> {
    (0..LAYER_NEURONS).map(|neuron| {
        dials
            .iter()
            .skip(neuron)
            .step_by(LAYER_NEURONS)
            .copied()
            .collect()
    })
}

pub fn shades(settings: &[f64]) -> Vec<u8> {
    let lowest = settings.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = settings.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let reach = highest - lowest;
    settings
        .iter()
        .map(|setting| {
            let share = if reach > 0.0 {
                (setting - lowest) / reach
            } else {
                0.5
            };
            (f64::from(DARKEST_SHADE) + share * f64::from(u8::MAX - DARKEST_SHADE)).round() as u8
        })
        .collect()
}

fn sums_in_layer(clues: &[f64], dials: &[f64], neurons: usize) -> Vec<f64> {
    let (weights, starts) = dials.split_at(dials.len() - neurons);
    let mut sums = starts.to_vec();
    for (clue, weights) in clues.iter().zip(weights.chunks_exact(neurons)) {
        for (sum, weight) in sums.iter_mut().zip(weights) {
            *sum += clue * weight;
        }
    }
    sums
}

fn is_same(first: f64, second: f64) -> bool {
    (first - second).abs() < SAME_WITHIN
}

fn one_if_same(first: f64, second: f64) -> f64 {
    if is_same(first, second) { 1.0 } else { 0.0 }
}

fn one_hot(letter: f64) -> Vec<f64> {
    (0..SYMBOLS)
        .map(|symbol| one_if_same(letter, symbol as f64))
        .collect()
}

fn symbol_numbered(number: f64) -> Option<usize> {
    (0..SYMBOLS).find(|symbol| is_same(number, *symbol as f64))
}

fn dot(first: &[f64], second: &[f64]) -> f64 {
    first.iter().zip(second).map(|(a, b)| a * b).sum()
}

fn log(number: f64) -> f64 {
    if number >= 0.0 {
        number.ln().max(LOWEST_LOG)
    } else {
        f64::NAN
    }
}

pub(crate) fn surprise(chance: f64) -> f64 {
    0.0 - log(chance)
}

pub(crate) fn squared_error(guess: f64, answer: f64) -> f64 {
    (guess - answer).powi(2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WiringError {
    Loop,
    NoSuchOutput,
    NoSuchInput,
    Unsuitable {
        taker: Option<PartKind>,
        need: Need,
        shape: Shape,
    },
    Unequal {
        part: PartKind,
        shapes: [Shape; 2],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Anything,
    Number,
    AnyList,
    ListOf(usize),
}

impl Need {
    fn exactly(shape: Shape) -> Self {
        match shape {
            Shape::Number => Self::Number,
            Shape::List(length) => Self::ListOf(length),
        }
    }

    fn check(self, taker: Option<PartKind>, arriving: Option<Shape>) -> Result<(), WiringError> {
        let Some(shape) = arriving else {
            return Ok(());
        };
        let is_met = match self {
            Self::Anything => true,
            Self::Number => shape == Shape::Number,
            Self::AnyList => shape != Shape::Number,
            Self::ListOf(length) => shape == Shape::List(length),
        };
        if is_met {
            return Ok(());
        }
        Err(WiringError::Unsuitable {
            taker,
            need: self,
            shape,
        })
    }
}

impl fmt::Display for Need {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Anything => formatter.write_str("anything"),
            Self::Number => Shape::Number.fmt(formatter),
            Self::AnyList => formatter.write_str("a list"),
            Self::ListOf(length) => Shape::List(*length).fmt(formatter),
        }
    }
}

impl fmt::Display for WiringError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loop => formatter
                .write_str("That would make a loop: the part would be waiting for its own answer."),
            Self::NoSuchOutput => {
                formatter.write_str("There is no output there to take a wire from.")
            }
            Self::NoSuchInput => formatter.write_str("There is no input there to connect to."),
            Self::Unsuitable { taker, need, shape } => {
                let taker = taker.map_or("This output", PartKind::title);
                write!(formatter, "{taker} takes {need}, but it would get {shape}.")
            }
            Self::Unequal {
                part,
                shapes: [first, second],
            } => write!(
                formatter,
                "{} needs {} inputs of the same length, but it would get {first} and {second}.",
                part.title(),
                if part.input_count() == 2 {
                    "two"
                } else {
                    "all"
                }
            ),
        }
    }
}

impl std::error::Error for WiringError {}

#[derive(Clone, Copy)]
enum Node {
    Input(Signal, Shape),
    Output(Signal, Shape),
    Part(PartKind),
}

impl Node {
    fn input_count(self) -> usize {
        match self {
            Self::Input(..) => 0,
            Self::Output(..) => 1,
            Self::Part(kind) => kind.input_count(),
        }
    }

    fn outlet_count(self) -> usize {
        match self {
            Self::Input(..) => 1,
            Self::Output(..) => 0,
            Self::Part(kind) => kind.output_count(),
        }
    }

    fn starts_blame(self) -> bool {
        match self {
            Self::Input(signal, _) | Self::Output(signal, _) => signal == Signal::Blame,
            Self::Part(kind) => kind.sends_blame(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Board {
    nodes: BTreeMap<NodeId, Node>,
    wires: BTreeMap<Socket, Outlet>,
    dial_settings: BTreeMap<NodeId, Vec<f64>>,
    nodes_ever_added: u32,
}

impl Board {
    pub fn add_input(&mut self, signal: Signal, shape: Shape) -> NodeId {
        self.add(Node::Input(signal, shape))
    }

    pub fn add_output(&mut self, signal: Signal, shape: Shape) -> NodeId {
        self.add(Node::Output(signal, shape))
    }

    pub fn add_part(&mut self, kind: PartKind) -> NodeId {
        let part = self.add(Node::Part(kind));
        self.dial_settings
            .insert(part, vec![0.0; kind.dial_count()]);
        part
    }

    pub fn dial_settings(&self, part: NodeId) -> &[f64] {
        self.dial_settings.get(&part).map_or(&[], Vec::as_slice)
    }

    pub fn set_dial(&mut self, part: NodeId, dial: usize, setting: f64) {
        let settings = self.dial_settings.get_mut(&part);
        if let Some(current) = settings.and_then(|settings| settings.get_mut(dial)) {
            *current = setting;
        }
    }

    pub fn set_dials(&mut self, part: NodeId, settings: &[f64]) {
        if let Some(current) = self.dial_settings.get_mut(&part)
            && current.len() == settings.len()
        {
            current.copy_from_slice(settings);
        }
    }

    pub fn turn_dial(&mut self, part: NodeId, dial: usize, towards: f64) {
        let step = (towards * DIAL_STEPS_PER_UNIT).round() / DIAL_STEPS_PER_UNIT;
        self.set_dial(part, dial, step.clamp(-DIAL_LIMIT, DIAL_LIMIT));
    }

    pub fn remove_part(&mut self, part: NodeId) {
        if let Some(Node::Part(_)) = self.nodes.get(&part) {
            self.nodes.remove(&part);
            self.dial_settings.remove(&part);
            self.wires
                .retain(|socket, source| socket.node != part && source.node != part);
        }
    }

    pub fn connect(
        &mut self,
        source: impl Into<Outlet>,
        socket: Socket,
    ) -> Result<(), WiringError> {
        let source = source.into();
        if source.slot >= self.outlet_count(source.node) {
            return Err(WiringError::NoSuchOutput);
        }
        if socket.slot >= self.input_count(socket.node) {
            return Err(WiringError::NoSuchInput);
        }
        if self.upstream(source.node).contains(&socket.node) {
            return Err(WiringError::Loop);
        }
        let replaced = self.wires.insert(socket, source);
        if let Err(conflict) = self.shapes() {
            match replaced {
                Some(previous) => self.wires.insert(socket, previous),
                None => self.wires.remove(&socket),
            };
            return Err(conflict);
        }
        Ok(())
    }

    pub fn disconnect(&mut self, socket: Socket) {
        self.wires.remove(&socket);
    }

    pub fn source(&self, socket: Socket) -> Option<Outlet> {
        self.wires.get(&socket).copied()
    }

    pub fn inputs(&self) -> impl Iterator<Item = NodeId> {
        self.nodes_where(|node| matches!(node, Node::Input(..)))
    }

    pub fn outputs(&self) -> impl Iterator<Item = NodeId> {
        self.nodes_where(|node| matches!(node, Node::Output(..)))
    }

    pub fn parts(&self) -> impl Iterator<Item = (NodeId, PartKind)> {
        self.nodes.iter().filter_map(|(id, node)| match node {
            Node::Part(kind) => Some((*id, *kind)),
            Node::Input(..) | Node::Output(..) => None,
        })
    }

    pub fn kind(&self, part: NodeId) -> Option<PartKind> {
        match self.nodes.get(&part)? {
            Node::Part(kind) => Some(*kind),
            Node::Input(..) | Node::Output(..) => None,
        }
    }

    pub fn wires(&self) -> impl Iterator<Item = (Outlet, Socket)> {
        self.wires.iter().map(|(socket, source)| (*source, *socket))
    }

    pub fn part_count(&self) -> usize {
        self.parts().count()
    }

    pub fn input_count(&self, node: NodeId) -> usize {
        self.nodes.get(&node).map_or(0, |node| node.input_count())
    }

    fn outlet_count(&self, node: NodeId) -> usize {
        self.nodes.get(&node).map_or(0, |node| node.outlet_count())
    }

    pub fn carries_blame(&self, node: NodeId) -> bool {
        self.upstream_until(node, |node| matches!(node, Node::Part(PartKind::Step)))
            .iter()
            .any(|id| self.nodes[id].starts_blame())
    }

    pub fn shapes(&self) -> Result<BTreeMap<Outlet, Shape>, WiringError> {
        let mut found = BTreeMap::new();
        for node in self.nodes.keys() {
            self.find_shapes(*node, &mut found)?;
        }
        let shapes = found.into_iter().flat_map(|(node, shapes)| {
            let outlets = (0..).map(move |slot| Outlet { node, slot });
            outlets
                .zip(shapes)
                .filter_map(|(outlet, shape)| Some((outlet, shape?)))
        });
        Ok(shapes.collect())
    }

    fn find_shapes(
        &self,
        id: NodeId,
        found: &mut BTreeMap<NodeId, Vec<Option<Shape>>>,
    ) -> Result<(), WiringError> {
        if found.contains_key(&id) {
            return Ok(());
        }
        let node = self.nodes[&id];
        let mut arriving = Vec::new();
        for source in self.sources(id, node) {
            arriving.push(match source {
                Some(source) => {
                    self.find_shapes(source.node, found)?;
                    found[&source.node][source.slot]
                }
                None => None,
            });
        }
        let shapes = match node {
            Node::Input(_, shape) => vec![Some(shape)],
            Node::Output(_, shape) => {
                Need::exactly(shape).check(None, arriving[0])?;
                arriving
            }
            Node::Part(kind) => kind.output_shapes(&arriving)?,
        };
        found.insert(id, shapes);
        Ok(())
    }

    pub fn evaluate(&self, inputs: &BTreeMap<NodeId, Value>) -> BTreeMap<Outlet, Value> {
        let mut settled = BTreeMap::new();
        for node in self.nodes.keys() {
            self.settle(*node, inputs, &mut settled);
        }
        let values = settled.into_iter().flat_map(|(node, values)| {
            let outlets = (0..).map(move |slot| Outlet { node, slot });
            outlets.zip(values)
        });
        values.collect()
    }

    fn settle(
        &self,
        id: NodeId,
        inputs: &BTreeMap<NodeId, Value>,
        settled: &mut BTreeMap<NodeId, Vec<Value>>,
    ) {
        if settled.contains_key(&id) {
            return;
        }
        let node = self.nodes[&id];
        let arriving: Option<Vec<Value>> = self
            .sources(id, node)
            .map(|source| {
                let source = source?;
                self.settle(source.node, inputs, settled);
                settled[&source.node].get(source.slot).cloned()
            })
            .collect();
        let values = match node {
            Node::Input(..) => inputs.get(&id).cloned().into_iter().collect(),
            Node::Output(..) => arriving.unwrap_or_default(),
            Node::Part(kind) => arriving.map_or_else(Vec::new, |values| {
                kind.outputs(&values, self.dial_settings(id))
            }),
        };
        settled.insert(id, values);
    }

    pub fn part_without_an_answer(
        &self,
        output: NodeId,
        inputs: &BTreeMap<NodeId, Value>,
    ) -> Option<PartKind> {
        let values = self.evaluate(inputs);
        let gets = |node, slot, is_unanswerable: fn(&f64) -> bool| {
            self.source(Socket { node, slot })
                .and_then(|source| values.get(&source))
                .is_some_and(|value| value.numbers().iter().any(is_unanswerable))
        };
        let mut parts = self.parts_behind(output).into_iter();
        let (_, kind) = parts.find(|(node, kind)| match kind {
            PartKind::Divide => gets(*node, 1, |divisor| *divisor == 0.0),
            PartKind::Log | PartKind::Surprise | PartKind::EntropyMeter | PartKind::LetterError => {
                gets(*node, 0, |number| *number < 0.0)
            }
            _ => false,
        })?;
        Some(kind)
    }

    pub fn parts_behind(&self, output: NodeId) -> Vec<(NodeId, PartKind)> {
        let mut in_order = Vec::new();
        self.add_parts_behind(output, &mut BTreeSet::new(), &mut in_order);
        in_order
    }

    fn add_parts_behind(
        &self,
        id: NodeId,
        seen: &mut BTreeSet<NodeId>,
        in_order: &mut Vec<(NodeId, PartKind)>,
    ) {
        if !seen.insert(id) {
            return;
        }
        let node = self.nodes[&id];
        for source in self.sources(id, node).flatten() {
            self.add_parts_behind(source.node, seen, in_order);
        }
        if let Node::Part(kind) = node {
            in_order.push((id, kind));
        }
    }

    fn upstream(&self, start: NodeId) -> BTreeSet<NodeId> {
        self.upstream_until(start, |_| false)
    }

    fn upstream_until(&self, start: NodeId, is_end: fn(&Node) -> bool) -> BTreeSet<NodeId> {
        let mut found = BTreeSet::new();
        let mut waiting = vec![start];
        while let Some(id) = waiting.pop() {
            if let Some(node) = self.nodes.get(&id)
                && found.insert(id)
                && !is_end(node)
            {
                waiting.extend(self.sources(id, *node).flatten().map(|source| source.node));
            }
        }
        found
    }

    fn sources(&self, id: NodeId, node: Node) -> impl Iterator<Item = Option<Outlet>> {
        (0..node.input_count()).map(move |slot| self.source(Socket { node: id, slot }))
    }

    fn nodes_where(&self, matches: fn(&Node) -> bool) -> impl Iterator<Item = NodeId> {
        self.nodes
            .iter()
            .filter(move |(_, node)| matches(node))
            .map(|(id, _)| *id)
    }

    fn add(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.nodes_ever_added);
        self.nodes_ever_added += 1;
        self.nodes.insert(id, node);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letter_model::count_table;
    use crate::random::Random;

    struct Example {
        board: Board,
        a: NodeId,
        blame: NodeId,
        blame_for_b: NodeId,
        inputs: BTreeMap<NodeId, Value>,
    }

    fn example() -> Example {
        let mut board = Board::default();
        let a = board.add_input(Signal::Forward, Shape::Number);
        let blame = board.add_input(Signal::Blame, Shape::Number);
        let blame_for_b = board.add_output(Signal::Forward, Shape::Number);
        Example {
            board,
            a,
            blame,
            blame_for_b,
            inputs: BTreeMap::from([(a, Value::Number(3.0)), (blame, Value::Number(2.0))]),
        }
    }

    fn socket(node: NodeId, slot: usize) -> Socket {
        Socket { node, slot }
    }

    impl Example {
        fn wire(&mut self, source: impl Into<Outlet>, node: NodeId, slot: usize) {
            self.board.connect(source, socket(node, slot)).unwrap();
        }

        fn value(&self, source: impl Into<Outlet>) -> Option<f64> {
            self.board
                .evaluate(&self.inputs)
                .get(&source.into())?
                .single()
        }
    }

    #[test]
    fn values_pass_through_parts_to_the_outputs() {
        let mut example = example();
        let product = example.board.add_part(PartKind::Multiply);
        let sum = example.board.add_part(PartKind::Add);
        example.wire(example.a, product, 0);
        example.wire(example.blame, product, 1);
        example.wire(product, sum, 0);
        example.wire(example.a, sum, 1);
        example.wire(sum, example.blame_for_b, 0);
        assert_eq!(example.value(product), Some(6.0));
        assert_eq!(example.value(example.blame_for_b), Some(9.0));
    }

    #[test]
    fn a_part_has_no_value_until_every_input_is_wired() {
        let mut example = example();
        let product = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, product, 0);
        example.wire(product, example.blame_for_b, 0);
        assert_eq!(example.value(product), None);
        assert_eq!(example.value(example.blame_for_b), None);
    }

    #[test]
    fn a_letter_layer_adds_the_row_of_each_lit_clue_to_the_starts() {
        const LAST_WEIGHT: usize = SYMBOLS * SYMBOLS - 1;
        let mut dials = vec![0.0; PartKind::LetterLayer.dial_count()];
        assert_eq!(dials.len(), 756);
        dials[2 * SYMBOLS + 5] = 1.5;
        dials[LAST_WEIGHT] = 4.0;
        dials[LAST_WEIGHT + 1 + 5] = 0.25;
        assert!(!PartKind::LetterLayer.is_start(LAST_WEIGHT));
        assert!(PartKind::LetterLayer.is_start(LAST_WEIGHT + 1));
        for (letter, expected) in [(2.0, 1.75), (3.0, 0.25)] {
            let clues = PartKind::LetterInput.outputs(&[Value::Letter(letter)], &[]);
            let scores = PartKind::LetterLayer.outputs(&clues, &dials).remove(0);
            assert_eq!(scores.numbers().len(), SYMBOLS);
            assert_eq!(scores.numbers()[5], expected);
            assert_eq!(scores.numbers().iter().sum::<f64>(), expected);
        }
    }

    #[test]
    fn context_input_is_three_letter_inputs_joined_into_one_list() {
        let letters = Value::Letters(vec![0.0, 17.0, 21.0]);
        let joined = PartKind::ContextInput.outputs(&[letters], &[]).remove(0);
        let apart = [0.0, 17.0, 21.0].map(|letter| {
            let list = PartKind::LetterInput.outputs(&[Value::Letter(letter)], &[]);
            list[0].numbers().to_vec()
        });
        assert_eq!(joined, Value::List(apart.concat()));
    }

    #[test]
    fn every_neuron_in_a_wide_layer_adds_its_own_column_of_dials() {
        for (kind, clues, dials) in [
            (PartKind::HiddenLayer, 81, 10_496),
            (PartKind::ScoreLayer, 128, 3483),
        ] {
            assert_eq!(kind.dial_count(), dials);
            let neurons = kind.neurons_side_by_side();
            let mut random = Random::from_seed(4);
            let settings: Vec<f64> = (0..dials).map(|_| random.between(-1.0, 1.0)).collect();
            let given: Vec<f64> = (0..clues).map(|_| random.between(-1.0, 1.0)).collect();
            let sums = kind
                .outputs(&[Value::List(given.clone())], &settings)
                .remove(0);
            assert_eq!(sums.numbers().len(), neurons);
            for (neuron, sum) in sums.numbers().iter().enumerate() {
                let own: Vec<f64> = settings
                    .iter()
                    .skip(neuron)
                    .step_by(neurons)
                    .copied()
                    .collect();
                assert!((dot(&given, &own) + own[clues] - sum).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn shades_run_from_the_lowest_dial_to_the_highest() {
        assert_eq!(shades(&[-2.0, 0.0, 2.0]), [DARKEST_SHADE, 140, u8::MAX]);
        assert_eq!(shades(&[0.0, 0.0]), [140, 140]);
    }

    #[test]
    fn letter_input_puts_a_1_in_the_place_of_its_symbol_only() {
        for symbol in 0..SYMBOLS {
            let list = PartKind::LetterInput.outputs(&[Value::Letter(symbol as f64)], &[]);
            let mut expected = vec![0.0; SYMBOLS];
            expected[symbol] = 1.0;
            assert_eq!(list, [Value::List(expected)]);
        }
        for stray in [-1.0, 0.5, 27.0, f64::NAN] {
            let list = PartKind::LetterInput.outputs(&[Value::Number(stray)], &[]);
            assert_eq!(list, [Value::List(vec![0.0; SYMBOLS])]);
        }
    }

    #[test]
    fn a_count_table_shares_out_the_tally_of_its_letter() {
        for symbol in 0..SYMBOLS {
            let letter = [Value::Letter(symbol as f64)];
            let counts = PartKind::Tally.outputs(&letter, &[]).remove(0);
            assert_eq!(counts.numbers(), pair_counts()[symbol].next);
            let chances = PartKind::CountTable.outputs(&letter, &[]).remove(0);
            assert_eq!(chances.numbers(), count_table(pair_counts())[symbol]);
            assert!((chances.numbers().iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        for stray in [-1.0, 0.5, 27.0, f64::NAN] {
            for kind in [PartKind::Tally, PartKind::CountTable] {
                let list = kind.outputs(&[Value::Number(stray)], &[]);
                assert_eq!(list, [Value::List(vec![0.0; SYMBOLS])]);
            }
        }
    }

    #[test]
    fn divide_shares_a_number_or_every_place_of_a_list() {
        let list = Value::List(vec![3.0, 0.0, -1.5]);
        for (amount, divisor, result) in [
            (Value::Number(3.0), 2.0, Value::Number(1.5)),
            (Value::Letter(3.0), 2.0, Value::Number(1.5)),
            (list, -0.5, Value::List(vec![-6.0, 0.0, 3.0])),
        ] {
            let sent = PartKind::Divide.outputs(&[amount, Value::Number(divisor)], &[]);
            assert_eq!(sent, [result]);
        }
    }

    #[test]
    fn a_certain_letter_has_no_surprise_and_a_rarer_one_has_more() {
        for (chance, expected) in [(1.0, "0"), (0.5, "0.69"), (0.25, "1.39"), (0.01, "4.61")] {
            let sent = PartKind::Surprise.outputs(&[Value::Number(chance)], &[]);
            assert_eq!(sent[0].text(), expected);
        }
    }

    #[test]
    fn a_chance_of_0_never_leaves_a_number_that_cannot_be_used() {
        let chances = Value::List(vec![0.5, 0.0, 0.5]);
        let sent = |kind: PartKind| kind.outputs(slice::from_ref(&chances), &[]).remove(0);
        assert_eq!(sent(PartKind::Log).text(), "[−0.69, −100, −0.69]");
        assert_eq!(sent(PartKind::Surprise).text(), "[0.69, 100, 0.69]");
        let entropy = sent(PartKind::EntropyMeter).single().unwrap();
        assert!((entropy - 2.0_f64.ln()).abs() < 1e-12, "{entropy}");
        let tiny = PartKind::Log.outputs(&[Value::Number(1e-300)], &[]);
        assert_eq!(tiny, [Value::Number(-100.0)]);
    }

    #[test]
    fn a_number_below_0_has_no_logarithm() {
        let below = [Value::List(vec![0.5, -0.5])];
        assert_eq!(
            PartKind::Log.outputs(&below, &[])[0].text(),
            "[−0.69, no answer]"
        );
        assert_eq!(
            PartKind::EntropyMeter.outputs(&below, &[])[0].text(),
            "no answer"
        );
    }

    #[test]
    fn exp_undoes_log_and_subtract_takes_away_place_by_place() {
        let amounts = Value::List(vec![0.5, 1.0, 20.0]);
        let logs = PartKind::Log.outputs(slice::from_ref(&amounts), &[]);
        let back = PartKind::Exp.outputs(&logs, &[]).remove(0);
        for (amount, back) in amounts.numbers().iter().zip(back.numbers()) {
            assert!((amount - back).abs() < 1e-12);
        }
        let taken = [Value::List(vec![1.0, 2.0]), Value::List(vec![3.0, 0.5])];
        assert_eq!(
            PartKind::Subtract.outputs(&taken, &[]),
            [Value::List(vec![-2.0, 1.5])]
        );
    }

    #[test]
    fn softmax_survives_scores_that_exp_can_not() {
        let huge = [Value::List(vec![1000.0, 999.0, -1000.0])];
        assert_eq!(
            PartKind::Exp.outputs(&huge, &[])[0].numbers()[0],
            f64::INFINITY
        );
        let usual = [Value::List(vec![1.0, 0.0, -1999.0])];
        for scores in [huge, usual] {
            let chances = PartKind::Softmax.outputs(&scores, &[]).remove(0);
            assert_eq!(chances.text(), "[0.73, 0.27, 0]");
        }
        let lowest = [Value::List(vec![-1000.0; 4])];
        let chances = PartKind::Softmax.outputs(&lowest, &[]).remove(0);
        assert_eq!(chances, Value::List(vec![0.25; 4]));
    }

    #[test]
    fn letter_error_backward_matches_nudges_of_every_score() {
        let mut random = Random::from_seed(7);
        for letter in [0, 5, 26] {
            let next = Value::Letter(letter as f64);
            let scores: Vec<f64> = (0..SYMBOLS).map(|_| random.between(-6.0, 6.0)).collect();
            let error_with = |place: usize, nudge: f64| {
                let mut nudged = scores.clone();
                nudged[place] += nudge;
                let mut guess = PartKind::Softmax.outputs(&[Value::List(nudged)], &[]);
                guess.push(next.clone());
                PartKind::LetterError.outputs(&guess, &[])[0].numbers()[0]
            };
            let given = [Value::List(scores.clone()), next.clone()];
            let blame = PartKind::LetterErrorBackward.outputs(&given, &[]).remove(0);
            for (place, blame) in blame.numbers().iter().enumerate() {
                let measured = (error_with(place, 1e-5) - error_with(place, -1e-5)) / 2e-5;
                assert!(
                    (measured - blame).abs() < 1e-8,
                    "{place}: {measured} {blame}"
                );
            }
        }
    }

    #[test]
    fn a_match_forgives_only_rounding() {
        for (number, result) in [(0.3, 1.0), (0.31, 0.0), (-0.3, 0.0)] {
            let sent = PartKind::Match.outputs(&[Value::Number(number)], &[0.1 + 0.2]);
            assert_eq!(sent, [Value::Number(result)]);
        }
    }

    #[test]
    fn a_dial_sends_out_its_setting_and_stays_within_reach() {
        let mut example = example();
        let dial = example.board.add_part(PartKind::Dial);
        example.wire(dial, example.blame_for_b, 0);
        assert_eq!(example.value(example.blame_for_b), Some(0.0));
        for (towards, setting) in [(2.5, 2.5), (-1.2345, -1.23), (0.1 + 0.2, 0.3), (99.0, 10.0)] {
            example.board.turn_dial(dial, 0, towards);
            assert_eq!(example.value(example.blame_for_b), Some(setting));
        }
        example.board.turn_dial(example.a, 0, 4.0);
        assert!(example.board.dial_settings(example.a).is_empty());
        assert_eq!(
            example.board.connect(example.a, socket(dial, 0)),
            Err(WiringError::NoSuchInput)
        );
    }

    #[test]
    fn each_dial_in_a_part_multiplies_its_own_input() {
        let mut example = example();
        let part = example.board.add_part(PartKind::SeveralDials);
        for (slot, source) in [example.a, example.blame, example.a]
            .into_iter()
            .enumerate()
        {
            example.wire(source, part, slot);
        }
        for (dial, setting) in [1.5, -2.0, 0.25].into_iter().enumerate() {
            example.board.turn_dial(part, dial, setting);
        }
        assert_eq!(
            example.value(part),
            Some(3.0 * 1.5 - 2.0 * 2.0 + 3.0 * 0.25)
        );
        example.board.turn_dial(part, 3, 9.0);
        assert_eq!(example.board.dial_settings(part), [1.5, -2.0, 0.25]);
    }

    #[test]
    fn a_second_wire_into_an_input_replaces_the_first() {
        let mut example = example();
        example.wire(example.a, example.blame_for_b, 0);
        example.wire(example.blame, example.blame_for_b, 0);
        assert_eq!(example.value(example.blame_for_b), Some(2.0));
        example.board.disconnect(socket(example.blame_for_b, 0));
        assert_eq!(example.value(example.blame_for_b), None);
    }

    #[test]
    fn one_output_feeds_many_inputs() {
        let mut example = example();
        let square = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, square, 0);
        example.wire(example.a, square, 1);
        example.wire(example.a, example.blame_for_b, 0);
        assert_eq!(example.value(square), Some(9.0));
        assert_eq!(example.value(example.blame_for_b), Some(3.0));
    }

    #[test]
    fn a_loop_is_refused_and_leaves_the_wiring_alone() {
        let mut example = example();
        let first = example.board.add_part(PartKind::Add);
        let second = example.board.add_part(PartKind::Add);
        example.wire(example.a, first, 0);
        example.wire(first, second, 0);
        for source in [first, second] {
            let refusal = example.board.connect(source, socket(first, 0));
            assert_eq!(refusal, Err(WiringError::Loop));
        }
        assert_eq!(
            example.board.source(socket(first, 0)),
            Some(example.a.into())
        );
        assert!(WiringError::Loop.to_string().contains("loop"));
    }

    #[test]
    fn wires_need_a_real_output_and_a_real_input() {
        let mut example = example();
        let part = example.board.add_part(PartKind::Add);
        let attempts = [
            (
                example.blame_for_b,
                socket(part, 0),
                WiringError::NoSuchOutput,
            ),
            (example.a, socket(part, 2), WiringError::NoSuchInput),
            (
                example.a,
                socket(example.blame, 0),
                WiringError::NoSuchInput,
            ),
        ];
        for (source, socket, refusal) in attempts {
            assert_eq!(example.board.connect(source, socket), Err(refusal));
        }
    }

    #[test]
    fn removing_a_part_removes_its_wires_and_never_reuses_its_id() {
        let mut example = example();
        let part = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, part, 0);
        example.wire(part, example.blame_for_b, 0);
        example.board.remove_part(part);
        assert_eq!(example.board.source(socket(part, 0)), None);
        assert_eq!(example.board.source(socket(example.blame_for_b, 0)), None);
        assert_ne!(example.board.add_part(PartKind::Multiply), part);
    }

    #[test]
    fn the_levels_own_inputs_and_outputs_cannot_be_removed() {
        let mut example = example();
        example.wire(example.a, example.blame_for_b, 0);
        example.board.remove_part(example.a);
        example.board.remove_part(example.blame_for_b);
        assert_eq!(example.value(example.blame_for_b), Some(3.0));
    }

    #[test]
    fn anything_fed_by_blame_carries_blame() {
        let mut example = example();
        let product = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, product, 0);
        assert!(!example.board.carries_blame(product));
        example.wire(example.blame, product, 1);
        example.wire(product, example.blame_for_b, 0);
        assert!(example.board.carries_blame(example.blame_for_b));
        assert!(!example.board.carries_blame(example.a));
    }

    #[test]
    fn a_step_moves_against_the_slope_and_sends_out_a_setting() {
        let mut example = example();
        let step = example.board.add_part(PartKind::Step);
        example.wire(example.a, step, 0);
        example.wire(example.blame, step, 1);
        example.board.turn_dial(step, 0, 0.25);
        assert_eq!(example.value(step), Some(2.5));
        assert!(!example.board.carries_blame(step));
        let refusal = example.board.connect(step, socket(step, 0));
        assert_eq!(refusal, Err(WiringError::Loop));
    }

    #[test]
    fn each_output_of_a_part_has_its_own_wires() {
        let mut example = example();
        let b = example.board.add_input(Signal::Forward, Shape::Number);
        example.inputs.insert(b, Value::Number(5.0));
        let back = example.board.add_part(PartKind::MultiplyBackward);
        for (slot, source) in [example.a, b, example.blame].into_iter().enumerate() {
            example.wire(source, back, slot);
        }
        let [for_a, for_b] = [0, 1].map(|slot| Outlet { node: back, slot });
        let sum = example.board.add_part(PartKind::Add);
        example.wire(for_a, sum, 0);
        example.wire(for_b, sum, 1);
        example.wire(for_b, example.blame_for_b, 0);
        assert_eq!(example.value(for_a), Some(10.0));
        assert_eq!(example.value(example.blame_for_b), Some(6.0));
        assert_eq!(example.value(sum), Some(16.0));
        assert_eq!(example.board.source(socket(sum, 1)), Some(for_b));

        for missing in [
            Outlet {
                node: back,
                slot: 2,
            },
            Outlet { node: sum, slot: 1 },
        ] {
            let refusal = example.board.connect(missing, socket(sum, 0));
            assert_eq!(refusal, Err(WiringError::NoSuchOutput));
        }
        let refusal = example.board.connect(for_b, socket(back, 0));
        assert_eq!(refusal, Err(WiringError::Loop));
        example.board.remove_part(back);
        assert_eq!(example.board.wires().count(), 0);
    }

    #[test]
    fn blame_begins_at_error_backward_and_at_an_output_for_blame() {
        let mut example = example();
        let first = example.board.add_part(PartKind::ErrorBackward);
        example.wire(example.a, first, 0);
        example.wire(example.a, first, 1);
        let blame_for_guess = example.board.add_output(Signal::Blame, Shape::Number);
        let plain = example.board.add_part(PartKind::Add);
        example.wire(example.a, plain, 0);
        example.wire(plain, blame_for_guess, 0);
        assert!(example.board.carries_blame(first));
        assert!(!example.board.carries_blame(plain));
        assert!(example.board.carries_blame(blame_for_guess));
    }

    fn error_after(
        kind: PartKind,
        inputs: &[Value],
        blame: Option<&Value>,
        nudged: (usize, usize),
        nudge: f64,
    ) -> f64 {
        let mut inputs = inputs.to_vec();
        match &mut inputs[nudged.0] {
            Value::Number(number) | Value::Letter(number) => *number += nudge,
            Value::List(numbers) | Value::Letters(numbers) => numbers[nudged.1] += nudge,
        }
        let output = kind.outputs(&inputs, &[]).remove(0);
        let blamed = output.numbers().iter().enumerate();
        blamed
            .map(|(place, number)| number * blame.map_or(1.0, |blame| blame.numbers()[place]))
            .sum()
    }

    #[test]
    fn every_backward_part_matches_small_nudges_of_the_inputs() {
        const NUDGE_SIZE: f64 = 1e-4;
        let mut random = Random::from_seed(7);
        let mut value = |shape| {
            let mut number = || random.between(-9.0, 9.0);
            match shape {
                Shape::Number => Value::Number(number()),
                Shape::List(length) => Value::List((0..length).map(|_| number()).collect()),
            }
        };
        for (kind, shapes) in [
            (PartKind::Add, &[Shape::Number, Shape::List(3)][..]),
            (PartKind::Multiply, &[Shape::Number, Shape::List(3)]),
            (PartKind::Error, &[Shape::Number]),
            (PartKind::Total, &[Shape::List(NEURON_CLUES)]),
        ] {
            let backward = kind.backward_side().unwrap();
            let takes = |name| backward.input_names().contains(&name);
            for shape in shapes.iter().copied().cycle().take(100) {
                let inputs: Vec<Value> = (0..kind.input_count()).map(|_| value(shape)).collect();
                let blamed_shape = kind.outputs(&inputs, &[])[0].shape();
                let blame = takes(INCOMING_BLAME).then(|| value(blamed_shape));
                let forward = inputs.iter().filter(|_| backward.input_count() > 1);
                let arriving: Vec<Value> = forward.chain(&blame).cloned().collect();
                for (input, blames) in backward.outputs(&arriving, &[]).iter().enumerate() {
                    assert_eq!(blames.shape(), shape);
                    for (place, blamed) in blames.numbers().iter().enumerate() {
                        let [up, down] = [NUDGE_SIZE, -NUDGE_SIZE].map(|nudge| {
                            error_after(kind, &inputs, blame.as_ref(), (input, place), nudge)
                        });
                        let slope = (up - down) / (2.0 * NUDGE_SIZE);
                        assert!((slope - blamed).abs() < 1e-6, "{kind:?}: {slope}, {blamed}");
                    }
                }
            }
        }
    }

    #[test]
    fn split_backward_matches_small_nudges_of_a_list_that_feeds_two_dots() {
        const NUDGE_SIZE: f64 = 1e-4;
        let list = Shape::List(NEURON_CLUES);
        let mut board = Board::default();
        let shared = board.add_input(Signal::Forward, list);
        let split = board.add_part(PartKind::SplitBackward);
        let sum_of_errors = board.add_part(PartKind::Add);
        let mut inputs = BTreeMap::from([(shared, Value::List(vec![1.5, -2.0, 0.5]))]);
        for (road, (factors, answer)) in [([2.0, 1.0, -3.0], 4.0), ([-1.0, 0.5, 2.5], -2.0)]
            .into_iter()
            .enumerate()
        {
            let other = board.add_input(Signal::Forward, list);
            inputs.insert(other, Value::List(factors.to_vec()));
            let [
                guess,
                wanted,
                error,
                first_blame,
                for_products,
                product_blame,
            ] = [
                PartKind::Dot,
                PartKind::Dial,
                PartKind::Error,
                PartKind::ErrorBackward,
                PartKind::TotalBackward,
                PartKind::MultiplyBackward,
            ]
            .map(|kind| board.add_part(kind));
            board.set_dial(wanted, 0, answer);
            for (source, node, slot) in [
                (shared, guess, 0),
                (other, guess, 1),
                (guess, error, 0),
                (wanted, error, 1),
                (error, sum_of_errors, road),
                (guess, first_blame, 0),
                (wanted, first_blame, 1),
                (first_blame, for_products, 0),
                (shared, product_blame, 0),
                (other, product_blame, 1),
                (for_products, product_blame, 2),
                (product_blame, split, road),
            ] {
                board.connect(source, socket(node, slot)).unwrap();
            }
        }
        let blame = board.evaluate(&inputs)[&split.into()].clone();
        assert_eq!(blame.shape(), list);
        for (place, blamed) in blame.numbers().iter().enumerate() {
            let [up, down] = [NUDGE_SIZE, -NUDGE_SIZE].map(|nudge| {
                let mut nudged = inputs[&shared].numbers().to_vec();
                nudged[place] += nudge;
                let mut inputs = inputs.clone();
                inputs.insert(shared, Value::List(nudged));
                board.evaluate(&inputs)[&sum_of_errors.into()]
                    .single()
                    .unwrap()
            });
            let slope = (up - down) / (2.0 * NUDGE_SIZE);
            assert!((slope - blamed).abs() < 1e-6, "{slope}, {blamed}");
        }
    }

    #[test]
    fn a_long_chain_of_doubled_wires_settles_quickly() {
        let mut example = example();
        let mut last = example.a;
        for _ in 0..200 {
            let double = example.board.add_part(PartKind::Add);
            example.wire(last, double, 0);
            example.wire(last, double, 1);
            last = double;
        }
        assert_eq!(example.value(last), Some(3.0 * 2f64.powi(200)));
        assert!(!example.board.carries_blame(last));
    }
    #[test]
    fn multiply_and_add_work_place_by_place_on_lists() {
        let mut board = Board::default();
        let lists = [vec![4.0, 10.0, 5.0], vec![1.5, 0.5, -2.0]];
        let [first, second] = [(); 2].map(|()| board.add_input(Signal::Forward, Shape::List(3)));
        let inputs = [first, second]
            .into_iter()
            .zip(lists.map(Value::List))
            .collect();
        for (kind, expected) in [
            (PartKind::Multiply, vec![6.0, 5.0, -10.0]),
            (PartKind::Add, vec![5.5, 10.5, 3.0]),
        ] {
            let part = board.add_part(kind);
            board.connect(first, socket(part, 0)).unwrap();
            board.connect(second, socket(part, 1)).unwrap();
            let total = board.add_part(PartKind::Total);
            board.connect(part, socket(total, 0)).unwrap();
            let values = board.evaluate(&inputs);
            assert_eq!(values[&total.into()], Value::Number(expected.iter().sum()));
            assert_eq!(values[&part.into()], Value::List(expected));
            assert_eq!(board.shapes().unwrap()[&part.into()], Shape::List(3));
        }
    }

    struct Lengths {
        board: Board,
        number: NodeId,
        three: NodeId,
        two: NodeId,
        output: NodeId,
    }

    impl Lengths {
        fn new() -> Self {
            let mut board = Board::default();
            let [number, three, two] = [Shape::Number, Shape::List(3), Shape::List(2)]
                .map(|shape| board.add_input(Signal::Forward, shape));
            let output = board.add_output(Signal::Forward, Shape::Number);
            Self {
                board,
                number,
                three,
                two,
                output,
            }
        }

        fn refusal(&mut self, source: NodeId, node: NodeId, slot: usize) -> String {
            let before: Vec<_> = self.board.wires().collect();
            let refusal = self.board.connect(source, socket(node, slot)).unwrap_err();
            assert_eq!(self.board.wires().collect::<Vec<_>>(), before);
            refusal.to_string()
        }
    }

    #[test]
    fn lists_of_different_lengths_are_refused_with_both_lengths() {
        let mut lengths = Lengths::new();
        for kind in [PartKind::Multiply, PartKind::Add, PartKind::Dot] {
            let part = lengths.board.add_part(kind);
            lengths
                .board
                .connect(lengths.three, socket(part, 0))
                .unwrap();
            assert_eq!(
                lengths.refusal(lengths.two, part, 1),
                format!(
                    "{} needs two inputs of the same length, but it would get a list of 3 and a list of 2.",
                    kind.title()
                )
            );
            lengths
                .board
                .connect(lengths.three, socket(part, 1))
                .unwrap();
            assert!(
                lengths
                    .refusal(lengths.two, part, 1)
                    .contains("a list of 2")
            );
        }
        let back = lengths.board.add_part(PartKind::MultiplyBackward);
        for slot in [0, 1] {
            lengths
                .board
                .connect(lengths.three, socket(back, slot))
                .unwrap();
        }
        assert_eq!(
            lengths.refusal(lengths.number, back, 2),
            "Multiply, backward needs all inputs of the same length, but it would get a list of 3 and a single number."
        );
        let neuron = lengths.board.add_part(PartKind::Neuron);
        assert_eq!(
            lengths.refusal(lengths.two, neuron, 0),
            "Neuron takes a list of 3, but it would get a list of 2."
        );
    }

    #[test]
    fn a_list_and_a_single_number_are_never_mixed_up() {
        let mut lengths = Lengths::new();
        let sum = lengths.board.add_part(PartKind::Add);
        lengths
            .board
            .connect(lengths.number, socket(sum, 0))
            .unwrap();
        assert!(
            lengths
                .refusal(lengths.three, sum, 1)
                .ends_with("it would get a single number and a list of 3.")
        );
        let total = lengths.board.add_part(PartKind::Total);
        assert_eq!(
            lengths.refusal(lengths.number, total, 0),
            "Total takes a list, but it would get a single number."
        );
        let divide = lengths.board.add_part(PartKind::Divide);
        assert_eq!(
            lengths.refusal(lengths.three, divide, 1),
            "Divide ÷ takes a single number, but it would get a list of 3."
        );
        for (amount, shape) in [
            (lengths.number, Shape::Number),
            (lengths.three, Shape::List(3)),
        ] {
            lengths.board.connect(amount, socket(divide, 0)).unwrap();
            assert_eq!(lengths.board.shapes().unwrap()[&divide.into()], shape);
        }
        assert_eq!(
            lengths.refusal(lengths.three, lengths.output, 0),
            "This output takes a single number, but it would get a list of 3."
        );
    }

    #[test]
    fn an_output_for_a_list_takes_only_a_list_of_its_length() {
        let mut lengths = Lengths::new();
        let output = lengths.board.add_output(Signal::Blame, Shape::List(3));
        for (source, given) in [
            (lengths.number, "a single number"),
            (lengths.two, "a list of 2"),
        ] {
            assert_eq!(
                lengths.refusal(source, output, 0),
                format!("This output takes a list of 3, but it would get {given}.")
            );
        }
        lengths
            .board
            .connect(lengths.three, socket(output, 0))
            .unwrap();
        assert_eq!(
            lengths.board.shapes().unwrap()[&output.into()],
            Shape::List(3)
        );
    }

    #[test]
    fn each_output_of_a_part_has_its_own_shape() {
        let mut lengths = Lengths::new();
        let node = lengths.board.add_part(PartKind::NeuronBackward);
        let [for_dials, for_start] = [0, 1].map(|slot| Outlet { node, slot });
        let shapes = lengths.board.shapes().unwrap();
        assert_eq!(shapes[&for_dials], Shape::List(3));
        assert_eq!(shapes[&for_start], Shape::Number);

        let output = socket(lengths.output, 0);
        lengths.board.connect(for_start, output).unwrap();
        let refusal = lengths.board.connect(for_dials, output).unwrap_err();
        assert!(refusal.to_string().ends_with("it would get a list of 3."));
        assert_eq!(lengths.board.source(output), Some(for_start));
    }

    #[test]
    fn a_wire_that_breaks_a_part_further_along_is_refused() {
        let mut lengths = Lengths::new();
        let sum = lengths.board.add_part(PartKind::Add);
        lengths
            .board
            .connect(sum, socket(lengths.output, 0))
            .unwrap();
        assert_eq!(lengths.board.shapes().unwrap().get(&sum.into()), None);
        assert!(
            lengths
                .refusal(lengths.three, sum, 0)
                .starts_with("This output takes a single number")
        );
        lengths.board.disconnect(socket(lengths.output, 0));
        lengths
            .board
            .connect(lengths.three, socket(sum, 0))
            .unwrap();
        assert!(
            lengths
                .refusal(sum, lengths.output, 0)
                .contains("a list of 3")
        );
    }

    fn nudged(values: &[Value], position: usize, nudge: f64) -> Vec<Value> {
        let mut remaining = position;
        let nudged = values.iter().map(|value| {
            let mut numbers = value.numbers().to_vec();
            match numbers.get_mut(remaining) {
                Some(number) => {
                    *number += nudge;
                    remaining = usize::MAX;
                }
                None => remaining -= numbers.len(),
            }
            match value {
                Value::Number(_) | Value::Letter(_) => Value::Number(numbers[0]),
                Value::List(_) | Value::Letters(_) => Value::List(numbers),
            }
        });
        nudged.collect()
    }

    fn some_value(shape: Shape, random: &mut Random) -> Value {
        let mut number = || random.between(-5.0, 5.0);
        match shape {
            Shape::Number => Value::Number(number()),
            Shape::List(length) => Value::List((0..length).map(|_| number()).collect()),
        }
    }

    fn shapes_to_try(kind: PartKind) -> Vec<Vec<Shape>> {
        let shape_for = |need: &Need, any: Shape| match need {
            Need::Number => Shape::Number,
            Need::ListOf(length) => Shape::List(*length),
            Need::AnyList => Shape::List(4),
            Need::Anything => any,
        };
        [Shape::Number, Shape::List(4)]
            .map(|any| {
                let needs = kind.needs().iter();
                needs.map(|need| shape_for(need, any)).collect()
            })
            .to_vec()
    }

    #[test]
    fn blame_through_every_part_matches_nudges_of_its_inputs_and_dials() {
        const TINY: f64 = 1e-5;
        let mut random = Random::from_seed(5);
        let trainable = PartKind::ALL
            .into_iter()
            .filter(|kind| kind.lets_blame_through());
        let mut tried = 0;
        for kind in trainable {
            for shapes in shapes_to_try(kind) {
                let inputs: Vec<Value> = shapes
                    .iter()
                    .map(|shape| some_value(*shape, &mut random))
                    .collect();
                let dials = some_value(Shape::List(kind.dial_count()), &mut random);
                let output = kind.outputs(&inputs, dials.numbers()).remove(0);
                let incoming = some_value(output.shape(), &mut random);
                let error = |inputs: &[Value], dials: &[f64]| {
                    let output = kind.outputs(inputs, dials).remove(0);
                    dot(output.numbers(), incoming.numbers())
                };
                let slope = |error_at: &dyn Fn(f64) -> f64| {
                    (error_at(TINY) - error_at(-TINY)) / (2.0 * TINY)
                };

                let blame = kind.blame(&inputs, dials.numbers(), &incoming);
                let shapes_of =
                    |values: &[Value]| -> Vec<Shape> { values.iter().map(Value::shape).collect() };
                assert_eq!(shapes_of(&blame.for_inputs), shapes, "{kind:?}");
                assert_eq!(blame.for_dials.len(), kind.dial_count(), "{kind:?}");
                let for_inputs = blame.for_inputs.iter().flat_map(Value::numbers);
                for (position, blame) in for_inputs.enumerate() {
                    let expected =
                        slope(&|nudge| error(&nudged(&inputs, position, nudge), dials.numbers()));
                    assert!((blame - expected).abs() < 1e-6, "{kind:?} input {position}");
                }
                for (position, blame) in blame.for_dials.iter().enumerate() {
                    let expected = slope(&|nudge| {
                        let dials = nudged(slice::from_ref(&dials), position, nudge);
                        error(&inputs, dials[0].numbers())
                    });
                    assert!((blame - expected).abs() < 1e-6, "{kind:?} dial {position}");
                }
                tried += 1;
            }
        }
        assert_eq!(tried, 18);
    }

    #[test]
    fn a_bend_lets_through_only_what_is_above_0_and_its_blame() {
        let numbers = [Value::List(vec![1.5, 0.0, -2.0])];
        let bent = PartKind::Bend.outputs(&numbers, &[]);
        assert_eq!(bent, [Value::List(vec![1.5, 0.0, 0.0])]);
        let incoming = Value::List(vec![4.0, 5.0, 6.0]);
        let blame = PartKind::Bend.blame(&numbers, &[], &incoming);
        assert_eq!(blame.for_inputs, [Value::List(vec![4.0, 0.0, 0.0])]);
        assert_eq!(
            PartKind::Bend.outputs(&[Value::Number(-3.0)], &[]),
            [Value::Number(0.0)]
        );
    }

    #[test]
    fn a_layer_is_three_neurons_that_share_their_clues() {
        let clues = [Value::List(vec![2.0, -1.0, 3.0])];
        let neurons = [
            [1.0, 0.5, 0.0, 4.0],
            [0.0, 1.0, 2.0, -1.0],
            [-1.0, 0.0, 0.5, 0.0],
        ];
        let by_name: Vec<f64> = PartKind::Layer
            .dial_names()
            .iter()
            .enumerate()
            .map(|(dial, name)| {
                let neuron: usize = name[name.len() - 1..].parse().unwrap();
                let row = match name.strip_prefix("clue ") {
                    Some(clue) => clue[..1].parse::<usize>().unwrap() - 1,
                    None => NEURON_CLUES,
                };
                assert_eq!(PartKind::Layer.is_start(dial), row == NEURON_CLUES);
                neurons[neuron - 1][row]
            })
            .collect();
        let alone = neurons.map(|dials| PartKind::Neuron.outputs(&clues, &dials)[0].numbers()[0]);
        assert_eq!(
            PartKind::Layer.outputs(&clues, &by_name),
            [Value::List(alone.to_vec())]
        );
    }

    #[test]
    fn parts_behind_an_output_come_after_everything_that_feeds_them() {
        let mut example = example();
        let last = example.board.add_part(PartKind::Add);
        let first = example.board.add_part(PartKind::Multiply);
        let unused = example.board.add_part(PartKind::Dial);
        let dial = example.board.add_part(PartKind::Dial);
        for (source, node, slot) in [
            (first, last, 0),
            (first, last, 1),
            (example.a, first, 0),
            (dial, first, 1),
            (last, example.blame_for_b, 0),
            (unused, example.blame_for_b, 0),
            (last, example.blame_for_b, 0),
        ] {
            example.wire(source, node, slot);
        }
        assert_eq!(
            example.board.parts_behind(example.blame_for_b),
            [
                (dial, PartKind::Dial),
                (first, PartKind::Multiply),
                (last, PartKind::Add)
            ]
        );
    }
}
