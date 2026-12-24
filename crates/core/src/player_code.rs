mod parser;
mod runner;
#[cfg(test)]
mod tests;
mod tokens;

use std::collections::BTreeMap;
use std::fmt;

use parser::Function;

use crate::number_text::whole_number_text;

const LONGEST_CODE: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub line: Option<usize>,
    pub message: String,
}

impl Mistake {
    fn at(line: usize, message: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            message: message.into(),
        }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(formatter, "Line {line}: {}", self.message),
            None => formatter.write_str(&self.message),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CodeValue {
    Nothing,
    Truth(bool),
    Number(f64),
    Text(String),
    List(Vec<CodeValue>),
}

#[derive(Debug)]
pub struct Answer {
    pub value: CodeValue,
    pub steps: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Supplied {
    pub name: &'static str,
    pub inputs: usize,
}

pub trait Supplier {
    fn functions(&self) -> &'static [Supplied];
    fn call(&mut self, name: &str, inputs: &[CodeValue]) -> Result<Answer, String>;
}

struct NothingSupplied;

impl Supplier for NothingSupplied {
    fn functions(&self) -> &'static [Supplied] {
        &[]
    }

    fn call(&mut self, name: &str, _inputs: &[CodeValue]) -> Result<Answer, String> {
        Err(format!("There is no function called “{name}”."))
    }
}

#[derive(Debug)]
pub struct Program {
    functions: BTreeMap<String, Function>,
}

pub fn check_length(code: &str) -> Result<(), Mistake> {
    let length = code.chars().count();
    if length <= LONGEST_CODE {
        return Ok(());
    }
    let [length, most] = [length, LONGEST_CODE].map(|count| whole_number_text(count as f64));
    Err(Mistake {
        line: None,
        message: format!("The code has {length} characters, and the most is {most}."),
    })
}

impl Program {
    pub fn parse(code: &str) -> Result<Self, Mistake> {
        let functions = parser::parse(tokens::read(code)?)?;
        Ok(Self { functions })
    }

    pub fn call(&self, name: &str, inputs: &[CodeValue]) -> Result<CodeValue, Mistake> {
        Ok(self.call_and_count(name, inputs)?.value)
    }

    pub fn call_and_count(&self, name: &str, inputs: &[CodeValue]) -> Result<Answer, Mistake> {
        self.call_with(name, inputs, &mut NothingSupplied)
    }

    pub fn call_with(
        &self,
        name: &str,
        inputs: &[CodeValue],
        supplier: &mut dyn Supplier,
    ) -> Result<Answer, Mistake> {
        runner::call(&self.functions, name, inputs, supplier)
    }
}
