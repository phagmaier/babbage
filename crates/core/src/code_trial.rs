use crate::picking::Trial;
use crate::speaking::Rehearsal;
use crate::value::Value;

pub enum CodeTrial {
    Picking(Trial),
    Speaking(Rehearsal),
}

#[derive(Debug, Default, PartialEq)]
pub struct CodeReport {
    pub is_solved: bool,
    pub message: String,
    pub line: Option<usize>,
    pub case_to_show: Option<usize>,
    pub missed: Vec<usize>,
    pub results: Vec<String>,
    pub tallies: Vec<Value>,
}

impl CodeTrial {
    pub fn code(&self) -> &str {
        match self {
            Self::Picking(trial) => trial.code(),
            Self::Speaking(rehearsal) => rehearsal.code(),
        }
    }

    pub fn advance(&mut self) {
        match self {
            Self::Picking(trial) => trial.advance(),
            Self::Speaking(rehearsal) => rehearsal.advance(),
        }
    }

    pub fn is_over(&self) -> bool {
        match self {
            Self::Picking(trial) => trial.is_over(),
            Self::Speaking(rehearsal) => rehearsal.is_over(),
        }
    }

    pub fn report(&self) -> CodeReport {
        match self {
            Self::Picking(trial) => trial.report(),
            Self::Speaking(rehearsal) => rehearsal.report(),
        }
    }
}
