use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

use crate::board::{Board, NodeId, Outlet, PartKind, Socket};
use crate::code_trial::{CodeReport, CodeTrial};
use crate::layout::{Layout, Place};
use crate::letter_model::LetterModel;
use crate::level::{Level, LevelProblem, Report};
use crate::names::SYMBOLS;
use crate::number_text::{score_text, told_apart};
use crate::picking::{PICKER_FROM_THE_GAME, Trial};
use crate::player_code::{self, Program};
use crate::save_file::{LostDials, Opened, Progress, SaveFile, Work};
use crate::speaking::{
    HIGHEST_TEMPERATURE, LOWEST_TEMPERATURE, Rehearsal, USUAL_TEMPERATURE, Voice,
};
use crate::training::letters::{best_possible_error, trained_name_model};
use crate::training::{Settings, Target, Training};
use crate::training_loop::{LoopRun, LoopStep, StepOrder};
use crate::value::Value;

const TRAINER: &str = "Trainer";
const PICKER: &str = "Picker";
const LETTER_MODEL: &str = "Letter model";
const NAME_MODEL: &str = "Name model";
const TEST_SPLIT: &str = "Test split";
const VOICE: &str = "Babbage’s voice";
const NO_ERROR_YET: &str = "–";

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    chapter: u32,
    number: u32,
}

pub struct Stage {
    id: String,
    position: Position,
    skips: Option<[Position; 2]>,
    pub level: Result<Rc<Level>, LevelProblem>,
}

pub struct Campaign {
    pub stages: Vec<Stage>,
    pub notice: Option<String>,
    pub save_problem: Option<String>,
    progress: Progress,
    save_file: SaveFile,
}

pub struct TrainingResult {
    pub message: String,
    pub is_solved: bool,
}

pub struct Inside {
    pub caption: String,
    pub level: Rc<Level>,
    pub board: Board,
    pub places: Vec<Place>,
    pub inputs: BTreeMap<NodeId, Value>,
}

impl Position {
    fn read(text: &str) -> Option<Self> {
        let (chapter, number) = text.split_once('-')?;
        Some(Self {
            chapter: chapter.parse().ok()?,
            number: number.parse().ok()?,
        })
    }
}

impl fmt::Display for Position {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.chapter, self.number)
    }
}

fn skipped_positions(id: &str) -> Option<[Position; 2]> {
    let (first, second) = id.strip_prefix("skip-")?.split_once("-and-")?;
    Some([Position::read(first)?, Position::read(second)?])
}

impl Stage {
    fn read(file_name: &str, text: &str) -> Self {
        let id = file_name.strip_suffix(".toml").unwrap_or(file_name);
        let skips = skipped_positions(id);
        let position = skips.map(|[first, _]| first).or_else(|| Position::read(id));
        let level = match position {
            Some(_) => Level::parse(file_name, text).map(Rc::new),
            None => Err(LevelProblem::new(
                file_name,
                "the name should look like 2-04.toml or skip-1-05-and-1-06.toml".to_owned(),
            )),
        };
        Self {
            id: id.to_owned(),
            position: position.unwrap_or_default(),
            skips,
            level,
        }
    }

    pub fn chapter(&self) -> u32 {
        self.position.chapter
    }

    pub fn label(&self) -> String {
        self.skipped_labels().map_or_else(
            || self.position.to_string(),
            |labels| format!("the challenge for {labels}"),
        )
    }

    pub fn heading(&self) -> String {
        let title = self.level.as_ref().ok().map(|level| &level.title);
        match (&self.skips, title) {
            (Some(_), Some(title)) => format!("Skip challenge: {title}"),
            (Some(_), None) => "Skip challenge".to_owned(),
            (None, Some(title)) => format!("{} {title}", self.position),
            (None, None) => format!("Level {}", self.position),
        }
    }

    pub fn skipped_labels(&self) -> Option<String> {
        self.skips
            .map(|[first, second]| format!("{first} and {second}"))
    }

    fn is_challenge(&self) -> bool {
        self.skips.is_some()
    }

    fn is_level_at(&self, position: Position) -> bool {
        !self.is_challenge() && self.position == position
    }
}

fn refuse_missing_levels(stages: &mut [Stage]) {
    let levels: Vec<Position> = stages
        .iter()
        .filter(|stage| !stage.is_challenge())
        .map(|stage| stage.position)
        .collect();
    for stage in stages {
        let mut skipped = stage.skips.into_iter().flatten();
        if let Some(missing) = skipped.find(|position| !levels.contains(position)) {
            stage.level = Err(LevelProblem::new(
                &format!("{}.toml", stage.id),
                format!("there is no level {missing} to skip"),
            ));
        }
    }
}

fn refuse_missing_rivals(stages: &mut [Stage]) {
    let ids: Vec<String> = stages.iter().map(|stage| stage.id.clone()).collect();
    for stage in stages {
        let contest = stage.level.as_ref().ok().and_then(|it| it.contest.as_ref());
        if let Some(contest) = contest
            && let Some(rival) = &contest.rival
            && !ids.contains(rival)
        {
            stage.level = Err(LevelProblem::new(
                &format!("{}.toml", stage.id),
                format!("there is no level {rival} for training to beat"),
            ));
        }
    }
}

impl Campaign {
    pub fn open<'a>(
        save_path: PathBuf,
        level_files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        let mut stages: Vec<Stage> = level_files
            .into_iter()
            .map(|(file_name, text)| Stage::read(file_name, text))
            .collect();
        stages.sort_by_key(|stage| (stage.position, !stage.is_challenge()));
        refuse_missing_levels(&mut stages);
        refuse_missing_rivals(&mut stages);
        let Opened {
            file,
            progress,
            notice,
            lost_dials,
        } = SaveFile::open(save_path);
        let mut campaign = Self {
            stages,
            notice,
            save_problem: None,
            progress,
            save_file: file,
        };
        campaign.report_lost_dials(&lost_dials);
        campaign.clear_what_no_longer_fits();
        campaign
    }

    pub fn is_solved(&self, index: usize) -> bool {
        self.passing_work(index).is_some()
    }

    pub fn is_skipped(&self, index: usize) -> bool {
        let Some(stage) = self.stages.get(index) else {
            return false;
        };
        self.stages
            .iter()
            .enumerate()
            .filter(|(challenge, _)| self.is_solved(*challenge))
            .flat_map(|(_, challenge)| challenge.skips.into_iter().flatten())
            .any(|position| stage.is_level_at(position))
    }

    pub fn is_open(&self, index: usize) -> bool {
        index < self.stages.len()
            && (self.is_passed(index)
                || self
                    .index_before(index)
                    .is_none_or(|before| self.is_passed(before)))
    }

    pub fn level_before(&self, index: usize) -> Option<&Stage> {
        self.stages.get(self.index_before(index)?)
    }

    pub fn next_open_level(&self, index: usize) -> Option<usize> {
        self.level_after(index).filter(|next| self.is_open(*next))
    }

    pub fn toolbox(&self) -> Vec<PartKind> {
        self.unlocked_before(self.stages.len())
    }

    pub fn trainer(&self) -> Option<Vec<LoopStep>> {
        (0..self.stages.len()).find_map(|index| self.passing_work(index)?.step_order()?.restore())
    }

    pub fn picker(&self) -> Option<&str> {
        let teaches_it = |index: &usize| self.level(*index).is_some_and(Level::teaches_the_picker);
        let mut teachers = (0..self.stages.len()).filter(teaches_it);
        let own = teachers
            .clone()
            .find_map(|index| self.passing_work(index)?.code());
        own.or_else(|| {
            teachers
                .any(|index| self.is_skipped(index))
                .then_some(PICKER_FROM_THE_GAME)
        })
    }

    fn has_solved(&self, is_it: fn(&Level) -> bool) -> bool {
        (0..self.stages.len())
            .any(|index| self.level(index).is_some_and(is_it) && self.is_solved(index))
    }

    pub fn toolbox_titles(&self) -> Vec<&'static str> {
        let parts = self.toolbox().into_iter().map(PartKind::title);
        let has_letter_model = self.has_solved(Level::is_matched_with_counts);
        let has_name_model = self.has_solved(Level::learns_every_name);
        let has_test_split = self.has_solved(Level::holds_out_names);
        let has_voice = self.has_solved(|level| level.speaking.is_some());
        parts
            .chain(self.trainer().map(|_| TRAINER))
            .chain(self.picker().map(|_| PICKER))
            .chain(has_letter_model.then_some(LETTER_MODEL))
            .chain(has_name_model.then_some(NAME_MODEL))
            .chain(has_test_split.then_some(TEST_SPLIT))
            .chain(has_voice.then_some(VOICE))
            .collect()
    }

    pub fn parts_for(&self, index: usize) -> Vec<PartKind> {
        let supplied = self.level(index).map_or(&[][..], |level| &level.parts);
        without_repeats(supplied.iter().copied().chain(self.unlocked_before(index)))
    }

    pub fn board(&self, index: usize) -> (Board, Vec<Place>) {
        let Some(level) = self.level(index) else {
            return Default::default();
        };
        self.progress
            .levels
            .get(&self.stages[index].id)
            .and_then(|progress| progress.board.wiring()?.restore(level.empty_board()))
            .or_else(|| self.untrained_name_model(level))
            .unwrap_or_else(|| (level.empty_board(), Vec::new()))
    }

    fn untrained_name_model(&self, level: &Level) -> Option<(Board, Vec<Place>)> {
        if !level.holds_out_names() {
            return None;
        }
        let (mut board, places) = self.trained_on_every_name()?.restore(level.empty_board())?;
        let parts: Vec<NodeId> = board.parts().map(|(part, _)| part).collect();
        for part in parts {
            board.set_dials(part, &vec![0.0; board.dial_settings(part).len()]);
        }
        Some((board, places))
    }

    fn trained_on_every_name(&self) -> Option<&Layout> {
        (0..self.stages.len())
            .filter(|index| self.level(*index).is_some_and(Level::learns_every_name))
            .find_map(|index| self.solution(index))
    }

    pub fn loop_steps(&self, index: usize) -> Vec<LoopStep> {
        self.stages
            .get(index)
            .and_then(|stage| self.progress.levels.get(&stage.id))
            .and_then(|progress| progress.board.step_order()?.restore())
            .unwrap_or_default()
    }

    pub fn code(&self, index: usize) -> Option<&str> {
        let starter = self.level(index)?.starter()?;
        let progress = self.progress.levels.get(&self.stages[index].id);
        let written = progress.and_then(|progress| progress.board.code());
        Some(written.unwrap_or(starter))
    }

    pub fn look_inside(
        &self,
        board: &Board,
        values: &BTreeMap<Outlet, Value>,
        part: NodeId,
    ) -> Result<Inside, String> {
        let nothing = || "There is no wiring to show inside this part.".to_owned();
        let kind = board.kind(part).ok_or_else(nothing)?;
        let builder = self.builder_of(kind).ok_or_else(nothing)?;
        let stage = &self.stages[builder];
        let level = stage.level.as_ref().map_err(LevelProblem::to_string)?;
        let label = stage.label();
        let solution = self.solution(builder).ok_or_else(|| {
            if self.is_skipped(builder) {
                format!("You skipped {label}. Solve it to see your own wiring inside this part.")
            } else {
                format!("Solve {label} again to see your wiring inside this part.")
            }
        })?;
        let arriving: Vec<Option<Value>> = (0..kind.input_count())
            .map(|slot| {
                let source = board.source(Socket { node: part, slot })?;
                values.get(&source).cloned()
            })
            .collect();
        let fitted = arriving
            .iter()
            .flatten()
            .find_map(Value::list_length)
            .filter(|_| !kind.built_from().is_empty())
            .map(|length| solution.restore(level.board_with_lists_of(length)));
        let only_fits_its_own_level = matches!(fitted, Some(None));
        let (inside, places) = fitted
            .flatten()
            .or_else(|| solution.restore(level.empty_board()))
            .ok_or_else(nothing)?;
        let (inputs, caption) = if kind == PartKind::LetterInput {
            (
                level.values_on(&inside, 0),
                format!(
                    "Your wiring from {label}, with the letter from its case 1. It has {} places, \
                     and this part has one for each of the {SYMBOLS} symbols.",
                    level.symbols()
                ),
            )
        } else if kind.built_from().is_empty() || only_fits_its_own_level {
            let numbers = if kind.dial_count() > 0 {
                "its case 1 and the dials you set there"
            } else {
                "the numbers from its case 1"
            };
            (
                level.values_on(&inside, 0),
                format!("Your wiring from {label}, with {numbers}."),
            )
        } else {
            let numbers = level.values_inside(kind, &arriving, board.dial_settings(part));
            let shows_one_place = !level.takes_lists()
                && arriving
                    .iter()
                    .flatten()
                    .any(|value| value.single().is_none());
            let source_of_numbers = if shows_one_place && kind == PartKind::Surprise {
                "used once for each place in the list. This is the place with the highest chance."
            } else if shows_one_place {
                "used once for each place in the lists. This is the first place."
            } else {
                "with the numbers reaching this part now."
            };
            let output = level
                .output_among_several(kind)
                .map_or_else(String::new, |output| format!(" It ends at “{output}”."));
            (
                inside
                    .inputs()
                    .zip(numbers)
                    .filter_map(|(input, value)| Some((input, value?)))
                    .collect(),
                format!("Your wiring from {label}, {source_of_numbers}{output}"),
            )
        };
        Ok(Inside {
            caption,
            level: Rc::clone(level),
            board: inside,
            places,
            inputs,
        })
    }

    pub fn keep_board(&mut self, index: usize, board: &Board, places: &[Place]) {
        let error = self
            .level(index)
            .and_then(|level| level.average_error(board));
        self.note_board(index, board, places, error);
        self.save();
    }

    fn note_board(&mut self, index: usize, board: &Board, places: &[Place], error: Option<f64>) {
        let id = self.stages[index].id.clone();
        let progress = self.progress.levels.entry(id).or_default();
        progress.board = Work::Wiring(Layout::of(board, places));
        progress.best_error = progress
            .best_error
            .into_iter()
            .chain(error.filter(|error| error.is_finite()))
            .reduce(f64::min);
    }

    pub fn best_error(&self, index: usize) -> Option<f64> {
        let id = &self.stages.get(index)?.id;
        self.progress.levels.get(id)?.best_error
    }

    pub fn solved_dials(&self, index: usize) -> Vec<f64> {
        if self
            .level(index)
            .is_some_and(|level| level.speaking.is_some())
        {
            let model = self.model_to_speak_with();
            return model.map_or_else(|_| Vec::new(), |model| model.dials().copied().collect());
        }
        let solved = self
            .level(index)
            .zip(self.solution(index))
            .and_then(|(level, solution)| solution.restore(level.empty_board()));
        let Some((board, _)) = solved else {
            return Vec::new();
        };
        board
            .parts()
            .flat_map(|(part, _)| board.dial_settings(part))
            .copied()
            .collect()
    }

    pub fn test(&mut self, index: usize, board: &Board, places: &[Place]) -> Option<Report> {
        let level = self.level(index)?;
        if !level.has_board() || level.contest.is_some() {
            return None;
        }
        let mut report = level.test(board);
        if report.missed.is_empty() {
            let solution = Work::Wiring(Layout::of(board, places));
            report.message += &self.accept_solution(index, solution);
            self.keep_board(index, board, places);
        }
        Some(report)
    }

    pub fn keep_loop(&mut self, index: usize, steps: &[LoopStep]) {
        let id = self.stages[index].id.clone();
        self.progress.levels.entry(id).or_default().board = Work::Loop(StepOrder::of(steps));
        self.save();
    }

    pub fn run_loop(&mut self, index: usize, steps: &[LoopStep]) -> Option<LoopRun> {
        let mut run = self.level(index)?.training_loop.as_ref()?.run(steps);
        if run.is_solved {
            let solution = Work::Loop(StepOrder::of(steps));
            run.message += &self.accept_solution(index, solution);
            self.keep_loop(index, steps);
        }
        Some(run)
    }

    pub fn keep_code(&mut self, index: usize, code: &str) -> Result<(), String> {
        player_code::check_length(code)
            .map_err(|mistake| format!("Your last changes are not saved. {mistake}"))?;
        let id = self.stages[index].id.clone();
        self.progress.levels.entry(id).or_default().board = Work::of_code(code);
        self.save();
        Ok(())
    }

    pub fn begin_code_trial(&self, index: usize, code: &str) -> Result<CodeTrial, String> {
        let level = self.level(index);
        let nothing = || "There is no code to run in this level.".to_owned();
        if let Some(speaking) = level.and_then(|level| level.speaking.as_ref()) {
            let (picker, _) = (self.picker_to_speak_with()?, self.model_to_speak_with()?);
            return Ok(CodeTrial::Speaking(Rehearsal::begin(
                speaking, code, picker,
            )));
        }
        let picking = level.and_then(|level| level.picking.as_ref());
        let trial = Trial::begin(picking.ok_or_else(nothing)?, code);
        Ok(CodeTrial::Picking(trial))
    }

    pub fn end_code_trial(&mut self, index: usize, trial: &CodeTrial) -> CodeReport {
        let mut report = trial.report();
        if report.is_solved {
            let work = Work::of_code(trial.code());
            report.message += &self.accept_solution(index, work.clone());
            let id = self.stages[index].id.clone();
            self.progress.levels.entry(id).or_default().board = work;
            self.save();
        }
        report
    }

    pub fn voice(&self) -> Result<Voice, String> {
        let is_speaking = |level: &Level| level.speaking.is_some();
        let code = (0..self.stages.len())
            .filter(|index| self.level(*index).is_some_and(is_speaking))
            .find_map(|index| self.passing_work(index)?.code());
        let make_name = code.and_then(|code| Program::parse(code).ok());
        let make_name = make_name
            .ok_or_else(|| self.how_to_get_back("Babbage speaks with", "loop", is_speaking))?;
        let (picker, model) = (self.picker_to_speak_with()?, self.model_to_speak_with()?);
        Ok(Voice::new(make_name, picker, model))
    }

    fn picker_to_speak_with(&self) -> Result<Program, String> {
        let picker = self.picker().and_then(|code| Program::parse(code).ok());
        picker.ok_or_else(|| {
            self.how_to_get_back("Babbage speaks with", PICKER, Level::teaches_the_picker)
        })
    }

    fn model_to_speak_with(&self) -> Result<LetterModel, String> {
        let how_to_get_it =
            || self.how_to_get_back("Babbage speaks with", NAME_MODEL, Level::learns_every_name);
        let layout = self.trained_on_every_name().ok_or_else(how_to_get_it)?;
        self.stages
            .iter()
            .filter_map(|stage| stage.level.as_ref().ok())
            .find(|level| level.learns_every_name())
            .and_then(|level| layout.restore(level.empty_board()))
            .and_then(|(board, _)| trained_name_model(&board))
            .ok_or_else(how_to_get_it)
    }

    pub fn temperature(&self, index: usize) -> f64 {
        let stage = self.stages.get(index);
        let progress = stage.and_then(|stage| self.progress.levels.get(&stage.id));
        progress
            .and_then(|progress| progress.temperature)
            .filter(|kept| (LOWEST_TEMPERATURE..=HIGHEST_TEMPERATURE).contains(kept))
            .unwrap_or(USUAL_TEMPERATURE)
    }

    pub fn keep_temperature(&mut self, index: usize, temperature: f64) {
        if let Some(progress) = self.progress.levels.get_mut(&self.stages[index].id) {
            progress.temperature = Some(temperature);
            self.save();
        }
    }

    pub fn target(&self, index: usize) -> Option<Target> {
        let level = self.level(index)?;
        if level.is_matched_with_counts() {
            return Some(Target {
                error: best_possible_error(),
                name: "the count table’s".to_owned(),
            });
        }
        let limit = level.error_limit()?;
        let Some(rival) = &level.contest.as_ref()?.rival else {
            return Some(Target {
                error: limit,
                name: "the limit".to_owned(),
            });
        };
        let rival = self.stages.iter().position(|stage| stage.id == *rival)?;
        let label = self.stages[rival].label();
        let best = self.best_error(rival).filter(|best| *best < limit);
        Some(match best {
            Some(error) => Target {
                error,
                name: format!("your best from {label}"),
            },
            None => Target {
                error: limit,
                name: format!("the limit from {label}"),
            },
        })
    }

    pub fn score_against_target(&self, index: usize, board: &Board) -> Option<[String; 2]> {
        let level = self.level(index)?;
        self.score_of(
            index,
            level.average_error(board),
            level.error_on_few_names(board),
        )
    }

    pub fn score_in_training(&self, index: usize, training: &Training) -> Option<[String; 2]> {
        self.score_of(
            index,
            Some(training.last_score()),
            Some(training.last_error()),
        )
    }

    fn score_of(
        &self,
        index: usize,
        error: Option<f64>,
        error_in_training: Option<f64>,
    ) -> Option<[String; 2]> {
        let (level, target) = (self.level(index)?, self.target(index)?);
        let [score, to_beat] = told_apart(error.unwrap_or(f64::INFINITY), target.error);
        let score = error.map_or(NO_ERROR_YET, |_| &score);
        if level.holds_out_names() {
            let in_training = error_in_training.map_or(NO_ERROR_YET.to_owned(), score_text);
            return Some([
                format!("Held-out error {score}"),
                format!(
                    "Get it below {to_beat}, {}. On its 500 names: {in_training}",
                    target.name
                ),
            ]);
        }
        let goal = if level.is_matched_with_counts() {
            format!("The count table’s is {to_beat}, the best possible")
        } else if level.learns_names() {
            let one_letter = score_text(best_possible_error());
            format!(
                "Get it below {to_beat}, {}. One letter can’t get below {one_letter}",
                target.name
            )
        } else {
            format!("Get it below {to_beat}, {}", target.name)
        };
        Some([format!("Average error {score}"), goal])
    }

    pub fn begin_training(
        &self,
        index: usize,
        board: &Board,
        settings: Settings,
    ) -> Result<Training, String> {
        let level = self
            .level(index)
            .filter(|level| level.contest.is_some())
            .ok_or("There is nothing to train in this level.")?;
        if let Some(message) = level.missing_wire(board) {
            return Err(message);
        }
        let order = self
            .trainer()
            .ok_or_else(|| self.how_to_get_the_trainer())?;
        if level.is_matched_with_counts() {
            return Training::begin_on_letters(board, order, settings);
        }
        if level.holds_out_names() {
            return Training::begin_on_few_names(board, order, settings);
        }
        if level.learns_names() {
            return Training::begin_on_names(board, order, settings);
        }
        Training::begin(board, level.examples(board), order, settings)
    }

    fn how_to_get_the_trainer(&self) -> String {
        self.how_to_get_back("Training uses", TRAINER, |level| {
            level.training_loop.is_some()
        })
    }

    fn how_to_get_back(
        &self,
        use_of_it: &str,
        title: &str,
        teaches_it: fn(&Level) -> bool,
    ) -> String {
        let is_teacher = |stage: &&Stage| stage.level.as_ref().is_ok_and(|level| teaches_it(level));
        let teacher = self.stages.iter().find(is_teacher);
        teacher.map_or_else(
            || format!("{use_of_it} your {title}, and you don’t have it yet."),
            |stage| {
                let label = stage.label();
                format!("{use_of_it} your {title}. Solve {label} again to get it back.")
            },
        )
    }

    pub fn keep_training(&mut self, index: usize, training: &Training, places: &[Place]) {
        self.note_training(index, training, places);
        self.save();
    }

    pub fn keep_training_soon(&mut self, index: usize, training: &Training, places: &[Place]) {
        self.note_training(index, training, places);
        self.save_problem = self.save_file.write_soon(&self.progress).err();
    }

    fn note_training(&mut self, index: usize, training: &Training, places: &[Place]) {
        let error = Some(training.kept_score());
        self.note_board(index, &training.kept_board(), places, error);
    }

    pub fn end_training(
        &mut self,
        index: usize,
        training: &Training,
        places: &[Place],
    ) -> Option<TrainingResult> {
        let level = self.level(index)?;
        let board = training.kept_board();
        let (is_solved, mut message) = if let Some(likeness) = level.likeness(&board) {
            (likeness.is_close(), training.report_on_letters(&likeness))
        } else if level.learns_names() {
            let target = self.target(index)?;
            let report = if level.holds_out_names() {
                training.report_on_held_out_names(&target)
            } else {
                training.report_on_names(&target)
            };
            (training.beats(&target), report)
        } else {
            let target = self.target(index)?;
            let when_straight = level.contest.as_ref()?.when_straight.as_deref();
            (
                training.beats(&target),
                training.report(&target, when_straight),
            )
        };
        if is_solved {
            if !level.holds_out_names() {
                message += &format!(" {}", level.parts_verdict(board.part_count()));
            }
            let solution = Work::Wiring(Layout::of(&board, places));
            message += &self.accept_solution(index, solution);
        }
        self.note_training(index, training, places);
        self.save();
        Some(TrainingResult { message, is_solved })
    }

    fn accept_solution(&mut self, index: usize, solution: Work) -> String {
        let known = self.toolbox_titles();
        let id = self.stages[index].id.clone();
        self.progress.levels.entry(id).or_default().solution = Some(solution);
        self.toolbox_titles()
            .into_iter()
            .filter(|title| !known.contains(title))
            .map(|title| format!(" {title} is now in your toolbox."))
            .collect()
    }

    pub fn reset_level(&mut self, index: usize) {
        let mut remaining = self.progress.clone();
        remaining.levels.remove(&self.stages[index].id);
        self.replace_progress(remaining);
    }

    pub fn reset_everything(&mut self) {
        self.replace_progress(Progress::default());
    }

    fn replace_progress(&mut self, progress: Progress) {
        let previous = std::mem::replace(&mut self.progress, progress);
        self.save();
        if self.save_problem.is_some() {
            self.progress = previous;
        }
    }

    fn save(&mut self) {
        self.save_problem = self.save_file.write(&self.progress).err();
    }

    fn level(&self, index: usize) -> Option<&Level> {
        self.stages.get(index)?.level.as_deref().ok()
    }

    fn passing_work(&self, index: usize) -> Option<&Work> {
        let progress = self.progress.levels.get(&self.stages.get(index)?.id)?;
        progress.solution.as_ref()
    }

    fn solution(&self, index: usize) -> Option<&Layout> {
        self.passing_work(index)?.wiring()
    }

    fn is_passed(&self, index: usize) -> bool {
        self.is_solved(index) || self.is_skipped(index)
    }

    fn index_before(&self, index: usize) -> Option<usize> {
        (0..index).rfind(|before| !self.stages[*before].is_challenge())
    }

    fn level_after(&self, index: usize) -> Option<usize> {
        let stage = self.stages.get(index)?;
        let last_covered = stage.skips.map_or(stage.position, |[_, last]| last);
        self.stages
            .iter()
            .position(|later| !later.is_challenge() && later.position > last_covered)
    }

    fn builder_of(&self, kind: PartKind) -> Option<usize> {
        let builds = |level: &Level| kind.is_built_by_player() && level.unlocks.contains(&kind);
        (0..self.stages.len()).find(|index| self.level(*index).is_some_and(builds))
    }

    fn unlocked_before(&self, end: usize) -> Vec<PartKind> {
        without_repeats(
            (0..end)
                .filter(|index| self.is_passed(*index))
                .filter_map(|index| self.level(index))
                .flat_map(|level| level.unlocks.iter().copied()),
        )
    }

    fn report_lost_dials(&mut self, lost: &[LostDials]) {
        if lost.is_empty() || self.save_file.is_left_alone() {
            return;
        }
        let label = |dials: &LostDials| {
            let stage = self.stages.iter().find(|stage| stage.id == dials.level);
            stage.map_or_else(|| dials.level.clone(), Stage::label)
        };
        let labels: BTreeSet<String> = lost.iter().map(label).collect();
        let labels = labels.into_iter().collect::<Vec<_>>().join(", ");
        self.notice = Some(self.save_file.set_dials_aside(&labels, lost));
    }

    fn clear_what_no_longer_fits(&mut self) {
        let mut cleared = Vec::new();
        for stage in &self.stages {
            let (Ok(level), Some(progress)) = (&stage.level, self.progress.levels.get(&stage.id))
            else {
                continue;
            };
            let fits = [Some(&progress.board), progress.solution.as_ref()]
                .into_iter()
                .flatten()
                .all(|work| fits(level, work));
            let has_sound_error = progress
                .best_error
                .is_none_or(|error| error.is_finite() && error >= 0.0);
            if !(fits && has_sound_error) {
                self.progress.levels.remove(&stage.id);
                cleared.push(stage.label());
            }
        }
        if self.save_file.is_left_alone() {
            return;
        }
        if !cleared.is_empty() {
            let cleared = self.save_file.set_aside(&format!(
                "Your saved work no longer fits these levels, so they start over: {}.",
                cleared.join(", ")
            ));
            let earlier = self.notice.take().map(|notice| format!("{notice} "));
            self.notice = Some(earlier.unwrap_or_default() + &cleared);
        }
        if self.notice.is_some() {
            self.save();
        }
    }
}

fn fits(level: &Level, work: &Work) -> bool {
    match work {
        Work::Wiring(layout) => level.has_board() && layout.restore(level.empty_board()).is_some(),
        Work::Loop(order) => level.training_loop.is_some() && order.restore().is_some(),
        Work::Code(_) => level.has_code(),
    }
}

fn without_repeats(parts: impl IntoIterator<Item = PartKind>) -> Vec<PartKind> {
    let mut kept = Vec::new();
    for part in parts {
        if !kept.contains(&part) {
            kept.push(part);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::*;
    use crate::board::{NodeId, Signal, Socket};
    use crate::speaking::{Occasion, Said, Speech};
    use crate::value::Shape;

    const LEVEL: &str = include_str!("../../../game/levels/2-04.toml");
    const FIRST: usize = 0;
    const SECOND: usize = 1;
    const THIRD: usize = 2;

    struct Player {
        folder: TempDir,
        campaign: Campaign,
    }

    fn open_in(folder: &TempDir) -> Campaign {
        let unlocks = |part| LEVEL.replace("\"multiply_backward\"", &format!("\"{part}\""));
        let nothing = LEVEL.replace("\"multiply_backward\"", "");
        let only_add = nothing.replace("\"multiply\", \"add\"", "\"add\"");
        let files = [
            ("1-10.toml", nothing),
            ("1-02.toml", only_add),
            ("1-01.toml", unlocks("multiply")),
        ];
        Campaign::open(
            folder.path().join("saves/progress.toml"),
            files.iter().map(|(name, text)| (*name, text.as_str())),
        )
    }

    fn values(board: &Board) -> Vec<Option<f64>> {
        let inputs = board
            .inputs()
            .zip([3.0, 5.0, 2.0].map(Value::Number))
            .collect();
        let values = board.evaluate(&inputs);
        board
            .outputs()
            .map(|output| values.get(&output.into())?.single())
            .collect()
    }

    impl Player {
        fn new() -> Self {
            let folder = TempDir::new().unwrap();
            let campaign = open_in(&folder);
            Self { folder, campaign }
        }

        fn restart(&mut self) {
            let elsewhere = self.folder.path().join("elsewhere/progress.toml");
            drop(std::mem::replace(
                &mut self.campaign,
                Campaign::open(elsewhere, []),
            ));
            self.campaign = open_in(&self.folder);
        }

        fn save_text(&self) -> String {
            fs::read_to_string(self.folder.path().join("saves/progress.toml")).unwrap()
        }

        fn overwrite_save(&self, text: impl AsRef<[u8]>) {
            fs::create_dir_all(self.folder.path().join("saves")).unwrap();
            fs::write(self.folder.path().join("saves/progress.toml"), text).unwrap();
        }

        fn kept_aside(&self, number: usize) -> String {
            let name = format!("saves/progress.damaged-{number}.toml");
            fs::read_to_string(self.folder.path().join(name)).unwrap()
        }

        fn solved_board(&self) -> Board {
            let level = self.campaign.level(FIRST).unwrap();
            let mut board = level.empty_board();
            let spare = board.add_part(PartKind::Add);
            let inputs: Vec<NodeId> = board.inputs().collect();
            let outputs: Vec<NodeId> = board.outputs().collect();
            for (value, output) in [(inputs[1], outputs[0]), (inputs[0], outputs[1])] {
                let part = board.add_part(PartKind::Multiply);
                for (slot, source) in [value, inputs[2]].into_iter().enumerate() {
                    board.connect(source, Socket { node: part, slot }).unwrap();
                }
                let socket = Socket {
                    node: output,
                    slot: 0,
                };
                board.connect(part, socket).unwrap();
            }
            board.remove_part(spare);
            board
        }

        fn solve(&mut self, index: usize) -> Report {
            let board = self.solved_board();
            let places = [(120.5, 56.0), (300.0, 180.25)];
            let report = self.campaign.test(index, &board, &places).unwrap();
            assert_eq!(self.campaign.save_problem, None);
            assert_eq!(report.missed, []);
            report
        }
    }

    #[test]
    fn levels_are_in_curriculum_order_whatever_order_the_files_come_in() {
        let labels: Vec<String> = Player::new()
            .campaign
            .stages
            .iter()
            .map(Stage::label)
            .collect();
        assert_eq!(labels, ["1.1", "1.2", "1.10"]);
    }

    #[test]
    fn solving_a_level_opens_only_the_next_and_adds_its_part_to_the_toolbox() {
        let mut player = Player::new();
        assert!(player.campaign.is_open(FIRST));
        assert!(!player.campaign.is_open(SECOND));
        assert_eq!(player.campaign.parts_for(SECOND), [PartKind::Add]);

        let report = player.solve(FIRST);
        assert!(
            report
                .message
                .ends_with("Multiply × is now in your toolbox.")
        );
        assert!(player.campaign.is_open(SECOND));
        assert!(!player.campaign.is_open(THIRD));
        assert_eq!(player.campaign.toolbox(), [PartKind::Multiply]);
        assert_eq!(
            player.campaign.parts_for(SECOND),
            [PartKind::Add, PartKind::Multiply]
        );

        assert!(!player.solve(FIRST).message.contains("toolbox"));
    }

    #[test]
    fn a_failed_test_opens_nothing() {
        let mut player = Player::new();
        let board = player.campaign.board(FIRST).0;
        let report = player.campaign.test(FIRST, &board, &[]).unwrap();
        assert!(!report.missed.is_empty());
        assert!(!player.campaign.is_solved(FIRST));
    }

    #[test]
    fn progress_wiring_and_places_survive_a_restart() {
        let mut player = Player::new();
        player.solve(FIRST);
        let mut unfinished = player.campaign.board(SECOND).0;
        unfinished.add_part(PartKind::Add);
        player
            .campaign
            .keep_board(SECOND, &unfinished, &[(40.0, 50.0)]);

        player.restart();
        assert_eq!(player.campaign.notice, None);
        assert!(player.campaign.is_solved(FIRST));
        let (board, places) = player.campaign.board(FIRST);
        assert_eq!(values(&board), [Some(10.0), Some(6.0)]);
        assert_eq!(places, [(120.5, 56.0), (300.0, 180.25)]);
        let (board, places) = player.campaign.board(SECOND);
        assert_eq!(board.part_count(), 1);
        assert_eq!(places, [(40.0, 50.0)]);
    }

    fn open_the_game(folder: &TempDir) -> Campaign {
        let files = level_files_in_the_game();
        let texts = files
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()));
        Campaign::open(folder.path().join("progress.toml"), texts)
    }

    fn index_of(campaign: &Campaign, id: &str) -> usize {
        let mut stages = campaign.stages.iter();
        stages.position(|stage| stage.id == id).unwrap()
    }

    #[test]
    fn a_save_from_before_parts_had_several_outputs_opens_with_nothing_cleared() {
        let folder = TempDir::new().unwrap();
        let old_save = include_str!("../fixtures/save-before-several-outputs.toml");
        fs::write(folder.path().join("progress.toml"), old_save).unwrap();
        let mut campaign = open_the_game(&folder);
        assert_eq!(campaign.notice, None);
        assert_eq!(
            campaign.toolbox(),
            [PartKind::Error, PartKind::MultiplyBackward]
        );
        for (id, parts, wires) in [("1-03", 4, 7), ("2-04", 2, 6)] {
            let index = index_of(&campaign, id);
            assert!(campaign.is_solved(index));
            let (board, places) = campaign.board(index);
            assert_eq!((board.part_count(), board.wires().count()), (parts, wires));
            assert_eq!(places.len(), parts);
            assert_eq!(campaign.level(index).unwrap().test(&board).missed, []);
            campaign.keep_board(index, &board, &places);
        }
        let saved = fs::read_to_string(folder.path().join("progress.toml")).unwrap();
        assert_eq!(saved, old_save);
    }

    #[test]
    fn wires_from_a_second_output_survive_a_restart() {
        let mut player = Player::new();
        let mut board = player.campaign.board(FIRST).0;
        let inputs: Vec<NodeId> = board.inputs().collect();
        let outputs: Vec<NodeId> = board.outputs().collect();
        let node = board.add_part(PartKind::MultiplyBackward);
        for (slot, source) in inputs.into_iter().enumerate() {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        for (slot, output) in outputs.into_iter().enumerate() {
            let socket = Socket {
                node: output,
                slot: 0,
            };
            board.connect(Outlet { node, slot }, socket).unwrap();
        }
        player.campaign.keep_board(FIRST, &board, &[(40.0, 50.0)]);
        let sound = player.save_text();
        player.restart();
        assert_eq!(player.campaign.notice, None);
        assert_eq!(
            values(&player.campaign.board(FIRST).0),
            [Some(10.0), Some(6.0)]
        );

        player.overwrite_save(sound.replacen("from_output = 1", "from_output = 2", 1));
        player.restart();
        assert!(player.campaign.notice.is_some());
        assert_eq!(player.campaign.board(FIRST).0.part_count(), 0);
    }

    #[test]
    fn a_backward_part_opens_to_the_wiring_that_built_it() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_the_game(&folder);
        let index = index_of(&campaign, "2-03");
        let mut board = campaign.board(index).0;
        let blame = board.inputs().nth(2).unwrap();
        for node in board.outputs().collect::<Vec<_>>() {
            board.connect(blame, Socket { node, slot: 0 }).unwrap();
        }
        let report = campaign.test(index, &board, &[]).unwrap();
        assert!(
            report
                .message
                .ends_with("Add, backward is now in your toolbox.")
        );

        let node = board.add_part(PartKind::AddBackward);
        board.connect(blame, Socket { node, slot: 0 }).unwrap();
        let values = board.evaluate(&BTreeMap::from([(blame, Value::Number(-1.5))]));
        let inside = campaign.look_inside(&board, &values, node).unwrap();
        assert!(inside.caption.starts_with("Your wiring from 2.3,"));
        assert_eq!(
            inside.inputs,
            BTreeMap::from([(blame, Value::Number(-1.5))])
        );
        let shown = inside.board.evaluate(&inside.inputs);
        for output in inside.board.outputs() {
            assert_eq!(shown.get(&output.into()), Some(&Value::Number(-1.5)));
        }
    }

    #[test]
    fn a_backward_part_that_receives_lists_opens_to_their_first_place() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_the_game(&folder);
        let index = index_of(&campaign, "2-04");
        let mut board = campaign.board(index).0;
        let inputs: Vec<NodeId> = board.inputs().collect();
        let outputs: Vec<NodeId> = board.outputs().collect();
        let one = board.add_part(PartKind::Dial);
        board.turn_dial(one, 0, 1.0);
        for (source, output) in [(inputs[1], outputs[0]), (inputs[0], outputs[1])] {
            let [product, unchanged] = [(); 2].map(|()| board.add_part(PartKind::Multiply));
            for (source, node, slot) in [
                (source, product, 0),
                (inputs[2], product, 1),
                (product, unchanged, 0),
                (one, unchanged, 1),
                (unchanged, output, 0),
            ] {
                board.connect(source, Socket { node, slot }).unwrap();
            }
        }
        assert_eq!(campaign.test(index, &board, &[]).unwrap().missed, []);

        let mut later = Board::default();
        let lists = [[4.0, 10.0], [1.5, 0.5], [2.0, 3.0]].map(|list| Value::List(list.to_vec()));
        let node = later.add_part(PartKind::MultiplyBackward);
        let mut arriving = BTreeMap::new();
        for (slot, list) in lists.into_iter().enumerate() {
            let input = later.add_input(Signal::Forward, list.shape());
            later.connect(input, Socket { node, slot }).unwrap();
            arriving.insert(input, list);
        }
        let values = later.evaluate(&arriving);
        let inside = campaign.look_inside(&later, &values, node).unwrap();
        assert_eq!(
            inside.caption,
            "Your wiring from 2.4, used once for each place in the lists. This is the first place."
        );
        let shown = inside.board.evaluate(&inside.inputs);
        let ends: Vec<Value> = outputs
            .into_iter()
            .map(|output| shown[&output.into()].clone())
            .collect();
        assert_eq!(ends, [3.0, 8.0].map(Value::Number));
        for (slot, end) in ends.into_iter().enumerate() {
            assert_eq!(values[&Outlet { node, slot }].first_place(), end);
        }
    }

    #[test]
    fn the_backward_side_of_a_neuron_opens_to_case_1_of_the_chain() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_the_game(&folder);
        let index = index_of(&campaign, "2-06");
        let mut board = campaign.board(index).0;
        let inputs: Vec<NodeId> = board.inputs().collect();
        let outputs: Vec<NodeId> = board.outputs().collect();
        let [first, total, products] = [
            PartKind::ErrorBackward,
            PartKind::TotalBackward,
            PartKind::Multiply,
        ]
        .map(|kind| board.add_part(kind));
        for (source, node, slot) in [
            (inputs[2], first, 0),
            (inputs[3], first, 1),
            (first, total, 0),
            (inputs[0], products, 0),
            (total, products, 1),
            (products, outputs[0], 0),
            (first, outputs[1], 0),
        ] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let report = campaign.test(index, &board, &[]).unwrap();
        assert!(report.message.ends_with(
            "Total, backward is now in your toolbox. Neuron, backward is now in your toolbox."
        ));

        let node = board.add_part(PartKind::NeuronBackward);
        let inside = campaign
            .look_inside(&board, &BTreeMap::new(), node)
            .unwrap();
        assert_eq!(
            inside.caption,
            "Your wiring from 2.6, with the numbers from its case 1."
        );
        let shown = inside.board.evaluate(&inside.inputs);
        assert_eq!(
            shown[&outputs[0].into()],
            Value::List(vec![8.0, 20.0, 10.0])
        );
        let supplied = board.add_part(PartKind::TotalBackward);
        let refusal = campaign.look_inside(&board, &BTreeMap::new(), supplied);
        assert!(refusal.err().unwrap().contains("no wiring"));
    }

    #[test]
    fn dial_settings_survive_a_restart() {
        let mut player = Player::new();
        let mut board = player.campaign.board(FIRST).0;
        let dial = board.add_part(PartKind::Dial);
        board.turn_dial(dial, 0, -2.75);
        player.campaign.keep_board(FIRST, &board, &[(40.0, 50.0)]);
        let sound = player.save_text();
        player.restart();
        let (board, _) = player.campaign.board(FIRST);
        let (dial, _) = board.parts().next().unwrap();
        assert_eq!(board.dial_settings(dial), [-2.75]);

        for broken in ["setting = nan", "setting = [1.0, 2.0]", ""] {
            player.overwrite_save(sound.replacen("setting = -2.75", broken, 1));
            player.restart();
            assert!(player.campaign.notice.is_some());
            assert_eq!(player.campaign.board(FIRST).0.part_count(), 0);
        }
    }

    #[test]
    fn a_part_with_several_dials_survives_a_restart() {
        let mut player = Player::new();
        let mut board = player.campaign.board(FIRST).0;
        let part = board.add_part(PartKind::SeveralDials);
        for (dial, setting) in [1.5, 0.0, -0.4].into_iter().enumerate() {
            board.turn_dial(part, dial, setting);
        }
        player.campaign.keep_board(FIRST, &board, &[(40.0, 50.0)]);
        player.restart();
        assert_eq!(player.campaign.notice, None);
        let (board, _) = player.campaign.board(FIRST);
        let (part, _) = board.parts().next().unwrap();
        assert_eq!(board.dial_settings(part), [1.5, 0.0, -0.4]);
    }

    struct Reuse {
        _folder: TempDir,
        campaign: Campaign,
    }

    const HOW_WRONG: usize = 0;
    const PILE: usize = 1;

    impl Reuse {
        fn new() -> Self {
            let folder = TempDir::new().unwrap();
            let files = [
                ("1-03.toml", include_str!("../../../game/levels/1-03.toml")),
                ("1-04.toml", include_str!("../../../game/levels/1-04.toml")),
                ("1-05.toml", include_str!("../../../game/levels/1-05.toml")),
            ];
            let campaign = Campaign::open(folder.path().join("progress.toml"), files);
            Self {
                _folder: folder,
                campaign,
            }
        }

        fn solve_error(&mut self) -> Board {
            let mut board = self.campaign.board(HOW_WRONG).0;
            let inputs: Vec<NodeId> = board.inputs().collect();
            let output = board.outputs().next().unwrap();
            let dial = board.add_part(PartKind::Dial);
            board.turn_dial(dial, 0, -1.0);
            let [opposite, square] = [(); 2].map(|()| board.add_part(PartKind::Multiply));
            let gap = board.add_part(PartKind::Add);
            for (source, node, slot) in [
                (inputs[1], opposite, 0),
                (dial, opposite, 1),
                (inputs[0], gap, 0),
                (opposite, gap, 1),
                (gap, square, 0),
                (gap, square, 1),
                (square, output, 0),
            ] {
                board.connect(source, Socket { node, slot }).unwrap();
            }
            let report = self.campaign.test(HOW_WRONG, &board, &[]).unwrap();
            assert!(report.message.ends_with("Error is now in your toolbox."));
            board
        }

        fn look_inside(&self, kind: PartKind, numbers: &[f64]) -> Result<Inside, String> {
            let mut board = self.campaign.board(PILE).0;
            let part = board.add_part(kind);
            let numbers = numbers.iter().copied().map(Value::Number);
            let inputs: BTreeMap<NodeId, Value> = board.inputs().zip(numbers).collect();
            for (slot, source) in inputs.keys().enumerate() {
                board.connect(*source, Socket { node: part, slot }).unwrap();
            }
            let values = board.evaluate(&inputs);
            self.campaign.look_inside(&board, &values, part)
        }
    }

    #[test]
    fn a_reused_part_opens_to_the_players_last_passing_wiring_with_live_numbers() {
        let mut reuse = Reuse::new();
        let solved = reuse.solve_error();
        assert_eq!(reuse.campaign.parts_for(PILE), [PartKind::Error]);
        let empty = reuse.campaign.level(HOW_WRONG).unwrap().empty_board();
        reuse.campaign.keep_board(HOW_WRONG, &empty, &[]);

        let inside = reuse.look_inside(PartKind::Error, &[2.0, 7.0]).unwrap();
        assert!(inside.caption.starts_with("Your wiring from 1.3,"));
        let kinds = |board: &Board| board.parts().map(|(_, kind)| kind).collect::<Vec<_>>();
        assert_eq!(kinds(&inside.board), kinds(&solved));
        let output = inside.board.outputs().next().unwrap();
        let values = inside.board.evaluate(&inside.inputs);
        assert_eq!(values.get(&output.into()), Some(&Value::Number(25.0)));

        let half_wired = reuse.look_inside(PartKind::Error, &[2.0]).unwrap();
        let values = half_wired.board.evaluate(&half_wired.inputs);
        assert_eq!(values.get(&output.into()), None);
    }

    #[test]
    fn a_neuron_opens_with_its_own_dials_reaching_the_wiring() {
        let folder = TempDir::new().unwrap();
        let files = [("1-06.toml", include_str!("../../../game/levels/1-06.toml"))];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let mut board = campaign.board(0).0;
        let inputs: Vec<NodeId> = board.inputs().collect();
        let outputs: Vec<NodeId> = board.outputs().collect();
        let products = board.add_part(PartKind::Multiply);
        let total = board.add_part(PartKind::Total);
        let sum = board.add_part(PartKind::Add);
        for (source, node, slot) in [
            (inputs[0], products, 0),
            (inputs[1], products, 1),
            (products, total, 0),
            (total, sum, 0),
            (inputs[2], sum, 1),
            (total, outputs[0], 0),
            (sum, outputs[1], 0),
        ] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let report = campaign.test(0, &board, &[]).unwrap();
        assert!(report.message.ends_with(
            "Total is now in your toolbox. Dot is now in your toolbox. Neuron is now in your toolbox."
        ));

        let mut later = campaign.board(0).0;
        let neuron = later.add_part(PartKind::Neuron);
        let dot = later.add_part(PartKind::Dot);
        for (source, node, slot) in [
            (inputs[0], neuron, 0),
            (inputs[0], dot, 0),
            (inputs[0], dot, 1),
        ] {
            later.connect(source, Socket { node, slot }).unwrap();
        }
        for (dial, setting) in [2.0, 0.0, -1.0, 4.0].into_iter().enumerate() {
            later.turn_dial(neuron, dial, setting);
        }
        let clues = BTreeMap::from([(inputs[0], Value::List(vec![3.0, 5.0, 1.0]))]);
        let values = later.evaluate(&clues);
        let results = |part| {
            let inside = campaign.look_inside(&later, &values, part).unwrap();
            let shown = inside.board.evaluate(&inside.inputs);
            let numbers = outputs
                .iter()
                .map(|output| shown.get(&(*output).into()).cloned());
            (inside.caption, numbers.collect::<Vec<_>>())
        };
        let (caption, numbers) = results(neuron);
        assert!(caption.ends_with("It ends at “neuron”."));
        assert_eq!(
            numbers,
            [Some(Value::Number(5.0)), Some(Value::Number(9.0))]
        );
        assert_eq!(numbers[1], values.get(&neuron.into()).cloned());
        let (caption, numbers) = results(dot);
        assert!(caption.ends_with("It ends at “dot”."));
        assert_eq!(numbers, [Some(Value::Number(35.0)), None]);
    }

    #[test]
    fn the_best_error_reached_survives_worse_boards_and_a_restart() {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("progress.toml");
        let files = [("1-07.toml", include_str!("../../../game/levels/1-07.toml"))];
        let mut campaign = Campaign::open(path.clone(), files);
        let mut board = campaign.board(0).0;
        campaign.keep_board(0, &board, &[]);
        assert_eq!(campaign.best_error(0), None);

        let node = board.add_part(PartKind::Neuron);
        let clues = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        board.connect(clues, Socket { node, slot: 0 }).unwrap();
        let guess = Socket {
            node: output,
            slot: 0,
        };
        board.connect(node, guess).unwrap();
        let settings = [1.7, -0.3, -0.6, 6.2];
        for (dial, setting) in settings.into_iter().enumerate() {
            board.turn_dial(node, dial, setting);
        }
        assert!(campaign.test(0, &board, &[]).unwrap().missed.is_empty());
        let best = campaign.best_error(0).unwrap();
        assert!(best < 1.0);

        board.turn_dial(node, 3, 9.0);
        campaign.keep_board(0, &board, &[]);
        assert_eq!(campaign.best_error(0), Some(best));
        assert_eq!(campaign.solved_dials(0), settings);

        drop(campaign);
        let mut campaign = Campaign::open(path.clone(), files);
        assert_eq!(campaign.notice, None);
        assert_eq!(campaign.best_error(0), Some(best));
        campaign.reset_level(0);
        assert_eq!(campaign.best_error(0), None);
        campaign.keep_board(0, &board, &[]);
        drop(campaign);

        let saved = fs::read_to_string(&path).unwrap();
        let line = saved
            .lines()
            .find(|line| line.starts_with("best_error"))
            .unwrap();
        for broken in ["best_error = nan", "best_error = -1.0"] {
            fs::write(&path, saved.replace(line, broken)).unwrap();
            let campaign = Campaign::open(path.clone(), files);
            assert!(campaign.notice.is_some());
            assert_eq!(campaign.best_error(0), None);
        }
    }

    #[test]
    fn a_part_without_a_solution_says_which_level_to_solve() {
        let mut reuse = Reuse::new();
        reuse.solve_error();
        reuse.campaign.reset_level(HOW_WRONG);
        let refusal = |kind| reuse.look_inside(kind, &[]).err().unwrap();
        assert!(refusal(PartKind::Error).starts_with("Solve 1.3 again"));
        assert!(refusal(PartKind::SeveralDials).starts_with("Solve 1.5 again"));
        assert!(refusal(PartKind::Add).contains("no wiring"));
    }

    #[test]
    fn changing_a_solved_board_keeps_the_level_solved_and_its_last_solution() {
        let mut player = Player::new();
        player.solve(FIRST);
        let solution = player.campaign.solution(FIRST).cloned();
        let empty = player.campaign.stages[FIRST]
            .level
            .as_ref()
            .unwrap()
            .empty_board();
        player.campaign.keep_board(FIRST, &empty, &[]);
        assert!(
            !player
                .campaign
                .test(FIRST, &empty, &[])
                .unwrap()
                .missed
                .is_empty()
        );

        player.restart();
        assert_eq!(player.campaign.board(FIRST).0.part_count(), 0);
        assert!(player.campaign.is_open(SECOND));
        assert_eq!(player.campaign.solution(FIRST).cloned(), solution);
    }

    #[test]
    fn a_damaged_save_is_kept_aside_and_reported_once() {
        let mut player = Player::new();
        player.solve(FIRST);
        let sound = player.save_text();
        let half = &sound[..sound.len() / 2];
        let later_version = sound.replace("version = 1", "version = 2");
        for (index, damaged) in ["", half, "version = 1\n", &later_version]
            .into_iter()
            .enumerate()
        {
            player.overwrite_save(damaged);
            player.restart();
            let notice = player.campaign.notice.clone().unwrap();
            assert!(notice.contains("damaged"), "{notice}");
            assert!(notice.contains(&format!("progress.damaged-{}.toml", index + 1)));
            assert_eq!(player.kept_aside(index + 1), damaged);
            assert!(!player.campaign.is_solved(FIRST));
            player.restart();
            assert_eq!(player.campaign.notice, None);
        }
        player.overwrite_save([0xff, 0xfe, 0x00]);
        player.restart();
        assert!(player.campaign.notice.is_some());
    }

    #[test]
    fn work_that_cannot_be_put_back_on_its_level_is_cleared_and_kept_aside() {
        let breakages = [
            ("input = 1\n", "input = 9\n"),
            ("output = 0\n", "output = 7\n"),
            ("slot = 1", "slot = 5"),
            ("kind = \"multiply\"", "kind = \"juggle\""),
            ("120.5", "nan"),
        ];
        for (sound, broken) in breakages {
            let mut player = Player::new();
            player.solve(FIRST);
            player.solve(SECOND);
            let text = player.save_text();
            assert!(text.contains(sound), "{sound} is not in:\n{text}");
            let damaged = text.replacen(sound, broken, 1);
            player.overwrite_save(&damaged);
            player.restart();
            let notice = player.campaign.notice.clone().unwrap();
            assert!(notice.contains("start over: 1.1."), "{notice}");
            assert_eq!(player.kept_aside(1), damaged);
            assert!(!player.campaign.is_solved(FIRST));
            assert!(player.campaign.is_solved(SECOND));
        }
    }

    #[test]
    fn a_save_that_cannot_be_opened_is_reported_and_left_alone() {
        let folder = TempDir::new().unwrap();
        let blocked = folder.path().join("saves/progress.toml");
        fs::create_dir_all(&blocked).unwrap();
        let mut campaign = open_in(&folder);
        let notice = campaign.notice.clone().unwrap();
        assert!(
            notice.contains("nothing you do now will be saved"),
            "{notice}"
        );
        campaign.reset_everything();
        assert_eq!(campaign.save_problem, None);
        assert!(blocked.is_dir());
    }

    #[test]
    fn a_failed_save_is_reported_until_one_works_and_never_harms_the_last_one() {
        let mut player = Player::new();
        player.solve(FIRST);
        let sound = player.save_text();
        let obstacle = player.folder.path().join("saves/progress.unfinished");
        fs::create_dir(&obstacle).unwrap();
        let board = player.solved_board();

        player.campaign.keep_board(SECOND, &board, &[]);
        let problem = player.campaign.save_problem.clone().unwrap();
        assert!(problem.starts_with("Your progress could not be saved"));
        let empty = player.campaign.board(THIRD).0;
        player.campaign.test(THIRD, &empty, &[]).unwrap();
        assert_eq!(player.campaign.save_problem, Some(problem));
        assert_eq!(player.save_text(), sound);

        fs::remove_dir(&obstacle).unwrap();
        player.campaign.keep_board(SECOND, &board, &[]);
        assert_eq!(player.campaign.save_problem, None);
        assert_ne!(player.save_text(), sound);
    }

    #[test]
    fn a_reset_that_cannot_be_saved_changes_nothing() {
        let mut player = Player::new();
        player.solve(FIRST);
        let obstacle = player.folder.path().join("saves/progress.unfinished");
        fs::create_dir(&obstacle).unwrap();
        player.campaign.reset_level(FIRST);
        assert!(player.campaign.save_problem.is_some());
        assert!(player.campaign.is_solved(FIRST));
        player.campaign.reset_everything();
        assert!(player.campaign.is_solved(FIRST));
    }

    #[cfg(unix)]
    #[test]
    fn a_damaged_save_that_cannot_be_copied_is_never_overwritten() {
        let mut player = Player::new();
        player.overwrite_save("damaged");
        let saves = player.folder.path().join("saves");
        let original = fs::metadata(&saves).unwrap().permissions();
        let mut read_only = original.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&saves, read_only).unwrap();
        player.restart();
        fs::set_permissions(&saves, original).unwrap();

        let notice = player.campaign.notice.clone().unwrap();
        assert!(
            notice.contains("nothing you do now will be saved"),
            "{notice}"
        );
        player.solve(FIRST);
        assert_eq!(player.save_text(), "damaged");
    }

    #[test]
    fn a_second_open_game_cannot_overwrite_the_first() {
        let mut player = Player::new();
        let mut second = open_in(&player.folder);
        let notice = second.notice.clone().unwrap();
        assert!(notice.contains("already open"), "{notice}");
        player.solve(FIRST);
        let empty = second.board(FIRST).0;
        second.keep_board(FIRST, &empty, &[]);
        second.reset_everything();
        drop(second);
        player.restart();
        assert_eq!(player.campaign.notice, None);
        assert!(player.campaign.is_solved(FIRST));
    }

    #[test]
    fn resetting_one_level_leaves_the_others_as_they_were() {
        let mut player = Player::new();
        player.solve(FIRST);
        player.solve(SECOND);
        player.campaign.reset_level(FIRST);
        player.restart();
        assert!(!player.campaign.is_solved(FIRST));
        assert_eq!(player.campaign.board(FIRST).0.part_count(), 0);
        assert_eq!(player.campaign.toolbox(), []);
        assert!(player.campaign.is_open(SECOND));
        assert_eq!(player.campaign.board(SECOND).0.part_count(), 2);
    }

    #[test]
    fn resetting_everything_starts_over() {
        let mut player = Player::new();
        player.solve(FIRST);
        player.solve(SECOND);
        player.campaign.reset_everything();
        player.restart();
        assert!(!player.campaign.is_open(SECOND));
        assert_eq!(player.campaign.board(FIRST).0.part_count(), 0);
        assert_eq!(player.campaign.notice, None);
    }

    const LOOP: usize = 0;
    const WORKING_LOOP: [LoopStep; 4] = [
        LoopStep::Clear,
        LoopStep::Guess,
        LoopStep::Blame,
        LoopStep::Turn,
    ];

    fn open_with_loop(folder: &TempDir) -> Campaign {
        let files = [
            ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
            ("2-09.toml", LEVEL),
        ];
        Campaign::open(folder.path().join("progress.toml"), files)
    }

    #[test]
    fn a_working_loop_becomes_the_trainer_and_survives_a_restart() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_loop(&folder);
        assert_eq!(campaign.loop_steps(LOOP), []);
        assert!(campaign.test(LOOP, &Board::default(), &[]).is_none());

        let failed = campaign.run_loop(LOOP, &WORKING_LOOP[1..]).unwrap();
        assert!(!failed.is_solved);
        assert!(!campaign.is_open(LOOP + 1));
        let run = campaign.run_loop(LOOP, &WORKING_LOOP).unwrap();
        assert!(
            run.message.ends_with(" Trainer is now in your toolbox."),
            "{}",
            run.message
        );
        let again = campaign.run_loop(LOOP, &WORKING_LOOP).unwrap();
        assert!(!again.message.contains("toolbox"), "{}", again.message);
        campaign.keep_loop(LOOP, &WORKING_LOOP[..2]);

        drop(campaign);
        let mut campaign = open_with_loop(&folder);
        assert_eq!(campaign.notice, None);
        assert_eq!(campaign.loop_steps(LOOP), WORKING_LOOP[..2]);
        assert_eq!(campaign.trainer(), Some(WORKING_LOOP.to_vec()));
        assert_eq!(campaign.toolbox_titles(), ["Trainer"]);
        assert!(campaign.is_open(LOOP + 1));
        assert!(!campaign.parts_for(LOOP + 1).is_empty());

        campaign.reset_level(LOOP);
        assert_eq!(campaign.loop_steps(LOOP), []);
        assert_eq!(campaign.trainer(), None);
        assert!(!campaign.is_open(LOOP + 1));
    }

    #[test]
    fn a_saved_loop_that_does_not_fit_its_level_is_cleared_and_kept_aside() {
        let work = |id: &str, board: &str| {
            format!("version = 1\n\n[levels.{id}.board]\n{board}\n# end of save\n")
        };
        for (id, board) in [
            ("2-08", "steps = [\"guess\", \"guess\"]"),
            ("2-08", "steps = [\"rest\"]"),
            ("2-08", "parts = []\nwires = []"),
            ("2-09", "steps = [\"guess\"]"),
        ] {
            let folder = TempDir::new().unwrap();
            fs::write(folder.path().join("progress.toml"), work(id, board)).unwrap();
            let campaign = open_with_loop(&folder);
            let notice = campaign.notice.clone().unwrap_or_default();
            assert!(notice.contains("no longer fits"), "{board}: {notice}");
            assert_eq!(campaign.loop_steps(LOOP), []);
        }
    }

    const PICKING: usize = 0;
    const RIGHT_PICKER: &str = "def pick(chances, roll):
    for letter in range(27):
        roll -= chances[letter]
        if roll < 0:
            return letter
";

    fn open_with_picking(folder: &TempDir) -> Campaign {
        let files = [
            ("3-03.toml", include_str!("../../../game/levels/3-03.toml")),
            ("3-04.toml", LEVEL),
        ];
        Campaign::open(folder.path().join("progress.toml"), files)
    }

    fn pick(campaign: &mut Campaign, code: &str) -> CodeReport {
        let mut trial = campaign.begin_code_trial(PICKING, code).unwrap();
        while !trial.is_over() {
            trial.advance();
        }
        campaign.end_code_trial(PICKING, &trial)
    }

    #[test]
    fn a_right_picker_joins_the_toolbox_and_code_survives_a_restart() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_picking(&folder);
        let starter = campaign.code(PICKING).unwrap().to_owned();
        assert!(starter.starts_with("def pick(chances, roll):\n"));
        assert!(campaign.test(PICKING, &Board::default(), &[]).is_none());
        assert!(!pick(&mut campaign, &starter).is_solved);
        assert!(!campaign.is_open(PICKING + 1));

        let report = pick(&mut campaign, RIGHT_PICKER);
        let news = " Picker is now in your toolbox.";
        assert!(report.message.ends_with(news), "{}", report.message);
        assert!(
            !pick(&mut campaign, RIGHT_PICKER)
                .message
                .contains("toolbox")
        );
        let unfinished = "def pick(\n\t“half” a \"\"\"thought\\";
        campaign.keep_code(PICKING, unfinished).unwrap();
        let too_long = campaign.keep_code(PICKING, &"#".repeat(20_001));
        assert_eq!(
            too_long.unwrap_err(),
            "Your last changes are not saved. The code has 20,001 characters, and the most is \
             20,000."
        );

        drop(campaign);
        let mut campaign = open_with_picking(&folder);
        assert_eq!(campaign.notice, None);
        assert_eq!(campaign.code(PICKING), Some(unfinished));
        assert_eq!(campaign.picker(), Some(RIGHT_PICKER));
        assert_eq!(campaign.toolbox_titles(), ["Picker"]);
        assert!(campaign.is_open(PICKING + 1));

        campaign.reset_level(PICKING);
        assert_eq!(campaign.code(PICKING), Some(starter.as_str()));
        assert_eq!(campaign.picker(), None);
        assert!(!campaign.is_open(PICKING + 1));
    }

    const SPEAKING: usize = 3;
    const RIGHT_LOOP: &str = "\
def make_name():
    last = [0, 0, 0]
    name = []
    while True:
        letter = pick(guess(last), roll())
        if letter == 0:
            return name
        name.append(letter)
        last = [last[1], last[2], letter]
";

    fn open_with_speaking(folder: &TempDir) -> Campaign {
        let names = include_str!("../../../game/levels/3-10.toml");
        let easy = names.replace("error_limit = 2.05", EASY_LIMIT);
        let files = [
            ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
            ("3-10.toml", easy.as_str()),
            ("3-11.toml", include_str!("../../../game/levels/3-03.toml")),
            ("3-12.toml", include_str!("../../../game/levels/3-12.toml")),
        ];
        Campaign::open(folder.path().join("progress.toml"), files)
    }

    fn run_code(campaign: &mut Campaign, index: usize, code: &str) -> CodeReport {
        let mut trial = campaign.begin_code_trial(index, code).unwrap();
        while !trial.is_over() {
            trial.advance();
        }
        campaign.end_code_trial(index, &trial)
    }

    fn names_said(campaign: &Campaign, occasion: Occasion) -> Vec<Said> {
        let voice = Rc::new(
            campaign
                .voice()
                .unwrap_or_else(|refusal| panic!("{refusal}")),
        );
        let mut speech = Speech::begin(voice, campaign.temperature(SPEAKING), 1, occasion);
        while !speech.is_over() {
            speech.advance();
        }
        assert_eq!(speech.trouble(), None);
        speech.said().to_vec()
    }

    #[test]
    fn babbage_speaks_with_the_players_model_picker_and_loop() {
        const PICKING: usize = 2;
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_speaking(&folder);
        let refusal = |campaign: &Campaign| {
            let attempt = campaign.begin_code_trial(SPEAKING, RIGHT_LOOP);
            attempt.err().unwrap()
        };
        assert_eq!(
            refusal(&campaign),
            "Babbage speaks with your Picker. Solve 3.11 again to get it back."
        );
        assert!(run_code(&mut campaign, PICKING, RIGHT_PICKER).is_solved);
        assert_eq!(
            refusal(&campaign),
            "Babbage speaks with your Name model. Solve 3.10 again to get it back."
        );
        let trained = solve_names(&mut campaign);
        let starter = campaign.code(SPEAKING).unwrap().to_owned();
        assert!(!run_code(&mut campaign, SPEAKING, &starter).is_solved);
        assert_eq!(
            campaign.voice().err().unwrap(),
            "Babbage speaks with your loop. Solve 3.12 again to get it back."
        );

        let report = run_code(&mut campaign, SPEAKING, RIGHT_LOOP);
        assert!(
            report
                .message
                .ends_with(" Babbage’s voice is now in your toolbox."),
            "{}",
            report.message
        );
        assert_eq!(campaign.solved_dials(SPEAKING), trained);
        assert_eq!(campaign.temperature(SPEAKING), 1.0);
        campaign.keep_temperature(SPEAKING, 0.7);
        campaign.keep_code(SPEAKING, "def make_name(").unwrap();
        let said = names_said(&campaign, Occasion::Finale);
        assert!(said.iter().any(|said| said.is_new));

        drop(campaign);
        let mut campaign = open_with_speaking(&folder);
        assert_eq!(campaign.notice, None);
        assert_eq!(campaign.temperature(SPEAKING), 0.7);
        assert_eq!(campaign.code(SPEAKING), Some("def make_name("));
        assert_eq!(names_said(&campaign, Occasion::Finale), said);

        campaign.reset_level(NAMES);
        assert_eq!(
            campaign.voice().err().unwrap(),
            "Babbage speaks with your Name model. Solve 3.10 again to get it back."
        );
        assert_eq!(campaign.solved_dials(SPEAKING), Vec::<f64>::new());
        campaign.reset_level(SPEAKING);
        assert_eq!(campaign.temperature(SPEAKING), 1.0);
        campaign.keep_temperature(SPEAKING, 0.7);
        assert_eq!(campaign.toolbox_titles(), ["Trainer", "Picker"]);

        drop(campaign);
        assert_eq!(open_with_speaking(&folder).notice, None);
    }

    #[test]
    fn an_unusable_temperature_in_a_save_is_ignored() {
        for kept in ["0.0", "-1.0", "2.5", "nan", "inf"] {
            let folder = TempDir::new().unwrap();
            let save = format!(
                "version = 1\n\n[levels.3-12]\ntemperature = {kept}\n\n[levels.3-12.board]\ncode = \"\"\n# end of save\n"
            );
            fs::write(folder.path().join("progress.toml"), save).unwrap();
            let campaign = open_with_speaking(&folder);
            assert_eq!(campaign.notice, None);
            assert_eq!(campaign.temperature(SPEAKING), 1.0, "{kept}");
        }
    }

    #[test]
    fn saved_work_of_another_kind_is_cleared_and_kept_aside() {
        for (id, board) in [
            ("3-03", "steps = [\"guess\"]"),
            ("3-03", "parts = []\nwires = []"),
            ("3-04", "code = \"\""),
        ] {
            let folder = TempDir::new().unwrap();
            let save = format!("version = 1\n\n[levels.{id}.board]\n{board}\n# end of save\n");
            fs::write(folder.path().join("progress.toml"), save).unwrap();
            let campaign = open_with_picking(&folder);
            let notice = campaign.notice.clone().unwrap_or_default();
            assert!(notice.contains("no longer fits"), "{board}: {notice}");
        }
    }

    const RIVAL: usize = 0;
    const TEACHER: usize = 1;
    const CONTEST: usize = 2;

    fn contest_files() -> [(&'static str, &'static str); 3] {
        [
            ("1-07.toml", include_str!("../../../game/levels/1-07.toml")),
            ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
            ("2-09.toml", include_str!("../../../game/levels/2-09.toml")),
        ]
    }

    fn open_with_contest(folder: &TempDir) -> Campaign {
        Campaign::open(folder.path().join("progress.toml"), contest_files())
    }

    fn neuron_with(campaign: &Campaign, index: usize, settings: [f64; 4]) -> Board {
        let mut board = campaign.level(index).unwrap().empty_board();
        let node = board.add_part(PartKind::Neuron);
        let clues = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        board.connect(clues, Socket { node, slot: 0 }).unwrap();
        let guess = Socket {
            node: output,
            slot: 0,
        };
        board.connect(node, guess).unwrap();
        for (dial, setting) in settings.into_iter().enumerate() {
            board.turn_dial(node, dial, setting);
        }
        board
    }

    fn train(campaign: &Campaign, board: &Board, step_size: f64, rounds: usize) -> Training {
        let settings = Settings::read(step_size, rounds).unwrap();
        let mut training = campaign.begin_training(CONTEST, board, settings).unwrap();
        while !training.is_over() {
            training.advance(1.0);
        }
        training
    }

    #[test]
    fn training_beats_the_best_dials_a_player_can_set_by_hand() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_contest(&folder);
        campaign.run_loop(TEACHER, &WORKING_LOOP).unwrap();
        let by_hand = neuron_with(&campaign, RIVAL, [1.69, -0.34, -0.65, 6.42]);
        campaign.test(RIVAL, &by_hand, &[]).unwrap();
        let target = campaign.target(CONTEST).unwrap();
        assert_eq!(Some(target.error), campaign.best_error(RIVAL));
        assert_eq!(target.name, "your best from 1.7");
        assert!(target.error < 0.2612, "{}", target.error);

        let board = neuron_with(&campaign, CONTEST, [0.0; 4]);
        assert!(campaign.test(CONTEST, &board, &[]).is_none());
        let short = train(&campaign, &board, 0.02, 1000);
        let result = campaign.end_training(CONTEST, &short, &[]).unwrap();
        assert!(!result.is_solved && !campaign.is_solved(CONTEST));
        assert!(
            result.message.contains("It was still falling"),
            "{}",
            result.message
        );

        let longer = train(&campaign, &campaign.board(CONTEST).0, 0.02, 3000);
        let result = campaign
            .end_training(CONTEST, &longer, &[(8.0, 9.0)])
            .unwrap();
        assert!(result.is_solved && campaign.is_solved(CONTEST));
        assert!(
            result
                .message
                .ends_with("your best from 1.7. You used the fewest parts possible: 1."),
            "{}",
            result.message
        );

        drop(campaign);
        let campaign = open_with_contest(&folder);
        assert_eq!(campaign.notice, None);
        assert!(campaign.is_solved(CONTEST));
        let (board, places) = campaign.board(CONTEST);
        let trained = longer.kept_board();
        for ((node, _), (kept, _)) in board.parts().zip(trained.parts()) {
            assert_eq!(board.dial_settings(node), trained.dial_settings(kept));
        }
        assert_eq!(places, [(8.0, 9.0)]);
    }

    #[test]
    fn training_has_to_beat_the_limit_when_there_is_no_better_best() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_contest(&folder);
        let limit = Target {
            error: 1.0,
            name: "the limit from 1.7".to_owned(),
        };
        assert_eq!(campaign.target(CONTEST), Some(limit.clone()));
        let poor = neuron_with(&campaign, RIVAL, [0.0; 4]);
        campaign.keep_board(RIVAL, &poor, &[]);
        assert!(campaign.best_error(RIVAL).unwrap() > 1.0);
        assert_eq!(campaign.target(CONTEST), Some(limit));
        assert_eq!(campaign.target(RIVAL), None);
    }

    #[test]
    fn a_contest_without_a_rival_is_won_below_its_own_limit() {
        const BEND: usize = 1;
        let folder = TempDir::new().unwrap();
        let mut campaign = Campaign::open(
            folder.path().join("progress.toml"),
            [
                ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
                ("2-10.toml", include_str!("../../../game/levels/2-10.toml")),
            ],
        );
        campaign.run_loop(0, &WORKING_LOOP).unwrap();
        let target = campaign.target(BEND).unwrap();
        assert_eq!((target.error, target.name.as_str()), (0.05, "the limit"));

        let level = Rc::clone(campaign.stages[BEND].level.as_ref().unwrap());
        let mut settings = level.contest.as_ref().unwrap().settings;
        let mut train = |kinds: &[PartKind]| {
            let mut board = level.empty_board();
            let mut last = board.inputs().next().unwrap();
            for kind in kinds {
                let node = board.add_part(*kind);
                board.connect(last, Socket { node, slot: 0 }).unwrap();
                last = node;
            }
            let node = board.outputs().next().unwrap();
            board.connect(last, Socket { node, slot: 0 }).unwrap();
            settings.start_from_typed_seed("2", &mut board).unwrap();
            let mut training = campaign.begin_training(BEND, &board, settings).unwrap();
            while !training.is_over() {
                training.advance(1.0);
            }
            let result = campaign.end_training(BEND, &training, &[]).unwrap();
            (result, campaign.toolbox())
        };
        let (straight, toolbox) = train(&[PartKind::Layer, PartKind::Neuron]);
        assert!(!straight.is_solved && toolbox.is_empty());
        let lesson = "No straight line has all the liked recipes on one side.";
        assert!(straight.message.ends_with(lesson), "{}", straight.message);
        let (bent, toolbox) = train(&[PartKind::Layer, PartKind::Bend, PartKind::Neuron]);
        assert!(bent.is_solved, "{}", bent.message);
        assert_eq!(toolbox, [PartKind::Layer, PartKind::Bend]);
        assert!(bent.message.ends_with(
            "below 0.05, the limit. You used the fewest parts possible: 3. Layer is now in your \
             toolbox. Bend is now in your toolbox."
        ));
        assert!(campaign.next_open_level(BEND).is_none());
    }

    #[test]
    fn a_letter_model_is_solved_by_matching_the_counts_and_keeps_all_its_dials() {
        const LETTERS: usize = 1;
        let folder = TempDir::new().unwrap();
        let open = || {
            let files = [
                ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
                ("3-09.toml", include_str!("../../../game/levels/3-09.toml")),
            ];
            Campaign::open(folder.path().join("progress.toml"), files)
        };
        let mut campaign = open();
        let mut board = campaign.level(LETTERS).unwrap().empty_board();
        let settings = Settings::for_letters(10.0, 10_000).unwrap();
        let refusal = |campaign: &Campaign, board: &Board| {
            let attempt = campaign.begin_training(LETTERS, board, settings);
            attempt.err().unwrap_or_default()
        };
        assert_eq!(
            refusal(&campaign, &board),
            "Nothing is reaching “chances” yet."
        );
        assert_eq!(
            campaign.score_against_target(LETTERS, &board).unwrap(),
            [
                "Average error –",
                "The count table’s is 2.3939, the best possible"
            ]
        );
        let mut last = board.inputs().next().unwrap();
        for kind in [
            PartKind::LetterInput,
            PartKind::LetterLayer,
            PartKind::Softmax,
        ] {
            let node = board.add_part(kind);
            board.connect(last, Socket { node, slot: 0 }).unwrap();
            last = node;
        }
        let node = board.outputs().next().unwrap();
        board.connect(last, Socket { node, slot: 0 }).unwrap();
        assert_eq!(
            refusal(&campaign, &board),
            "Training uses your Trainer. Solve 2.8 again to get it back."
        );
        campaign.run_loop(0, &WORKING_LOOP).unwrap();

        let train = |campaign: &mut Campaign, rounds| {
            let settings = Settings::for_letters(10.0, rounds).unwrap();
            let board = campaign.board(LETTERS).0;
            let mut training = campaign.begin_training(LETTERS, &board, settings).unwrap();
            while !training.is_over() {
                training.advance(1.0);
            }
            let places = [(1.0, 2.0); 3];
            (
                campaign.end_training(LETTERS, &training, &places).unwrap(),
                training.kept_board(),
            )
        };
        campaign.keep_board(LETTERS, &board, &[]);
        let (short, _) = train(&mut campaign, 1000);
        assert!(!short.is_solved && !campaign.is_solved(LETTERS));
        assert_eq!(campaign.toolbox_titles(), ["Trainer"]);
        let (longer, trained) = train(&mut campaign, 10_000);
        assert!(longer.is_solved, "{}", longer.message);
        assert!(longer.message.ends_with(
            "You used the fewest parts possible: 3. Letter model is now in your toolbox."
        ));

        drop(campaign);
        let mut campaign = open();
        assert_eq!(campaign.notice, None);
        assert!(campaign.is_solved(LETTERS));
        let settings_on = |board: &Board| {
            let layer = board.parts().nth(1).unwrap().0;
            board.dial_settings(layer).to_vec()
        };
        let restored = settings_on(&campaign.board(LETTERS).0);
        assert_eq!(restored.len(), 756);
        assert_eq!(restored, settings_on(&trained));
        campaign.reset_level(LETTERS);
        assert_eq!(campaign.toolbox_titles(), ["Trainer"]);
    }

    #[test]
    fn dials_saved_in_the_middle_of_training_survive_a_restart() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_contest(&folder);
        campaign.run_loop(TEACHER, &WORKING_LOOP).unwrap();
        let board = neuron_with(&campaign, CONTEST, [0.0; 4]);
        let settings = Settings::read(0.02, 5000).unwrap();
        let mut training = campaign.begin_training(CONTEST, &board, settings).unwrap();
        training.advance(0.2);
        assert!(!training.is_over() && training.rounds_done() > 1);
        campaign.keep_training(CONTEST, &training, &[]);

        drop(campaign);
        let campaign = open_with_contest(&folder);
        let saved = campaign.board(CONTEST).0;
        let level = campaign.level(CONTEST).unwrap();
        assert_eq!(
            level.average_error(&saved),
            training.errors().last().copied()
        );
        assert!(!campaign.is_solved(CONTEST));
    }

    #[test]
    fn training_needs_a_wired_machine_and_the_trainer() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_contest(&folder);
        let settings = Settings::read(0.02, 10).unwrap();
        let board = neuron_with(&campaign, CONTEST, [0.0; 4]);
        let refusal = |campaign: &Campaign, index, board: &Board| {
            let attempt = campaign.begin_training(index, board, settings);
            attempt.err().unwrap_or_default()
        };
        assert_eq!(
            refusal(&campaign, CONTEST, &board),
            "Training uses your Trainer. Solve 2.8 again to get it back."
        );
        campaign.run_loop(TEACHER, &WORKING_LOOP).unwrap();
        assert_eq!(refusal(&campaign, CONTEST, &board), "");
        let unwired = campaign.level(CONTEST).unwrap().empty_board();
        assert_eq!(
            refusal(&campaign, CONTEST, &unwired),
            "Nothing is reaching “guess” yet."
        );
        assert!(refusal(&campaign, RIVAL, &board).contains("nothing to train"));
    }

    #[test]
    fn training_against_a_missing_level_is_a_stage_with_a_problem() {
        let folder = TempDir::new().unwrap();
        let campaign = Campaign::open(folder.path().join("progress.toml"), [contest_files()[2]]);
        let problem = campaign.stages[0].level.as_ref().unwrap_err().to_string();
        assert_eq!(
            problem,
            "The level file 2-09.toml: there is no level 1-07 for training to beat"
        );
    }

    const VECTORS: usize = 0;
    const MORE_CLUES: usize = 1;
    const BUNDLES: usize = 2;
    const TUNING: usize = 3;
    const CHALLENGE_FILE: (&str, &str) = (
        "skip-1-05-and-1-06.toml",
        include_str!("../../../game/levels/skip-1-05-and-1-06.toml"),
    );

    fn open_with_challenge(folder: &TempDir) -> Campaign {
        let files = [
            ("1-05.toml", include_str!("../../../game/levels/1-05.toml")),
            ("1-06.toml", include_str!("../../../game/levels/1-06.toml")),
            ("1-07.toml", include_str!("../../../game/levels/1-07.toml")),
            CHALLENGE_FILE,
        ];
        Campaign::open(folder.path().join("progress.toml"), files)
    }

    fn pass_challenge(campaign: &mut Campaign) -> Report {
        let mut board = campaign.board(VECTORS).0;
        let inputs: Vec<NodeId> = board.inputs().collect();
        let output = board.outputs().next().unwrap();
        let products = board.add_part(PartKind::Multiply);
        let total = board.add_part(PartKind::Total);
        let sum = board.add_part(PartKind::Add);
        for (source, node, slot) in [
            (inputs[0], products, 0),
            (inputs[1], products, 1),
            (products, total, 0),
            (total, sum, 0),
            (inputs[2], sum, 1),
            (sum, output, 0),
        ] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let report = campaign.test(VECTORS, &board, &[]).unwrap();
        assert_eq!(report.missed, []);
        report
    }

    fn open_stages(campaign: &Campaign) -> Vec<usize> {
        let stages = 0..campaign.stages.len();
        stages.filter(|index| campaign.is_open(*index)).collect()
    }

    #[test]
    fn failing_a_skip_challenge_changes_nothing() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_challenge(&folder);
        let empty = campaign.board(VECTORS).0;
        assert!(
            !campaign
                .test(VECTORS, &empty, &[])
                .unwrap()
                .missed
                .is_empty()
        );
        assert_eq!(open_stages(&campaign), [VECTORS, MORE_CLUES]);
        assert_eq!(campaign.toolbox(), []);
        assert!(!campaign.is_skipped(MORE_CLUES));
        assert_eq!(campaign.next_open_level(VECTORS), None);
    }

    #[test]
    fn passing_a_skip_challenge_gives_the_parts_and_leaves_the_levels_playable() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_with_challenge(&folder);
        let report = pass_challenge(&mut campaign);
        assert!(report.message.contains("Neuron is now in your toolbox."));
        drop(campaign);

        let mut campaign = open_with_challenge(&folder);
        let skipped_parts = [
            PartKind::SeveralDials,
            PartKind::Total,
            PartKind::Dot,
            PartKind::Neuron,
        ];
        assert_eq!(campaign.toolbox(), skipped_parts);
        assert_eq!(campaign.parts_for(TUNING), skipped_parts);
        assert_eq!(campaign.parts_for(MORE_CLUES), []);
        assert_eq!(
            open_stages(&campaign),
            [VECTORS, MORE_CLUES, BUNDLES, TUNING]
        );
        for level in [MORE_CLUES, BUNDLES] {
            assert!(campaign.is_skipped(level));
            assert!(!campaign.is_solved(level));
        }
        assert_eq!(campaign.next_open_level(VECTORS), Some(TUNING));
        assert_eq!(campaign.next_open_level(MORE_CLUES), Some(BUNDLES));
        assert_eq!(campaign.next_open_level(TUNING), None);

        let mut board = campaign.board(TUNING).0;
        let neuron = board.add_part(PartKind::Neuron);
        let refusal = campaign.look_inside(&board, &BTreeMap::new(), neuron);
        assert!(refusal.err().unwrap().starts_with("You skipped 1.6."));

        campaign.reset_level(BUNDLES);
        assert_eq!(campaign.toolbox(), skipped_parts);
        campaign.reset_level(VECTORS);
        assert_eq!(campaign.toolbox(), []);
        assert_eq!(open_stages(&campaign), [VECTORS, MORE_CLUES]);
    }

    #[test]
    fn passing_the_slopes_challenge_gives_nudge_and_step_and_opens_2_3() {
        const SLOPES: usize = 0;
        const DOWNHILL: usize = 1;
        const STEP_SIZE: usize = 2;
        const PASS_IT_ON: usize = 3;
        let folder = TempDir::new().unwrap();
        let files = [
            ("2-01.toml", include_str!("../../../game/levels/2-01.toml")),
            ("2-02.toml", include_str!("../../../game/levels/2-02.toml")),
            ("2-03.toml", include_str!("../../../game/levels/2-03.toml")),
            (
                "skip-2-01-and-2-02.toml",
                include_str!("../../../game/levels/skip-2-01-and-2-02.toml"),
            ),
        ];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        assert_eq!(open_stages(&campaign), [SLOPES, DOWNHILL]);

        let mut board = campaign.board(SLOPES).0;
        let inputs: Vec<NodeId> = board.inputs().collect();
        let output = board.outputs().next().unwrap();
        let node = board.add_part(PartKind::SeveralDials);
        for (slot, (input, weight)) in inputs.into_iter().zip([1.0, 3.0, -3.0]).enumerate() {
            board.connect(input, Socket { node, slot }).unwrap();
            board.turn_dial(node, slot, weight);
        }
        let end = Socket {
            node: output,
            slot: 0,
        };
        board.connect(node, end).unwrap();
        let report = campaign.test(SLOPES, &board, &[]).unwrap();
        assert_eq!(report.missed, []);

        let skipped_parts = [PartKind::Nudge, PartKind::Step];
        assert_eq!(campaign.parts_for(PASS_IT_ON), skipped_parts);
        assert_eq!(campaign.next_open_level(SLOPES), Some(PASS_IT_ON));
        assert_eq!(
            open_stages(&campaign),
            [SLOPES, DOWNHILL, STEP_SIZE, PASS_IT_ON]
        );
        for level in [DOWNHILL, STEP_SIZE] {
            assert!(campaign.is_skipped(level) && !campaign.is_solved(level));
        }
    }

    const PICK_FROM_COUNTS: &str = "\
def pick(counts, roll):
    total = 0
    for letter in range(27):
        total += counts[letter]
        if roll * sum(counts) < total:
            return letter
";

    #[test]
    fn passing_the_probability_challenge_gives_the_parts_and_a_picker_from_the_game() {
        const PROBABILITY: usize = 0;
        const NEXT_LETTER: usize = 1;
        const DICE: usize = 2;
        const SURPRISE: usize = 3;
        let folder = TempDir::new().unwrap();
        let files = [
            ("3-02.toml", include_str!("../../../game/levels/3-02.toml")),
            ("3-03.toml", include_str!("../../../game/levels/3-03.toml")),
            ("3-04.toml", include_str!("../../../game/levels/3-04.toml")),
            (
                "skip-3-02-and-3-03.toml",
                include_str!("../../../game/levels/skip-3-02-and-3-03.toml"),
            ),
        ];
        let open = || Campaign::open(folder.path().join("progress.toml"), files);
        let mut campaign = open();
        assert_eq!(open_stages(&campaign), [PROBABILITY, NEXT_LETTER]);
        assert!(!run_code(&mut campaign, PROBABILITY, RIGHT_PICKER).is_solved);
        assert_eq!(campaign.toolbox_titles(), Vec::<&str>::new());

        let report = run_code(&mut campaign, PROBABILITY, PICK_FROM_COUNTS);
        assert!(
            report.message.ends_with(
                " Divide ÷ is now in your toolbox. Count table is now in your toolbox. Picker is \
                 now in your toolbox."
            ),
            "{}",
            report.message
        );
        drop(campaign);

        let mut campaign = open();
        assert_eq!(campaign.notice, None);
        assert_eq!(campaign.code(PROBABILITY), Some(PICK_FROM_COUNTS));
        assert_eq!(campaign.picker(), Some(PICKER_FROM_THE_GAME));
        assert_eq!(campaign.next_open_level(PROBABILITY), Some(SURPRISE));
        assert_eq!(
            open_stages(&campaign),
            [PROBABILITY, NEXT_LETTER, DICE, SURPRISE]
        );
        for level in [NEXT_LETTER, DICE] {
            assert!(campaign.is_skipped(level) && !campaign.is_solved(level));
        }

        assert!(run_code(&mut campaign, DICE, RIGHT_PICKER).is_solved);
        assert_eq!(campaign.picker(), Some(RIGHT_PICKER));
        campaign.reset_level(DICE);
        assert_eq!(campaign.picker(), Some(PICKER_FROM_THE_GAME));
        campaign.reset_level(PROBABILITY);
        assert_eq!(campaign.toolbox_titles(), Vec::<&str>::new());
        assert_eq!(open_stages(&campaign), [PROBABILITY, NEXT_LETTER]);
    }

    #[test]
    fn babbage_speaks_with_a_picker_from_the_game_after_the_probability_challenge() {
        let folder = TempDir::new().unwrap();
        let names = include_str!("../../../game/levels/3-10.toml");
        let easy = names.replace("error_limit = 2.05", EASY_LIMIT);
        let files = [
            ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
            ("3-10.toml", easy.as_str()),
            ("3-11.toml", include_str!("../../../game/levels/3-02.toml")),
            ("3-12.toml", include_str!("../../../game/levels/3-03.toml")),
            ("3-13.toml", include_str!("../../../game/levels/3-12.toml")),
            (
                "skip-3-11-and-3-12.toml",
                include_str!("../../../game/levels/skip-3-02-and-3-03.toml"),
            ),
        ];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        solve_names(&mut campaign);
        let speaking = index_of(&campaign, "3-13");
        let refusal = campaign.begin_code_trial(speaking, RIGHT_LOOP).err();
        assert_eq!(
            refusal.unwrap(),
            "Babbage speaks with your Picker. Solve 3.12 again to get it back."
        );
        let challenge = index_of(&campaign, "skip-3-11-and-3-12");
        assert!(run_code(&mut campaign, challenge, PICK_FROM_COUNTS).is_solved);
        assert!(run_code(&mut campaign, speaking, RIGHT_LOOP).is_solved);
        let said = names_said(&campaign, Occasion::Finale);
        assert!(said.iter().any(|said| said.is_new));
    }

    #[test]
    fn passing_the_surprise_challenge_gives_surprise_and_entropy_meter_and_opens_3_6() {
        const CHALLENGE: usize = 0;
        const SURPRISE: usize = 1;
        const SCORES: usize = 3;
        let folder = TempDir::new().unwrap();
        let files = [
            ("3-04.toml", include_str!("../../../game/levels/3-04.toml")),
            ("3-05.toml", include_str!("../../../game/levels/3-05.toml")),
            ("3-06.toml", include_str!("../../../game/levels/3-06.toml")),
            (
                "skip-3-04-and-3-05.toml",
                include_str!("../../../game/levels/skip-3-04-and-3-05.toml"),
            ),
        ];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        assert_eq!(campaign.parts_for(CHALLENGE), [PartKind::Log]);

        let mut board = campaign.board(CHALLENGE).0;
        let chances = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        let logs = board.add_part(PartKind::Log);
        let average = board.add_part(PartKind::Dot);
        let turned = board.add_part(PartKind::SeveralDials);
        board.turn_dial(turned, 0, -1.0);
        for (source, node, slot) in [
            (chances, logs, 0),
            (chances, average, 0),
            (logs, average, 1),
            (average, turned, 0),
            (average, turned, 1),
            (average, turned, 2),
            (turned, output, 0),
        ] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let report = campaign.test(CHALLENGE, &board, &[]).unwrap();
        assert!(
            report.message.ends_with(
                " Surprise is now in your toolbox. Entropy meter is now in your toolbox."
            ),
            "{}",
            report.message
        );
        let skipped_parts = [PartKind::Surprise, PartKind::EntropyMeter];
        assert_eq!(campaign.toolbox(), skipped_parts);
        assert_eq!(campaign.next_open_level(CHALLENGE), Some(SCORES));
        for level in [SURPRISE, SURPRISE + 1] {
            assert!(campaign.is_open(level) && !campaign.is_solved(level));
        }
        let surprise = board.add_part(PartKind::Surprise);
        let refusal = campaign.look_inside(&board, &BTreeMap::new(), surprise);
        assert!(refusal.err().unwrap().starts_with("You skipped 3.4."));
    }

    #[test]
    fn a_level_before_a_skip_challenge_leads_to_the_level_after_it() {
        let folder = TempDir::new().unwrap();
        let files = [
            ("1-04.toml", LEVEL),
            ("1-05.toml", LEVEL),
            ("1-06.toml", LEVEL),
            CHALLENGE_FILE,
        ];
        let campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let headings: Vec<String> = campaign.stages.iter().map(Stage::heading).collect();
        assert_eq!(
            headings,
            [
                "1.4 Blame the inputs",
                "Skip challenge: Vectors",
                "1.5 Blame the inputs",
                "1.6 Blame the inputs"
            ]
        );
        assert_eq!(open_stages(&campaign), [0]);
        for behind in [1, 2] {
            assert_eq!(campaign.level_before(behind).unwrap().label(), "1.4");
        }
        assert_eq!(campaign.level_after(0), Some(2));
    }

    #[test]
    fn a_skip_challenge_for_a_missing_level_is_a_stage_with_a_problem() {
        let folder = TempDir::new().unwrap();
        let files = [("1-05.toml", LEVEL), CHALLENGE_FILE];
        let campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let problem = campaign.stages[0].level.as_ref().unwrap_err().to_string();
        assert!(problem.contains("there is no level 1.6"), "{problem}");
    }

    #[test]
    fn letter_input_opens_to_the_small_wiring_it_grew_from() {
        let folder = TempDir::new().unwrap();
        let text = include_str!("../../../game/levels/3-01.toml");
        let files = [("3-01.toml", text), ("3-02.toml", text)];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let mut board = campaign.board(FIRST).0;
        let letter = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        let bundle = board.add_part(PartKind::Bundle);
        for slot in 0..3 {
            let node = board.add_part(PartKind::Match);
            board.turn_dial(node, 0, slot as f64);
            board.connect(letter, Socket { node, slot: 0 }).unwrap();
            board.connect(node, Socket { node: bundle, slot }).unwrap();
        }
        let list = Socket {
            node: output,
            slot: 0,
        };
        board.connect(bundle, list).unwrap();
        let report = campaign.test(FIRST, &board, &[]).unwrap();
        assert!(
            report
                .message
                .ends_with("Letter input is now in your toolbox.")
        );

        let mut later = campaign.board(SECOND).0;
        let part = later.add_part(PartKind::LetterInput);
        let inside = campaign
            .look_inside(&later, &BTreeMap::new(), part)
            .unwrap();
        assert_eq!(
            inside.caption,
            "Your wiring from 3.1, with the letter from its case 1. It has 3 places, and this \
             part has one for each of the 27 symbols."
        );
        let values = inside.board.evaluate(&inside.inputs);
        assert_eq!(
            values.get(&output.into()),
            Some(&Value::List(vec![0.0, 0.0, 1.0]))
        );
    }

    #[test]
    fn a_count_table_opens_with_the_letter_that_reaches_it() {
        let folder = TempDir::new().unwrap();
        let text = include_str!("../../../game/levels/3-02.toml");
        let files = [("3-02.toml", text), ("3-03.toml", text)];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let mut board = campaign.board(FIRST).0;
        let letter = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        let [tally, total, divide] =
            [PartKind::Tally, PartKind::Total, PartKind::Divide].map(|kind| board.add_part(kind));
        for (source, node, slot) in [
            (letter, tally, 0),
            (tally, total, 0),
            (tally, divide, 0),
            (total, divide, 1),
            (divide, output, 0),
        ] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let message = campaign.test(FIRST, &board, &[]).unwrap().message;
        assert!(
            message
                .ends_with("Divide ÷ is now in your toolbox. Count table is now in your toolbox.")
        );

        let mut later = campaign.board(SECOND).0;
        let node = later.add_part(PartKind::CountTable);
        later.connect(letter, Socket { node, slot: 0 }).unwrap();
        let values = later.evaluate(&BTreeMap::from([(letter, Value::Letter(26.0))]));
        let inside = campaign.look_inside(&later, &values, node).unwrap();
        assert_eq!(
            inside.caption,
            "Your wiring from 3.2, with the numbers reaching this part now."
        );
        assert_eq!(inside.inputs[&letter], Value::Letter(26.0));
        let shown = inside.board.evaluate(&inside.inputs);
        assert_eq!(shown[&output.into()], values[&node.into()]);
    }

    #[test]
    fn a_surprise_opens_with_the_likeliest_place_of_a_list_and_never_a_chance_of_0() {
        let folder = TempDir::new().unwrap();
        let files = [
            ("3-04.toml", include_str!("../../../game/levels/3-04.toml")),
            ("3-05.toml", include_str!("../../../game/levels/3-05.toml")),
        ];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let mut board = campaign.board(FIRST).0;
        let chance = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        let [one, divide, log] =
            [PartKind::Dial, PartKind::Divide, PartKind::Log].map(|kind| board.add_part(kind));
        board.turn_dial(one, 0, 1.0);
        for (source, node, slot) in [
            (one, divide, 0),
            (chance, divide, 1),
            (divide, log, 0),
            (log, output, 0),
        ] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let message = campaign.test(FIRST, &board, &[]).unwrap().message;
        assert!(message.ends_with("Surprise is now in your toolbox."));

        let (mut later, _) = campaign.board(SECOND);
        let chances = later.inputs().next().unwrap();
        let node = later.add_part(PartKind::Surprise);
        later.connect(chances, Socket { node, slot: 0 }).unwrap();
        let level = campaign.level(SECOND).unwrap();
        let after_the_end_mark = level.values_on(&later, 1);
        assert_eq!(after_the_end_mark[&chances].numbers()[0], 0.0);
        let values = later.evaluate(&after_the_end_mark);
        let inside = campaign.look_inside(&later, &values, node).unwrap();
        assert_eq!(
            inside.caption,
            "Your wiring from 3.4, used once for each place in the list. This is the place with \
             the highest chance."
        );
        let shown = inside.board.evaluate(&inside.inputs);
        assert!(
            shown
                .values()
                .flat_map(Value::numbers)
                .all(|it| it.is_finite())
        );
        let likeliest = after_the_end_mark[&chances].largest_place();
        assert_eq!(inside.inputs[&chance], likeliest);
    }

    fn look_inside_softmax(
        wire_total: impl FnOnce(&mut Board, NodeId) -> NodeId,
    ) -> (Inside, Value) {
        let folder = TempDir::new().unwrap();
        let files = [
            ("3-06.toml", include_str!("../../../game/levels/3-06.toml")),
            ("3-07.toml", include_str!("../../../game/levels/3-07.toml")),
        ];
        let mut campaign = Campaign::open(folder.path().join("progress.toml"), files);
        let mut board = campaign.board(FIRST).0;
        let scores = board.inputs().next().unwrap();
        let output = board.outputs().next().unwrap();
        let [exp, divide] = [PartKind::Exp, PartKind::Divide].map(|kind| board.add_part(kind));
        board
            .connect(scores, Socket { node: exp, slot: 0 })
            .unwrap();
        let total = wire_total(&mut board, exp);
        for (source, node, slot) in [(exp, divide, 0), (total, divide, 1), (divide, output, 0)] {
            board.connect(source, Socket { node, slot }).unwrap();
        }
        let message = campaign.test(FIRST, &board, &[]).unwrap().message;
        assert!(
            message.ends_with("Softmax is now in your toolbox."),
            "{message}"
        );

        let mut later = campaign.board(SECOND).0;
        let node = later.add_part(PartKind::Softmax);
        let chances = later.inputs().next().unwrap();
        later.connect(chances, Socket { node, slot: 0 }).unwrap();
        let level = campaign.level(SECOND).unwrap();
        let values = later.evaluate(&level.values_on(&later, 0));
        let inside = campaign.look_inside(&later, &values, node).unwrap();
        (inside, values[&node.into()].clone())
    }

    fn end_of(inside: &Inside) -> (Outlet, Value) {
        let end = inside.board.outputs().next().unwrap().into();
        (end, inside.board.evaluate(&inside.inputs)[&end].clone())
    }

    #[test]
    fn a_softmax_built_for_3_symbols_opens_with_the_whole_list_that_reaches_it() {
        let (inside, sent) = look_inside_softmax(|board, amounts| {
            let node = board.add_part(PartKind::Total);
            board.connect(amounts, Socket { node, slot: 0 }).unwrap();
            node
        });
        assert_eq!(
            inside.caption,
            "Your wiring from 3.6, with the numbers reaching this part now."
        );
        let (end, shown) = end_of(&inside);
        let shapes = inside.board.shapes().unwrap();
        assert_eq!(shapes[&end], Shape::List(27));
        for (shown, sent) in shown.numbers().iter().zip(sent.numbers()) {
            assert!((shown - sent).abs() < 1e-12);
        }
    }

    #[test]
    fn a_softmax_that_only_works_for_3_symbols_opens_with_its_first_case() {
        let (inside, _) = look_inside_softmax(|board, amounts| {
            let [one, ones, total] = [PartKind::Dial, PartKind::TotalBackward, PartKind::Dot]
                .map(|it| board.add_part(it));
            board.turn_dial(one, 0, 1.0);
            for (source, node, slot) in [(one, ones, 0), (amounts, total, 0), (ones, total, 1)] {
                board.connect(source, Socket { node, slot }).unwrap();
            }
            total
        });
        assert_eq!(
            inside.caption,
            "Your wiring from 3.6, with the numbers from its case 1."
        );
        assert_eq!(end_of(&inside).1.text(), "[0.26, 0.04, 0.71]");
    }

    #[test]
    fn a_level_file_with_an_unusable_name_or_text_is_a_stage_with_a_problem() {
        let folder = TempDir::new().unwrap();
        let files = [("intro.toml", LEVEL), ("1-02.toml", "title = 3")];
        let campaign = Campaign::open(folder.path().join("progress.toml"), files);
        for (stage, name) in campaign.stages.iter().zip(["intro.toml", "1-02.toml"]) {
            let problem = stage.level.as_ref().unwrap_err().to_string();
            assert!(problem.contains(name), "{problem}");
        }
    }

    const NAMES: usize = 1;
    const EASY_LIMIT: &str = "error_limit = 3.2";

    const HELD_OUT: usize = 2;

    fn open_names(folder: &TempDir) -> Campaign {
        let names = include_str!("../../../game/levels/3-10.toml");
        let easy = names.replace("error_limit = 2.05", EASY_LIMIT);
        assert!(easy.contains(EASY_LIMIT));
        let files = [
            ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
            ("3-10.toml", easy.as_str()),
        ];
        Campaign::open(folder.path().join("progress.toml"), files)
    }

    fn open_held_out_names(folder: &TempDir) -> Campaign {
        let [names, held_out] = [
            include_str!("../../../game/levels/3-10.toml")
                .replace("error_limit = 2.05", EASY_LIMIT),
            include_str!("../../../game/levels/3-11.toml")
                .replace("error_limit = 2.36", EASY_LIMIT),
        ];
        assert!(held_out.contains(EASY_LIMIT));
        let files = [
            ("2-08.toml", include_str!("../../../game/levels/2-08.toml")),
            ("3-10.toml", names.as_str()),
            ("3-11.toml", held_out.as_str()),
        ];
        Campaign::open(folder.path().join("progress.toml"), files)
    }

    fn train_on_few_names(campaign: &Campaign, rounds: usize) -> Training {
        let mut board = campaign.board(HELD_OUT).0;
        let mut settings = Settings::for_names(2.0, rounds).unwrap();
        settings.start_from_typed_seed("2", &mut board).unwrap();
        let mut training = campaign.begin_training(HELD_OUT, &board, settings).unwrap();
        while !training.is_over() {
            training.advance(0.0);
        }
        training
    }

    fn wire_names(campaign: &mut Campaign) -> Board {
        campaign.run_loop(0, &WORKING_LOOP).unwrap();
        let mut board = campaign.level(NAMES).unwrap().empty_board();
        let mut last = board.inputs().next().unwrap();
        for kind in [
            PartKind::ContextInput,
            PartKind::HiddenLayer,
            PartKind::Bend,
            PartKind::ScoreLayer,
            PartKind::Softmax,
        ] {
            let node = board.add_part(kind);
            board.connect(last, Socket { node, slot: 0 }).unwrap();
            last = node;
        }
        let node = board.outputs().next().unwrap();
        board.connect(last, Socket { node, slot: 0 }).unwrap();
        let mut settings = Settings::for_names(2.0, 1).unwrap();
        settings.start_from_typed_seed("1", &mut board).unwrap();
        campaign.keep_board(NAMES, &board, &[]);
        board
    }

    fn train_names(campaign: &Campaign, rounds: usize) -> Training {
        let settings = Settings::for_names(2.0, rounds).unwrap();
        let board = campaign.board(NAMES).0;
        campaign.begin_training(NAMES, &board, settings).unwrap()
    }

    fn solve_names(campaign: &mut Campaign) -> Vec<f64> {
        wire_names(campaign);
        let mut training = train_names(campaign, 12);
        while !training.is_over() {
            training.advance(0.0);
        }
        let result = campaign.end_training(NAMES, &training, &[]).unwrap();
        assert!(result.is_solved, "{}", result.message);
        assert_eq!(campaign.save_problem, None);
        all_dials(&training.kept_board())
    }

    fn all_dials(board: &Board) -> Vec<f64> {
        let parts = board.parts().map(|(part, _)| board.dial_settings(part));
        parts.flatten().copied().collect()
    }

    fn dial_files(folder: &TempDir) -> Vec<PathBuf> {
        let entries = fs::read_dir(folder.path().join("progress.dials"));
        let mut files: Vec<PathBuf> = entries
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        files
    }

    #[test]
    fn a_name_model_is_unlocked_by_training_and_keeps_its_dials_beside_the_save() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        assert_eq!(
            campaign
                .score_against_target(NAMES, &campaign.board(NAMES).0)
                .unwrap()[1],
            "Get it below 3.2, the limit. One letter can’t get below 2.3939"
        );
        let trained = solve_names(&mut campaign);
        assert_eq!(trained.len(), 13_979);
        assert_eq!(campaign.toolbox_titles(), ["Trainer", "Name model"]);
        assert_eq!(dial_files(&folder).len(), 2);
        let save = fs::metadata(folder.path().join("progress.toml")).unwrap();
        assert!(save.len() < 10_000, "{}", save.len());

        drop(campaign);
        let mut campaign = open_names(&folder);
        assert_eq!(campaign.notice, None);
        assert!(campaign.is_solved(NAMES));
        assert_eq!(all_dials(&campaign.board(NAMES).0), trained);
        campaign.reset_level(NAMES);
        assert_eq!(dial_files(&folder), Vec::<PathBuf>::new());
        assert_eq!(campaign.toolbox_titles(), ["Trainer"]);
    }

    #[test]
    fn the_machine_from_3_10_starts_3_11_untrained_and_is_left_alone_there() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_held_out_names(&folder);
        let places = [(1.0, 2.0), (3.0, 4.0), (5.0, 6.0), (7.0, 8.0), (9.0, 10.0)];
        let trained = solve_names(&mut campaign);
        campaign.keep_board(NAMES, &campaign.board(NAMES).0, &places);
        let solution = campaign.solution(NAMES).cloned();

        let (board, _) = campaign.board(HELD_OUT);
        assert_eq!((board.part_count(), board.wires().count()), (5, 6));
        assert!(all_dials(&board).iter().all(|dial| *dial == 0.0));
        let refusal = campaign
            .begin_training(HELD_OUT, &board, Settings::for_names(2.0, 9).unwrap())
            .err()
            .unwrap();
        assert!(refusal.contains("New starting dials"), "{refusal}");

        let training = train_on_few_names(&campaign, 9);
        let result = campaign.end_training(HELD_OUT, &training, &[]).unwrap();
        assert!(result.is_solved, "{}", result.message);
        assert!(
            !result.message.contains("fewest parts"),
            "{}",
            result.message
        );
        assert!(
            result
                .message
                .ends_with(" Test split is now in your toolbox."),
            "{}",
            result.message
        );
        assert_eq!(campaign.best_error(HELD_OUT), Some(training.kept_score()));

        drop(campaign);
        let mut campaign = open_held_out_names(&folder);
        assert_eq!(campaign.notice, None);
        assert_eq!(
            campaign.toolbox_titles(),
            ["Trainer", "Name model", "Test split"]
        );
        assert_eq!(all_dials(&campaign.board(NAMES).0), trained);
        assert_eq!(campaign.board(NAMES).1, places);
        assert_eq!(campaign.solution(NAMES).cloned(), solution);
        assert_eq!(
            all_dials(&campaign.board(HELD_OUT).0),
            all_dials(&training.kept_board())
        );

        campaign.reset_level(HELD_OUT);
        assert_eq!(campaign.toolbox_titles(), ["Trainer", "Name model"]);
        let restarted = campaign.board(HELD_OUT).0;
        assert_eq!(restarted.part_count(), 5);
        assert!(all_dials(&restarted).iter().all(|dial| *dial == 0.0));
    }

    #[test]
    fn solving_3_11_gives_no_name_model_and_its_score_shows_both_errors() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_held_out_names(&folder);
        campaign.run_loop(0, &WORKING_LOOP).unwrap();
        let empty = campaign.board(HELD_OUT).0;
        assert_eq!(empty.part_count(), 0);
        assert_eq!(
            campaign.score_against_target(HELD_OUT, &empty).unwrap(),
            [
                "Held-out error –",
                "Get it below 3.2, the limit. On its 500 names: –"
            ]
        );
        let layout = {
            wire_names(&mut campaign);
            campaign.board(NAMES)
        };
        campaign.keep_board(HELD_OUT, &layout.0, &layout.1);
        let training = train_on_few_names(&campaign, 9);
        let shown = |held_out: f64, trained: f64| {
            [
                format!("Held-out error {}", score_text(held_out)),
                format!(
                    "Get it below 3.2, the limit. On its 500 names: {}",
                    score_text(trained)
                ),
            ]
        };
        let last = [training.held_out_errors()[9], training.errors()[9]];
        assert!(last[0] > last[1], "{last:?}");
        assert_eq!(
            campaign.score_in_training(HELD_OUT, &training).unwrap(),
            shown(last[0], last[1])
        );
        campaign.end_training(HELD_OUT, &training, &[]).unwrap();
        assert_eq!(
            campaign
                .score_against_target(HELD_OUT, &campaign.board(HELD_OUT).0)
                .unwrap(),
            shown(last[0], last[1])
        );
        assert_eq!(campaign.toolbox_titles(), ["Trainer", "Test split"]);
    }

    #[test]
    fn saving_anything_else_leaves_the_dial_files_alone() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        drop(campaign);
        let mut campaign = open_names(&folder);
        let written = |folder: &TempDir| -> Vec<_> {
            let files = dial_files(folder).into_iter();
            let times = files.map(|file| fs::metadata(file).unwrap().modified().unwrap());
            times.collect()
        };
        let before = (dial_files(&folder), written(&folder));
        campaign.keep_loop(0, &WORKING_LOOP);
        campaign.keep_board(NAMES, &campaign.board(NAMES).0, &[(3.0, 4.0); 5]);
        assert_eq!((dial_files(&folder), written(&folder)), before);
        assert_eq!(campaign.board(NAMES).1[0], (3.0, 4.0));
    }

    #[test]
    fn dials_saved_in_the_middle_of_training_are_the_best_so_far() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        wire_names(&mut campaign);
        let mut training = train_names(&campaign, 5000);
        while training.rounds_done() < 3 {
            training.advance(0.0);
        }
        campaign.keep_training_soon(NAMES, &training, &[]);
        let best = all_dials(&training.kept_board());
        drop(training);
        drop(campaign);
        let campaign = open_names(&folder);
        assert_eq!(campaign.notice, None);
        assert_eq!(all_dials(&campaign.board(NAMES).0), best);
    }

    #[test]
    fn damaged_dials_are_kept_aside_and_only_that_machine_starts_over() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        drop(campaign);
        let damaged = dial_files(&folder).remove(0);
        let mut bytes = fs::read(&damaged).unwrap();
        bytes[100] ^= 1;
        fs::write(&damaged, &bytes).unwrap();

        let mut campaign = open_names(&folder);
        let aside = damaged.with_extension("damaged-1.dials");
        let notice = campaign.notice.clone().unwrap();
        assert!(notice.contains("dials from 3.10"), "{notice}");
        assert!(notice.contains(aside.to_str().unwrap()), "{notice}");
        assert_eq!(fs::read(&aside).unwrap(), bytes);
        assert!(!campaign.is_solved(NAMES) && campaign.is_solved(0));
        let board = campaign.board(NAMES).0;
        assert_eq!((board.part_count(), board.wires().count()), (5, 6));
        assert!(all_dials(&board).contains(&0.0));

        solve_names(&mut campaign);
        drop(campaign);
        let campaign = open_names(&folder);
        assert_eq!(campaign.notice, None);
        assert!(campaign.is_solved(NAMES));
        assert!(aside.exists());
    }

    fn solve_names_and_pick_new_dials(folder: &TempDir) -> Vec<PathBuf> {
        let mut campaign = open_names(folder);
        solve_names(&mut campaign);
        let solution = dial_files(folder);
        let mut board = campaign.board(NAMES).0;
        let mut settings = Settings::for_names(2.0, 1).unwrap();
        settings.start_from_typed_seed("2", &mut board).unwrap();
        campaign.keep_board(NAMES, &board, &[]);
        assert_eq!(dial_files(folder).len(), 4);
        solution
    }

    #[test]
    fn losing_one_file_of_dials_removes_none_of_the_others() {
        let folder = TempDir::new().unwrap();
        let damaged = solve_names_and_pick_new_dials(&folder).remove(0);
        let mut sound = dial_files(&folder);
        sound.retain(|file| *file != damaged);
        let save = fs::read_to_string(folder.path().join("progress.toml")).unwrap();
        fs::write(&damaged, "damaged").unwrap();

        let mut campaign = open_names(&folder);
        let kept_save = folder.path().join("progress.damaged-1.toml");
        let notice = campaign.notice.clone().unwrap();
        assert!(notice.contains(kept_save.to_str().unwrap()), "{notice}");
        assert_eq!(fs::read_to_string(kept_save).unwrap(), save);
        campaign.keep_loop(0, &WORKING_LOOP);
        assert!(sound.iter().all(|file| file.exists()), "{sound:?}");
    }

    #[test]
    fn dials_that_cannot_be_opened_are_left_alone() {
        let folder = TempDir::new().unwrap();
        solve_names_and_pick_new_dials(&folder);
        let files = dial_files(&folder);
        let save = fs::read_to_string(folder.path().join("progress.toml")).unwrap();
        let elsewhere = folder.path().join("elsewhere");
        fs::rename(&files[0], &elsewhere).unwrap();
        fs::create_dir(&files[0]).unwrap();
        let mut campaign = open_names(&folder);
        let notice = campaign.notice.clone().unwrap();
        assert!(
            notice.contains("nothing you do now will be saved"),
            "{notice}"
        );
        campaign.reset_everything();
        drop(campaign);
        fs::remove_dir(&files[0]).unwrap();
        fs::rename(&elsewhere, &files[0]).unwrap();

        let campaign = open_names(&folder);
        assert_eq!(campaign.notice, None);
        assert!(campaign.is_solved(NAMES));
        assert_eq!(dial_files(&folder), files);
        let unchanged = fs::read_to_string(folder.path().join("progress.toml")).unwrap();
        assert_eq!(unchanged, save);
    }

    #[test]
    fn lost_dials_of_an_unknown_part_are_reported_once() {
        let folder = TempDir::new().unwrap();
        let save = folder.path().join("progress.toml");
        solve_names(&mut open_names(&folder));
        let text = fs::read_to_string(&save).unwrap();
        fs::write(&save, text.replace("hidden_layer", "future_layer")).unwrap();
        fs::remove_dir_all(folder.path().join("progress.dials")).unwrap();
        assert!(Campaign::open(save.clone(), []).notice.is_some());
        assert_eq!(Campaign::open(save, []).notice, None);
    }

    #[test]
    fn a_failed_save_in_training_is_reported_at_once_when_paused_and_soon_otherwise() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        wire_names(&mut campaign);
        let mut training = train_names(&campaign, 5000);
        while training.rounds_done() < 3 {
            training.advance(0.0);
        }
        fs::remove_dir_all(folder.path()).unwrap();
        fs::write(folder.path(), "in the way").unwrap();
        campaign.keep_training(NAMES, &training, &[]);
        assert!(campaign.save_problem.is_some());
        campaign.save_problem = None;
        campaign.keep_training_soon(NAMES, &training, &[]);
        while campaign.save_problem.is_none() {
            campaign.keep_training_soon(NAMES, &training, &[]);
        }
        fs::remove_file(folder.path()).unwrap();
    }

    #[test]
    fn missing_dials_are_reported_once() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        drop(campaign);
        fs::remove_dir_all(folder.path().join("progress.dials")).unwrap();
        let campaign = open_names(&folder);
        let notice = campaign.notice.clone().unwrap();
        assert!(notice.contains("has to be trained again"), "{notice}");
        assert!(!notice.contains("damaged dials at"), "{notice}");
        drop(campaign);
        assert_eq!(open_names(&folder).notice, None);
    }

    #[test]
    fn damaged_dials_of_a_level_that_is_gone_are_kept_aside_too() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        drop(campaign);
        let damaged = dial_files(&folder).remove(0);
        fs::write(&damaged, "damaged").unwrap();
        let campaign = Campaign::open(folder.path().join("progress.toml"), []);
        let notice = campaign.notice.clone().unwrap();
        assert!(notice.contains("damaged-1.dials"), "{notice}");
        let aside = damaged.with_extension("damaged-1.dials");
        assert_eq!(fs::read_to_string(aside).unwrap(), "damaged");
    }

    #[test]
    fn dials_removed_while_the_game_is_open_are_written_again() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        let files = dial_files(&folder);
        fs::remove_dir_all(folder.path().join("progress.dials")).unwrap();
        campaign.keep_loop(0, &WORKING_LOOP);
        assert_eq!(dial_files(&folder), files);
    }

    #[test]
    fn dials_of_a_save_kept_aside_are_never_removed() {
        let folder = TempDir::new().unwrap();
        let save = folder.path().join("progress.toml");
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        drop(campaign);
        let files = dial_files(&folder);
        let text = fs::read_to_string(&save).unwrap();
        fs::write(&save, &text[..text.len() - 5]).unwrap();
        let mut campaign = open_names(&folder);
        assert!(campaign.notice.clone().unwrap().contains("damaged-1.toml"));
        assert!(!campaign.is_solved(NAMES));
        campaign.keep_loop(0, &WORKING_LOOP);
        assert_eq!(dial_files(&folder), files);
    }

    #[test]
    fn a_second_window_leaves_damaged_dials_where_they_are() {
        let folder = TempDir::new().unwrap();
        let mut campaign = open_names(&folder);
        solve_names(&mut campaign);
        let damaged = dial_files(&folder).remove(0);
        fs::write(&damaged, "damaged").unwrap();
        let mut second = open_names(&folder);
        assert!(second.notice.clone().unwrap().contains("already open"));
        second.reset_everything();
        assert_eq!(fs::read_to_string(&damaged).unwrap(), "damaged");
        assert_eq!(dial_files(&folder).len(), 2);
    }

    fn level_files_in_the_game() -> Vec<(String, String)> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game/levels");
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "toml")
            })
            .map(|path| {
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                (name, fs::read_to_string(&path).unwrap())
            })
            .collect()
    }

    #[test]
    fn every_level_file_in_the_game_opens_without_a_problem() {
        let folder = TempDir::new().unwrap();
        let files = level_files_in_the_game();
        let campaign = Campaign::open(
            folder.path().join("progress.toml"),
            files
                .iter()
                .map(|(name, text)| (name.as_str(), text.as_str())),
        );
        let problems: Vec<String> = campaign
            .stages
            .iter()
            .filter_map(|stage| stage.level.as_ref().err())
            .map(ToString::to_string)
            .collect();
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn levels_say_blame_until_2_6_introduces_the_word_gradient() {
        let introduction = Position {
            chapter: 2,
            number: 6,
        };
        let too_early: Vec<String> = level_files_in_the_game()
            .into_iter()
            .filter(|(_, text)| text.to_lowercase().contains("gradient"))
            .filter(|(name, text)| Stage::read(name, text).position < introduction)
            .map(|(name, _)| name)
            .collect();
        assert!(too_early.is_empty(), "{too_early:?}");
    }
}
