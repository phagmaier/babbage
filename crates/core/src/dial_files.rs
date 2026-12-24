use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::save_file::replace_file;

const EXTENSION: &str = "dials";
const UNFINISHED: &str = "unfinished";
const NAME_LENGTH: usize = 16;
const BYTES_PER_DIAL: usize = size_of::<f64>();

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialSet {
    file: String,
    #[serde(skip)]
    settings: Arc<[f64]>,
}

impl PartialEq for DialSet {
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file
    }
}

impl DialSet {
    pub fn of(settings: &[f64]) -> Self {
        Self {
            file: name_for(&bytes_of(settings)),
            settings: settings.into(),
        }
    }

    pub fn settings(&self) -> &[f64] {
        &self.settings
    }

    pub fn file(&self) -> &str {
        &self.file
    }
}

fn bytes_of(settings: &[f64]) -> Vec<u8> {
    settings.iter().flat_map(|it| it.to_le_bytes()).collect()
}

fn name_for(bytes: &[u8]) -> String {
    const START: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let sum = bytes.iter().fold(START, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(PRIME)
    });
    format!("{sum:016x}")
}

fn is_name(text: &str) -> bool {
    text.len() == NAME_LENGTH && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub enum Loss {
    Missing,
    Damaged,
    Unreadable(io::Error),
}

pub struct DialFiles {
    folder: PathBuf,
    sound: BTreeSet<String>,
}

impl DialFiles {
    pub fn beside(save: &Path) -> Self {
        Self {
            folder: save.with_extension(EXTENSION),
            sound: BTreeSet::new(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name).with_extension(EXTENSION)
    }

    pub fn load(&mut self, set: &mut DialSet) -> Result<(), Loss> {
        if !is_name(&set.file) {
            return Err(Loss::Missing);
        }
        let bytes = match fs::read(self.path(&set.file)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Err(Loss::Missing),
            Err(error) => return Err(Loss::Unreadable(error)),
        };
        let (dials, rest) = bytes.as_chunks::<BYTES_PER_DIAL>();
        if name_for(&bytes) != set.file || !rest.is_empty() {
            return Err(Loss::Damaged);
        }
        set.settings = dials.iter().map(|dial| f64::from_le_bytes(*dial)).collect();
        self.sound.insert(set.file.clone());
        Ok(())
    }

    pub fn set_aside(&self, name: &str) -> io::Result<PathBuf> {
        let path = self.path(name);
        let mut number = 1;
        loop {
            let aside = path.with_extension(format!("damaged-{number}.{EXTENSION}"));
            if !aside.try_exists()? {
                fs::rename(&path, &aside)?;
                return Ok(aside);
            }
            number += 1;
        }
    }

    pub fn write(&mut self, set: &DialSet) -> io::Result<()> {
        let path = self.path(&set.file);
        if self.sound.contains(&set.file) && path.try_exists()? {
            return Ok(());
        }
        replace_file(&path, &bytes_of(&set.settings))?;
        self.sound.insert(set.file.clone());
        Ok(())
    }

    pub fn remove_all_but(&mut self, used: &BTreeSet<&str>, is_mentioned: impl Fn(&str) -> bool) {
        let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        for path in entries.map(|entry| entry.path()) {
            let [name, extension] =
                [path.file_stem(), path.extension()].map(|it| it.and_then(|it| it.to_str()));
            let (Some(name), Some(EXTENSION | UNFINISHED)) = (name, extension) else {
                continue;
            };
            if is_name(name) && !used.contains(name) && !is_mentioned(name) {
                self.sound.remove(name);
                let _ = fs::remove_file(&path);
            }
        }
    }
}
