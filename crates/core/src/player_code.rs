mod parser;
mod runner;
#[cfg(test)]
mod tests;
mod tokens;

use std::collections::BTreeMap;
use std::fmt;

use parser::Function;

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
pub struct Program {
    functions: BTreeMap<String, Function>,
}

impl Program {
    pub fn parse(code: &str) -> Result<Self, Mistake> {
        let functions = parser::parse(tokens::read(code)?)?;
        Ok(Self { functions })
    }

    pub fn call(&self, name: &str, inputs: &[CodeValue]) -> Result<CodeValue, Mistake> {
        runner::call(&self.functions, name, inputs)
    }
}
