use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::dial_files::{DialFiles, DialSet, Loss};
use crate::layout::Layout;
use crate::training_loop::StepOrder;

const VERSION: u32 = 1;
const END_MARK: &str = "# end of save";
const WINDOWS_ACCESS_DENIED: i32 = 5;
const WINDOWS_SHARING_VIOLATION: i32 = 32;
const TRIES_WHILE_IN_USE: usize = 5;
const WAIT_WHILE_IN_USE: Duration = Duration::from_millis(20);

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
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

    fn wiring_mut(&mut self) -> Option<&mut Layout> {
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

    fn dial_sets(&self) -> impl Iterator<Item = &DialSet> {
        self.levels
            .values()
            .flat_map(|level| [Some(&level.board), level.solution.as_ref()])
            .flatten()
            .filter_map(Work::wiring)
            .flat_map(Layout::dial_sets)
    }

    fn load_dials(&mut self, files: &mut DialFiles) -> Vec<LostDials> {
        let mut lost: Vec<LostDials> = Vec::new();
        for (level, progress) in &mut self.levels {
            let mut load = |work: &mut Work| {
                let mut is_whole = true;
                for set in work
                    .wiring_mut()
                    .into_iter()
                    .flat_map(Layout::dial_sets_mut)
                {
                    if let Err(loss) = files.load(set) {
                        is_whole = false;
                        let file = set.file().to_owned();
                        if !lost.iter().any(|other| other.file == file) {
                            lost.push(LostDials {
                                level: level.clone(),
                                file,
                                loss,
                            });
                        }
                    }
                }
                is_whole
            };
            if !load(&mut progress.board)
                && let Some(layout) = progress.board.wiring_mut()
            {
                layout.put_missing_dials_at_0();
            }
            if !progress.solution.as_mut().is_none_or(load) {
                progress.solution = None;
            }
        }
        lost
    }
}

pub struct LostDials {
    pub level: String,
    file: String,
    loss: Loss,
}

struct Writer {
    path: PathBuf,
    dial_files: DialFiles,
}

impl Writer {
    fn write(&mut self, progress: &Progress) -> Result<(), String> {
        self.try_to_write(progress)
            .map_err(|error| could_not_be_saved(&error))
    }

    fn try_to_write(&mut self, progress: &Progress) -> io::Result<()> {
        for set in progress.dial_sets() {
            self.dial_files.write(set)?;
        }
        let text = progress.text().map_err(io::Error::other)?;
        replace_file(&self.path, text.as_bytes())?;
        let used: BTreeSet<&str> = progress.dial_sets().map(DialSet::file).collect();
        let path = &self.path;
        self.dial_files
            .remove_all_but(&used, |name| is_mentioned_in_a_save_kept_aside(path, name));
        Ok(())
    }
}

fn could_not_be_saved(error: &io::Error) -> String {
    format!("Your progress could not be saved: {error}.")
}

fn is_mentioned_in_a_save_kept_aside(path: &Path, name: &str) -> bool {
    let (Some(folder), Some(stem)) = (path.parent(), path.file_stem()) else {
        return false;
    };
    let start = format!("{}.damaged-", stem.to_string_lossy());
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&start))
        .any(|entry| {
            fs::read(entry.path()).map_or(true, |bytes| {
                bytes
                    .windows(name.len())
                    .any(|part| part == name.as_bytes())
            })
        })
}

pub struct SaveFile {
    path: PathBuf,
    is_left_alone: bool,
    writer: Arc<Mutex<Writer>>,
    writing: Option<JoinHandle<Result<(), String>>>,
    _lock: Option<File>,
}

impl Drop for SaveFile {
    fn drop(&mut self) {
        let _ = self.finish_writing();
    }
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
    pub lost_dials: Vec<LostDials>,
}

impl SaveFile {
    pub fn open(path: PathBuf) -> Opened {
        let claim = claim(&path);
        let writer = Writer {
            dial_files: DialFiles::beside(&path),
            path: path.clone(),
        };
        let mut file = Self {
            path,
            is_left_alone: matches!(claim, Claim::HeldElsewhere),
            writer: Arc::new(Mutex::new(writer)),
            writing: None,
            _lock: match claim {
                Claim::Held(lock) => Some(lock),
                Claim::HeldElsewhere | Claim::Unavailable => None,
            },
        };
        if file.is_left_alone {
            let saved = fs::read(&file.path).ok();
            let mut progress = saved
                .and_then(|bytes| Progress::parse(&bytes))
                .unwrap_or_default();
            progress.load_dials(&mut file.writer().dial_files);
            return Opened {
                file,
                progress,
                lost_dials: Vec::new(),
                notice: Some(
                    "Babbage is already open in another window. Nothing you do in this one will be saved."
                        .to_owned(),
                ),
            };
        }
        let (mut progress, notice) = match fs::read(&file.path) {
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
        let lost_dials = progress.load_dials(&mut file.writer().dial_files);
        Opened {
            file,
            progress,
            notice,
            lost_dials,
        }
    }

    fn writer(&self) -> MutexGuard<'_, Writer> {
        self.writer.lock().unwrap_or_else(PoisonError::into_inner)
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

    pub fn set_dials_aside(&mut self, levels: &str, lost: &[LostDials]) -> String {
        for dials in lost {
            if let Loss::Unreadable(error) = &dials.loss {
                let what_happened = format!("The trained dials from {levels} could not be opened.");
                return self.leave_alone(&what_happened, error);
            }
        }
        let what_happened = format!(
            "The trained dials from {levels} are damaged or missing, so that machine has to be trained again."
        );
        let notice = self.set_aside(&what_happened);
        if self.is_left_alone {
            return notice;
        }
        let mut kept = Vec::new();
        for dials in lost {
            if matches!(dials.loss, Loss::Damaged) {
                let attempt = self.writer().dial_files.set_aside(&dials.file);
                match attempt {
                    Ok(aside) => kept.push(aside.display().to_string()),
                    Err(error) => return self.leave_alone(&what_happened, &error),
                }
            }
        }
        if kept.is_empty() {
            notice
        } else {
            format!("{notice}, and the damaged dials at {}", kept.join(", "))
        }
    }

    pub fn write(&mut self, progress: &Progress) -> Result<(), String> {
        if self.is_left_alone {
            return Ok(());
        }
        let _ = self.finish_writing();
        self.writer().write(progress)
    }

    pub fn write_soon(&mut self, progress: &Progress) -> Result<(), String> {
        let is_busy = self.writing.as_ref().is_some_and(|it| !it.is_finished());
        if self.is_left_alone || is_busy {
            return Ok(());
        }
        let earlier = self.finish_writing();
        let (writer, progress) = (Arc::clone(&self.writer), progress.clone());
        let work = move || {
            let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
            writer.write(&progress)
        };
        let thread = thread::Builder::new().name("saving".to_owned()).spawn(work);
        self.writing = Some(thread.map_err(|error| could_not_be_saved(&error))?);
        earlier
    }

    fn finish_writing(&mut self) -> Result<(), String> {
        let Some(writing) = self.writing.take() else {
            return Ok(());
        };
        writing
            .join()
            .unwrap_or_else(|_| Err("Your progress could not be saved.".to_owned()))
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
    let Ok(lock) = retry_while_in_use(|| File::create(path.with_extension("lock"))) else {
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

pub(crate) fn replace_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let unfinished = path.with_extension("unfinished");
    let mut file = File::create(&unfinished)?;
    file.write_all(contents)?;
    file.sync_all()?;
    drop(file);
    retry_while_in_use(|| fs::rename(&unfinished, path))
}

fn retry_while_in_use<T>(attempt: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..TRIES_WHILE_IN_USE {
        match attempt() {
            Err(error) if is_in_use_on_windows(&error) => thread::sleep(WAIT_WHILE_IN_USE),
            result => return result,
        }
    }
    attempt()
}

fn is_in_use_on_windows(error: &io::Error) -> bool {
    cfg!(windows)
        && matches!(
            error.raw_os_error(),
            Some(WINDOWS_ACCESS_DENIED | WINDOWS_SHARING_VIOLATION)
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Board, PartKind, Signal, Socket};
    use crate::training_loop::LoopStep;
    use crate::value::Shape;

    #[cfg(windows)]
    #[test]
    fn a_file_another_program_holds_is_replaced_once_it_lets_go() {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARE_READ: u32 = 1;

        let folder = tempfile::TempDir::new().unwrap();
        let path = folder.path().join("progress.toml");
        fs::write(&path, "old").unwrap();
        let hold = || {
            let mut options = File::options();
            options.read(true).share_mode(SHARE_READ);
            options.open(&path).unwrap()
        };

        let held = hold();
        assert!(replace_file(&path, b"new").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        drop(held);

        let held = hold();
        let letting_go = thread::spawn(move || {
            thread::sleep(WAIT_WHILE_IN_USE * 2);
            drop(held);
        });
        replace_file(&path, b"new").unwrap();
        letting_go.join().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[cfg(windows)]
    #[test]
    fn a_lock_file_another_program_holds_is_claimed_once_it_lets_go() {
        use std::os::windows::fs::OpenOptionsExt;

        let folder = tempfile::TempDir::new().unwrap();
        let path = folder.path().join("progress.toml");
        let mut options = File::options();
        options
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0);
        let held = options.open(path.with_extension("lock")).unwrap();
        let letting_go = thread::spawn(move || {
            thread::sleep(WAIT_WHILE_IN_USE * 2);
            drop(held);
        });
        assert!(matches!(claim(&path), Claim::Held(_)));
        letting_go.join().unwrap();
    }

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
            temperature: None,
            board: order.clone(),
            solution: Some(order),
        };
        let code = Work::of_code("def f():\n\treturn '''\"\"\" \\ é\u{202e}\r\n# end of save\n");
        let written = LevelProgress {
            best_error: None,
            temperature: Some(0.7),
            board: code.clone(),
            solution: Some(code),
        };
        let solved = LevelProgress {
            best_error: Some(1.25),
            temperature: None,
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
