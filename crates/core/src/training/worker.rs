use std::io;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::thread::{self, JoinHandle};

use super::{Round, Runner};

const ROUNDS_AHEAD: usize = 4;

pub struct Worker {
    rounds: Option<Receiver<Round>>,
    thread: Option<JoinHandle<()>>,
}

pub enum Next {
    Round(Round),
    StillWorking,
    Gone,
}

impl Worker {
    pub fn start(mut runner: Runner, rounds: usize) -> io::Result<Self> {
        let (sender, receiver) = sync_channel(ROUNDS_AHEAD);
        let work = move || {
            for _ in 0..rounds {
                let round = runner.go_around();
                let is_last = round.has_run_away;
                if sender.send(round).is_err() || is_last {
                    break;
                }
            }
        };
        let thread = thread::Builder::new()
            .name("training".to_owned())
            .spawn(work)?;
        Ok(Self {
            rounds: Some(receiver),
            thread: Some(thread),
        })
    }

    pub fn next(&self) -> Next {
        match self.rounds.as_ref().map(Receiver::try_recv) {
            Some(Ok(round)) => Next::Round(round),
            Some(Err(TryRecvError::Empty)) => Next::StillWorking,
            Some(Err(TryRecvError::Disconnected)) | None => Next::Gone,
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.rounds.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
