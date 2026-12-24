use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::layout::Layout;
use crate::training_loop::StepOrder;

const VERSION: u32 = 1;
const END_MARK: &str = "# end of save";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    version: u32,
    #[serde(default)]
    pub levels: BTreeMap<String, LevelProgress>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelProgress {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_error: Option<f64>,
    pub board: Work,
    pub solution: Option<Work>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Work {
    Wiring(Layout),
    Loop(StepOrder),
    Code(WrittenCode),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrittenCode {
    code: String,
}

impl Default for Work {
    fn default() -> Self {
        Self::Wiring(Layout::default())
    }
}

impl Work {
    pub fn wiring(&self) -> Option<&Layout> {
        match self {
            Self::Wiring(layout) => Some(layout),
            Self::Loop(_) | Self::Code(_) => None,
        }
    }

    pub fn step_order(&self) -> Option<&StepOrder> {
        match self {
            Self::Loop(order) => Some(order),
            Self::Wiring(_) | Self::Code(_) => None,
        }
    }

    pub fn of_code(code: &str) -> Self {
        Self::Code(WrittenCode {
            code: code.to_owned(),
        })
    }

    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Code(written) => Some(&written.code),
            Self::Wiring(_) | Self::Loop(_) => None,
        }
    }
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            version: VERSION,
            levels: BTreeMap::new(),
        }
    }
}

impl Progress {
    fn text(&self) -> Result<String, toml::ser::Error> {
        Ok(format!("{}\n{END_MARK}\n", toml::to_string(self)?))
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let text = str::from_utf8(bytes).ok()?.trim_end();
        let progress: Self = toml::from_str(text.strip_suffix(END_MARK)?).ok()?;
        (progress.version == VERSION).then_some(progress)
    }
}

pub struct SaveFile {
    path: PathBuf,
    is_left_alone: bool,
    _lock: Option<File>,
}

enum Claim {
    Held(File),
    HeldElsewhere,
    Unavailable,
}

pub struct Opened {
    pub file: SaveFile,
    pub progress: Progress,
    pub notice: Option<String>,
}

impl SaveFile {
    pub fn open(path: PathBuf) -> Opened {
        let claim = claim(&path);
        let mut file = Self {
            path,
            is_left_alone: matches!(claim, Claim::HeldElsewhere),
            _lock: match claim {
                Claim::Held(lock) => Some(lock),
                Claim::HeldElsewhere | Claim::Unavailable => None,
            },
        };
        if file.is_left_alone {
            let saved = fs::read(&file.path).ok();
            return Opened {
                file,
                progress: saved
                    .and_then(|bytes| Progress::parse(&bytes))
                    .unwrap_or_default(),
                notice: Some(
                    "Babbage is already open in another window. Nothing you do in this one will be saved."
                        .to_owned(),
                ),
            };
        }
        let (progress, notice) = match fs::read(&file.path) {
            Ok(bytes) => match Progress::parse(&bytes) {
                Some(progress) => (progress, None),
                None => {
                    let notice = file.set_aside(
                        "Your saved progress is damaged or from another version of the game, so you are starting from the beginning.",
                    );
                    (Progress::default(), Some(notice))
                }
            },
            Err(error) if error.kind() == ErrorKind::NotFound => (Progress::default(), None),
            Err(error) => {
                let notice = file.leave_alone("Your saved progress could not be opened.", &error);
                (Progress::default(), Some(notice))
            }
        };
        Opened {
            file,
            progress,
            notice,
        }
    }

    pub fn is_left_alone(&self) -> bool {
        self.is_left_alone
    }

    pub fn set_aside(&mut self, what_happened: &str) -> String {
        match copy_aside(&self.path) {
            Ok(copy) => format!("{what_happened} The old save is kept at {}", copy.display()),
            Err(error) => self.leave_alone(what_happened, &error),
        }
    }

    pub fn write(&self, progress: &Progress) -> Result<(), String> {
        if self.is_left_alone {
            return Ok(());
        }
        replace(&self.path, progress)
            .map_err(|error| format!("Your progress could not be saved: {error}."))
    }

    fn leave_alone(&mut self, what_happened: &str, error: &io::Error) -> String {
        self.is_left_alone = true;
        format!(
            "{what_happened} To protect the save at {}, nothing you do now will be saved. The problem was: {error}.",
            self.path.display()
        )
    }
}

fn claim(path: &Path) -> Claim {
    let folder_is_ready = path
        .parent()
        .is_none_or(|folder| fs::create_dir_all(folder).is_ok());
    if !folder_is_ready {
        return Claim::Unavailable;
    }
    let Ok(lock) = File::create(path.with_extension("lock")) else {
        return Claim::Unavailable;
    };
    match lock.try_lock() {
        Ok(()) => Claim::Held(lock),
        Err(TryLockError::WouldBlock) => Claim::HeldElsewhere,
        Err(TryLockError::Error(_)) => Claim::Unavailable,
    }
}

fn copy_aside(path: &Path) -> io::Result<PathBuf> {
    let mut original = File::open(path)?;
    let mut number = 1;
    loop {
        let aside = path.with_extension(format!("damaged-{number}.toml"));
        match File::create_new(&aside) {
            Ok(mut copy) => {
                io::copy(&mut original, &mut copy)?;
                copy.sync_all()?;
                return Ok(aside);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

fn replace(path: &Path, progress: &Progress) -> io::Result<()> {
    let text = progress.text().map_err(io::Error::other)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let unfinished = path.with_extension("unfinished");
    let mut file = File::create(&unfinished)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&unfinished, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Board, PartKind, Signal, Socket};
    use crate::training_loop::LoopStep;
    use crate::value::Shape;

    #[test]
    fn a_save_cut_short_anywhere_is_noticed() {
        let mut board = Board::default();
        let input = board.add_input(Signal::Forward, Shape::Number);
        let node = board.add_part(PartKind::Add);
        board.connect(input, Socket { node, slot: 0 }).unwrap();
        let layout = Work::Wiring(Layout::of(&board, &[(1.0, 2.0)]));
        let order = Work::Loop(StepOrder::of(&LoopStep::ALL));
        let ordered = LevelProgress {
            best_error: None,
            board: order.clone(),
            solution: Some(order),
        };
        let code = Work::of_code("def f():\n\treturn '''\"\"\" \\ é\u{202e}\r\n# end of save\n");
        let written = LevelProgress {
            best_error: None,
            board: code.clone(),
            solution: Some(code),
        };
        let solved = LevelProgress {
            best_error: Some(1.25),
            board: layout.clone(),
            solution: Some(layout),
        };
        let mut progress = Progress::default();
        progress.levels.insert("1-01".to_owned(), solved.clone());
        progress.levels.insert("1-02".to_owned(), solved);
        progress.levels.insert("2-08".to_owned(), ordered);
        progress.levels.insert("3-03".to_owned(), written);

        let text = progress.text().unwrap();
        assert_eq!(Progress::parse(text.as_bytes()), Some(progress));
        for length in 0..text.trim_end().len() {
            let cut = &text.as_bytes()[..length];
            assert_eq!(Progress::parse(cut), None, "cut at {length}");
        }
    }
}
