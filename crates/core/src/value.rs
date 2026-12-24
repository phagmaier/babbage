use std::fmt;

use serde::de::Error;
use serde::{Deserialize, Deserializer};

use crate::names::{SYMBOLS, symbol_label, symbol_spelled};
use crate::number_text::number_text;

const NO_ANSWER: &str = "no answer";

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
#[serde(
    untagged,
    expecting = "expected a number, a list of numbers, or letters from a to z, with “.” for the end mark"
)]
pub enum Value {
    Number(f64),
    List(Vec<f64>),
    #[serde(deserialize_with = "read_letter")]
    Letter(f64),
    #[serde(deserialize_with = "read_letters")]
    Letters(Vec<f64>),
}

fn read_letter<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    let text = String::deserialize(deserializer)?;
    let symbol = symbol_spelled(&text).ok_or_else(|| D::Error::custom("not a letter"))?;
    Ok(symbol as f64)
}

fn read_letters<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<f64>, D::Error> {
    let text = String::deserialize(deserializer)?;
    let symbols = text
        .chars()
        .map(|letter| Some(symbol_spelled(&letter.to_string())? as f64))
        .collect::<Option<Vec<f64>>>();
    symbols
        .filter(|symbols| symbols.len() > 1)
        .ok_or_else(|| D::Error::custom("not letters"))
}

impl Value {
    pub fn shape(&self) -> Shape {
        match self {
            Self::Number(_) | Self::Letter(_) => Shape::Number,
            Self::List(numbers) | Self::Letters(numbers) => Shape::List(numbers.len()),
        }
    }

    pub fn list_length(&self) -> Option<usize> {
        match self.shape() {
            Shape::Number => None,
            Shape::List(length) => Some(length),
        }
    }

    pub fn numbers(&self) -> &[f64] {
        match self {
            Self::Number(number) | Self::Letter(number) => std::slice::from_ref(number),
            Self::List(numbers) | Self::Letters(numbers) => numbers,
        }
    }

    pub fn single(&self) -> Option<f64> {
        match self {
            Self::Number(number) | Self::Letter(number) => Some(*number),
            Self::List(_) | Self::Letters(_) => None,
        }
    }

    pub fn first_place(&self) -> Self {
        match self {
            Self::List(numbers) | Self::Letters(numbers) => Self::Number(numbers[0]),
            Self::Number(_) | Self::Letter(_) => self.clone(),
        }
    }

    pub fn largest_place(&self) -> Self {
        match self {
            Self::List(numbers) | Self::Letters(numbers) => {
                Self::Number(numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max))
            }
            Self::Number(_) | Self::Letter(_) => self.clone(),
        }
    }

    pub fn each_place(&self, change: impl Fn(f64) -> f64) -> Self {
        match self {
            Self::List(numbers) | Self::Letters(numbers) => {
                Self::List(numbers.iter().copied().map(change).collect())
            }
            Self::Number(number) | Self::Letter(number) => Self::Number(change(*number)),
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Number(number) => place_text(*number),
            Self::Letter(number) => {
                format!("{} ({number})", symbol_label(*number as usize))
            }
            Self::Letters(letters) => {
                let labels: Vec<String> = letters
                    .iter()
                    .map(|letter| symbol_label(*letter as usize))
                    .collect();
                labels.join(", ")
            }
            Self::List(numbers) if numbers.len() >= SYMBOLS => summary(numbers),
            Self::List(numbers) => {
                let texts: Vec<String> = numbers.iter().copied().map(place_text).collect();
                format!("[{}]", texts.join(", "))
            }
        }
    }

    pub fn by_symbol(&self) -> Vec<String> {
        let numbered = self.numbers().iter().enumerate();
        numbered
            .map(|(symbol, number)| symbol_and_number(symbol, *number))
            .collect()
    }

    pub fn shares_of_largest(&self) -> Vec<f64> {
        let sizes = self.numbers().iter().map(|number| number.abs());
        let largest = sizes.clone().fold(0.0, f64::max);
        sizes
            .map(|size| {
                if size > 0.0 && largest.is_finite() {
                    size / largest
                } else {
                    0.0
                }
            })
            .collect()
    }

    pub fn place_by_place(&self, other: &Self, combine: fn(f64, f64) -> f64) -> Self {
        match (self.single(), other.single()) {
            (Some(first), Some(second)) => Self::Number(combine(first, second)),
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

fn place_text(number: f64) -> String {
    if number.is_nan() {
        NO_ANSWER.to_owned()
    } else {
        number_text(number)
    }
}

fn symbol_and_number(symbol: usize, number: f64) -> String {
    format!("{} {}", symbol_label(symbol), place_text(number))
}

fn summary(numbers: &[f64]) -> String {
    if let Some(unusable) = numbers.iter().find(|number| !number.is_finite()) {
        return place_text(*unusable);
    }
    let first = numbers[0];
    if numbers.iter().all(|number| *number == first) {
        return format!("all {}", place_text(first));
    }
    if numbers.len() != SYMBOLS {
        return summary_without_symbols(numbers);
    }
    let largest_first = |a: &(usize, &f64), b: &(usize, &f64)| b.1.total_cmp(a.1);
    let mut filled = numbers.iter().enumerate().filter(|(_, it)| **it != 0.0);
    if let (Some((symbol, number)), None) = (filled.next(), filled.next()) {
        return format!("{}, rest 0", symbol_and_number(symbol, *number));
    }
    let numbered = || numbers.iter().enumerate();
    let text_of = |place: Option<(usize, &f64)>| {
        place.map_or_else(String::new, |(symbol, number)| {
            symbol_and_number(symbol, *number)
        })
    };
    let largest = text_of(numbered().min_by(largest_first));
    if numbers.iter().all(|number| *number >= 0.0) {
        return format!("most {largest}");
    }
    let smallest = text_of(numbered().min_by(|a, b| a.1.total_cmp(b.1)));
    let [smallest, largest] = [smallest, largest].map(|text| text.replace(' ', "\u{a0}"));
    format!("{smallest} to {largest}")
}

fn summary_without_symbols(numbers: &[f64]) -> String {
    let filled: Vec<f64> = numbers.iter().copied().filter(|it| *it != 0.0).collect();
    if filled.len() < numbers.len() && filled.iter().all(|number| *number == filled[0]) {
        return format!("{} × {}, rest 0", filled.len(), place_text(filled[0]));
    }
    let lowest = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    format!("{} to {}", place_text(lowest), place_text(highest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list_with(places: &[(usize, f64)]) -> Value {
        let mut numbers = vec![0.0; SYMBOLS];
        for (symbol, number) in places {
            numbers[*symbol] = *number;
        }
        Value::List(numbers)
    }

    #[test]
    fn a_letter_shows_its_number_and_counts_as_one() {
        assert_eq!(Value::Letter(2.0).text(), "b (2)");
        assert_eq!(Value::Letter(0.0).text(), "end (0)");
        assert_eq!(Value::Letter(2.0).shape(), Shape::Number);
        let sum = Value::Letter(2.0).place_by_place(&Value::Number(1.0), |a, b| a + b);
        assert_eq!(sum, Value::Number(3.0));
    }

    #[test]
    fn a_list_with_a_place_for_every_symbol_is_summed_up() {
        for (list, text) in [
            (list_with(&[]), "all 0"),
            (list_with(&[(17, 1.0)]), "q 1, rest 0"),
            (list_with(&[(0, 0.25), (5, 0.5), (9, 0.25)]), "most e 0.5"),
            (
                list_with(&[(3, -4.0), (4, 2.0), (5, 2.0)]),
                "c\u{a0}−4 to d\u{a0}2",
            ),
            (
                list_with(&[(0, -0.5), (3, -0.5)]),
                "end\u{a0}−0.5 to a\u{a0}0",
            ),
            (list_with(&[(3, -4.0)]), "c −4, rest 0"),
            (Value::List(vec![0.5; SYMBOLS]), "all 0.5"),
            (list_with(&[(3, f64::INFINITY), (4, f64::NAN)]), "too big"),
            (list_with(&[(3, f64::NAN), (4, 1.0)]), "no answer"),
        ] {
            assert_eq!(list.text(), text);
        }
    }

    #[test]
    fn a_list_longer_than_the_alphabet_is_summed_up_without_letters() {
        let mut lit = vec![0.0; 81];
        for place in [1, 30, 71] {
            lit[place] = 1.0;
        }
        let mut hidden = vec![0.25; 128];
        hidden[3] = -1.5;
        let bent = hidden.iter().map(|number| f64::max(*number, 0.0)).collect();
        for (numbers, text) in [
            (lit, "3 × 1, rest 0"),
            (hidden, "−1.5 to 0.25"),
            (bent, "127 × 0.25, rest 0"),
            (vec![0.0; 128], "all 0"),
            (vec![f64::INFINITY; 128], "too big"),
        ] {
            assert_eq!(Value::List(numbers).text(), text);
        }
    }

    #[test]
    fn several_letters_are_a_list_that_reads_as_letters() {
        #[derive(Deserialize)]
        struct Given {
            letters: Value,
        }
        let read = |text: &str| toml::from_str::<Given>(&format!("letters = \"{text}\""));
        let letters = read("..q").unwrap().letters;
        assert_eq!(letters, Value::Letters(vec![0.0, 0.0, 17.0]));
        assert_eq!(letters.text(), "end, end, q");
        assert_eq!((letters.shape(), letters.single()), (Shape::List(3), None));
        assert_eq!(read("q").unwrap().letters, Value::Letter(17.0));
        assert!(read("aQ").is_err() && read("").is_err());
    }

    #[test]
    fn every_place_can_be_read_with_its_symbol() {
        let list = list_with(&[(0, 0.5), (26, -2.0)]);
        let lines = list.by_symbol();
        assert_eq!(lines.len(), SYMBOLS);
        assert_eq!(
            [&lines[0], &lines[1], &lines[26]],
            ["end 0.5", "a 0", "z −2"]
        );
        let shares = list.shares_of_largest();
        assert_eq!([shares[0], shares[1], shares[26]], [0.25, 0.0, 1.0]);
        assert_eq!(list_with(&[]).shares_of_largest(), vec![0.0; SYMBOLS]);
    }

    #[test]
    fn lists_are_written_in_brackets_with_short_numbers() {
        let list = Value::List(vec![4.0, -0.5, 2.0 / 3.0]);
        assert_eq!(list.text(), "[4, −0.5, 0.67]");
        assert_eq!(Value::Number(-1.5).text(), "−1.5");
    }
}
