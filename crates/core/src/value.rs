use std::fmt;

use serde::Deserialize;

use crate::number_text::number_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Number,
    List(usize),
}

impl fmt::Display for Shape {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number => formatter.write_str("a single number"),
            Self::List(length) => write!(formatter, "a list of {length}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged, expecting = "expected a number or a list of numbers")]
pub enum Value {
    Number(f64),
    List(Vec<f64>),
}

impl Value {
    pub fn shape(&self) -> Shape {
        match self {
            Self::Number(_) => Shape::Number,
            Self::List(numbers) => Shape::List(numbers.len()),
        }
    }

    pub fn numbers(&self) -> &[f64] {
        match self {
            Self::Number(number) => std::slice::from_ref(number),
            Self::List(numbers) => numbers,
        }
    }

    pub fn single(&self) -> Option<f64> {
        match self {
            Self::Number(number) => Some(*number),
            Self::List(_) => None,
        }
    }

    pub fn first_place(&self) -> Self {
        Self::Number(self.numbers()[0])
    }

    pub fn text(&self) -> String {
        match self {
            Self::Number(number) => number_text(*number),
            Self::List(numbers) => {
                let texts: Vec<String> = numbers.iter().copied().map(number_text).collect();
                format!("[{}]", texts.join(", "))
            }
        }
    }

    pub fn place_by_place(&self, other: &Self, combine: fn(f64, f64) -> f64) -> Self {
        match (self, other) {
            (Self::Number(first), Self::Number(second)) => Self::Number(combine(*first, *second)),
            _ => Self::List(
                self.numbers()
                    .iter()
                    .zip(other.numbers())
                    .map(|(first, second)| combine(*first, *second))
                    .collect(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_written_in_brackets_with_short_numbers() {
        let list = Value::List(vec![4.0, -0.5, 2.0 / 3.0]);
        assert_eq!(list.text(), "[4, −0.5, 0.67]");
        assert_eq!(Value::Number(-1.5).text(), "−1.5");
    }
}
