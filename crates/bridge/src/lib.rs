use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use babbage_core::board::{self, NodeId, Outlet, PartKind, Socket};
use babbage_core::code_trial;
use babbage_core::layout::Place;
use babbage_core::mix_map::{self, Mix};
use babbage_core::names::{symbol_label, symbol_name};
use babbage_core::number_text::{number_text, typed_number, whole_number_text};
use babbage_core::speaking::{self, Occasion};
use babbage_core::training::{self, letters};
use babbage_core::training_loop::{self, LoopStep, StepResult};
use babbage_core::value::{Shape, Value};
use babbage_core::{campaign, level};
use godot::prelude::*;

const NO_VALUE: &str = "–";
const MOST_PLOTTED_ERRORS: usize = 300;

struct BabbageExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BabbageExtension {}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Campaign {
    contents: campaign::Campaign,
}

#[godot_api]
impl Campaign {
    #[constant]
    const NO_LEVEL: i64 = -1;

    #[func]
    fn open(
        save_path: GString,
        level_files: PackedStringArray,
        level_texts: PackedStringArray,
    ) -> Gd<Self> {
        let files = strings(&level_files);
        let texts = strings(&level_texts);
        let pairs = files.iter().zip(&texts);
        let save_path = save_path.to_string();
        let native_path = Path::new(&save_path).components().collect();
        Gd::from_object(Self {
            contents: campaign::Campaign::open(
                native_path,
                pairs.map(|(file, text)| (file.as_str(), text.as_str())),
            ),
        })
    }

    #[func]
    fn notice(&self) -> GString {
        self.contents.notice.as_deref().unwrap_or_default().into()
    }

    #[func]
    fn level_count(&self) -> u32 {
        self.contents.stages.len() as u32
    }

    #[func]
    fn chapter(&self, index: u32) -> u32 {
        self.contents.stages[index as usize].chapter()
    }

    #[func]
    fn heading(&self, index: u32) -> GString {
        let stage = &self.contents.stages[index as usize];
        stage.heading().as_str().into()
    }

    #[func]
    fn skipped_labels(&self, index: u32) -> GString {
        let labels = self.contents.stages[index as usize].skipped_labels();
        labels.unwrap_or_default().as_str().into()
    }

    #[func]
    fn label_before(&self, index: u32) -> GString {
        let before = self.contents.level_before(index as usize);
        before
            .map_or_else(String::new, |stage| stage.label())
            .as_str()
            .into()
    }

    #[func]
    fn next_open_level(&self, index: u32) -> i64 {
        let next = self.contents.next_open_level(index as usize);
        next.map_or(Self::NO_LEVEL, |next| next as i64)
    }

    #[func]
    fn problem(&self, index: u32) -> GString {
        match &self.contents.stages[index as usize].level {
            Ok(_) => GString::new(),
            Err(problem) => problem.to_string().as_str().into(),
        }
    }

    #[func]
    fn level(&self, index: u32) -> Option<Gd<Level>> {
        let level = self.contents.stages[index as usize].level.as_ref().ok()?;
        Some(Gd::from_object(Level {
            contents: Rc::clone(level),
        }))
    }

    #[func]
    fn is_open(&self, index: u32) -> bool {
        self.contents.is_open(index as usize)
    }

    #[func]
    fn is_solved(&self, index: u32) -> bool {
        self.contents.is_solved(index as usize)
    }

    #[func]
    fn is_skipped(&self, index: u32) -> bool {
        self.contents.is_skipped(index as usize)
    }

    #[func]
    fn toolbox_titles(&self) -> PackedStringArray {
        texts(self.contents.toolbox_titles())
    }

    #[func]
    fn parts_for(&self, index: u32) -> PackedStringArray {
        let parts = self.contents.parts_for(index as usize);
        texts(parts.iter().map(|kind| kind.name()))
    }

    #[func]
    fn board(&self, index: u32) -> Gd<Board> {
        Gd::from_object(Board {
            wiring: self.contents.board(index as usize).0,
            inputs: BTreeMap::new(),
            values: BTreeMap::new(),
            shapes: BTreeMap::new(),
        })
    }

    #[func]
    fn places(&self, index: u32) -> PackedVector2Array {
        vectors(&self.contents.board(index as usize).1)
    }

    #[func]
    fn best_error_text(&self, index: u32) -> GString {
        optional_number_text(self.contents.best_error(index as usize))
    }

    #[func]
    fn solved_dials(&self, index: u32) -> PackedFloat64Array {
        self.contents.solved_dials(index as usize).into()
    }

    #[func]
    fn look_inside(&self, board: Gd<Board>, part: u32) -> Gd<Inside> {
        let board = board.bind();
        let attempt = self
            .contents
            .look_inside(&board.wiring, &board.values, NodeId(part));
        Gd::from_object(match attempt {
            Ok(inside) => {
                let mut shown = Board {
                    wiring: inside.board,
                    inputs: inside.inputs,
                    values: BTreeMap::new(),
                    shapes: BTreeMap::new(),
                };
                shown.settle();
                Inside {
                    refusal: GString::new(),
                    caption: inside.caption.as_str().into(),
                    level: Some(Gd::from_object(Level {
                        contents: inside.level,
                    })),
                    board: Some(Gd::from_object(shown)),
                    places: vectors(&inside.places),
                }
            }
            Err(refusal) => Inside {
                refusal: refusal.as_str().into(),
                caption: GString::new(),
                level: None,
                board: None,
                places: PackedVector2Array::new(),
            },
        })
    }

    #[func]
    fn save_problem(&self) -> GString {
        let problem = self.contents.save_problem.as_deref();
        problem.unwrap_or_default().into()
    }

    #[func]
    fn keep_board(&mut self, index: u32, board: Gd<Board>, places: PackedVector2Array) {
        let wiring = &board.bind().wiring;
        self.contents
            .keep_board(index as usize, wiring, &pairs(&places));
    }

    #[func]
    fn test(
        &mut self,
        index: u32,
        board: Gd<Board>,
        places: PackedVector2Array,
    ) -> Option<Gd<Report>> {
        let wiring = &board.bind().wiring;
        let report = self
            .contents
            .test(index as usize, wiring, &pairs(&places))?;
        Some(Gd::from_object(Report {
            message: report.message.as_str().into(),
            biggest_miss: report
                .biggest_miss
                .map_or(Report::NO_CASE, |case| case as i64),
            missed: report.missed.iter().map(|case| *case as i32).collect(),
        }))
    }

    #[func]
    fn loop_steps(&self, index: u32) -> PackedStringArray {
        let steps = self.contents.loop_steps(index as usize);
        texts(steps.into_iter().map(LoopStep::name))
    }

    #[func]
    fn keep_loop(&mut self, index: u32, steps: PackedStringArray) {
        self.contents.keep_loop(index as usize, &loop_steps(&steps));
    }

    #[func]
    fn run_loop(&mut self, index: u32, steps: PackedStringArray) -> Option<Gd<LoopRun>> {
        let run = self
            .contents
            .run_loop(index as usize, &loop_steps(&steps))?;
        Some(Gd::from_object(LoopRun { contents: run }))
    }

    #[func]
    fn code(&self, index: u32) -> GString {
        let code = self.contents.code(index as usize);
        code.unwrap_or_default().into()
    }

    #[func]
    fn keep_code(&mut self, index: u32, code: GString) -> GString {
        refusal_of(self.contents.keep_code(index as usize, &code.to_string()))
    }

    #[func]
    fn begin_code_trial(&self, index: u32, code: GString) -> Gd<CodeStart> {
        let attempt = self
            .contents
            .begin_code_trial(index as usize, &code.to_string());
        Gd::from_object(match attempt {
            Ok(trial) => CodeStart {
                refusal: GString::new(),
                trial: Some(Gd::from_object(CodeTrial { contents: trial })),
            },
            Err(refusal) => CodeStart {
                refusal: refusal.as_str().into(),
                trial: None,
            },
        })
    }

    #[func]
    fn end_code_trial(&mut self, index: u32, trial: Gd<CodeTrial>) -> Gd<CodeReport> {
        let trial = &trial.bind().contents;
        Gd::from_object(CodeReport {
            contents: self.contents.end_code_trial(index as usize, trial),
        })
    }

    #[func]
    fn voice(&self) -> Gd<Voice> {
        Gd::from_object(match self.contents.voice() {
            Ok(voice) => Voice {
                refusal: GString::new(),
                contents: Some(Rc::new(voice)),
            },
            Err(refusal) => Voice {
                refusal: refusal.as_str().into(),
                contents: None,
            },
        })
    }

    #[func]
    fn temperature(&self, index: u32) -> f64 {
        self.contents.temperature(index as usize)
    }

    #[func]
    fn keep_temperature(&mut self, index: u32, temperature: f64) {
        self.contents.keep_temperature(index as usize, temperature);
    }

    #[func]
    fn target_error(&self, index: u32) -> f64 {
        let target = self.contents.target(index as usize);
        target.map_or(0.0, |target| target.error)
    }

    #[func]
    fn score_against_target(&self, index: u32, board: Gd<Board>) -> PackedStringArray {
        let wiring = &board.bind().wiring;
        let score = self.contents.score_against_target(index as usize, wiring);
        texts(score.into_iter().flatten())
    }

    #[func]
    fn score_in_training(&self, index: u32, training: Gd<Training>) -> PackedStringArray {
        let training = &training.bind().contents;
        let score = self.contents.score_in_training(index as usize, training);
        texts(score.into_iter().flatten())
    }

    #[func]
    fn begin_training(
        &self,
        index: u32,
        board: Gd<Board>,
        settings: Gd<TrainingSettings>,
    ) -> Gd<TrainingStart> {
        let settings = settings.bind().contents;
        let wiring = &board.bind().wiring;
        let attempt = self
            .contents
            .begin_training(index as usize, wiring, settings);
        Gd::from_object(match attempt {
            Ok(training) => TrainingStart {
                refusal: GString::new(),
                training: Some(Gd::from_object(Training { contents: training })),
            },
            Err(refusal) => TrainingStart {
                refusal: refusal.as_str().into(),
                training: None,
            },
        })
    }

    #[func]
    fn keep_training(&mut self, index: u32, training: Gd<Training>, places: PackedVector2Array) {
        let training = &training.bind().contents;
        self.contents
            .keep_training(index as usize, training, &pairs(&places));
    }

    #[func]
    fn keep_training_soon(
        &mut self,
        index: u32,
        training: Gd<Training>,
        places: PackedVector2Array,
    ) {
        let training = &training.bind().contents;
        self.contents
            .keep_training_soon(index as usize, training, &pairs(&places));
    }

    #[func]
    fn end_training(
        &mut self,
        index: u32,
        training: Gd<Training>,
        places: PackedVector2Array,
    ) -> Option<Gd<TrainingResult>> {
        let training = &training.bind().contents;
        let result = self
            .contents
            .end_training(index as usize, training, &pairs(&places))?;
        Some(Gd::from_object(TrainingResult {
            message: result.message.as_str().into(),
            is_solved: result.is_solved,
        }))
    }

    #[func]
    fn reset_level(&mut self, index: u32) {
        self.contents.reset_level(index as usize);
    }

    #[func]
    fn reset_everything(&mut self) {
        self.contents.reset_everything();
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Level {
    contents: Rc<level::Level>,
}

#[godot_api]
impl Level {
    #[func]
    fn story(&self) -> PackedStringArray {
        texts(&self.contents.story)
    }

    #[func]
    fn goal(&self) -> GString {
        self.contents.goal.as_str().into()
    }

    #[func]
    fn ending(&self) -> PackedStringArray {
        texts(&self.contents.ending)
    }

    #[func]
    fn is_tuned(&self) -> bool {
        self.contents.error_limit().is_some()
    }

    #[func]
    fn error_limit_text(&self) -> GString {
        optional_number_text(self.contents.error_limit())
    }

    #[func]
    fn average_error_text(&self, board: Gd<Board>) -> GString {
        optional_number_text(self.contents.average_error(&board.bind().wiring))
    }

    #[func]
    fn hints(&self) -> PackedStringArray {
        texts(&self.contents.hints)
    }

    #[func]
    fn has_loop(&self) -> bool {
        self.contents.training_loop.is_some()
    }

    #[func]
    fn loop_setup(&self) -> GString {
        let lesson = self.contents.training_loop.as_ref();
        lesson
            .map_or_else(String::new, |lesson| lesson.setup())
            .as_str()
            .into()
    }

    #[func]
    fn loop_rounds(&self) -> u32 {
        let lesson = self.contents.training_loop.as_ref();
        lesson.map_or(0, |lesson| lesson.rounds() as u32)
    }

    #[func]
    fn has_code(&self) -> bool {
        self.contents.has_code()
    }

    #[func]
    fn speaks(&self) -> bool {
        self.contents.speaking.is_some()
    }

    #[func]
    fn code_case_text(&self, case: u32) -> GString {
        self.contents.code_case_text(case as usize).as_str().into()
    }

    #[func]
    fn untried_text(&self) -> GString {
        self.contents.untried_text().into()
    }

    #[func]
    fn picking_heading(&self, case: u32, has_picks: bool) -> GString {
        let lesson = self.contents.picking.as_ref();
        lesson
            .map_or_else(String::new, |lesson| {
                lesson.heading(case as usize, has_picks)
            })
            .as_str()
            .into()
    }

    #[func]
    fn picking_list_by_symbol(&self, case: u32) -> PackedStringArray {
        texts(self.picking_list(case).iter().flat_map(Value::by_symbol))
    }

    #[func]
    fn picking_list_shares(&self, case: u32) -> PackedFloat64Array {
        let list = self.picking_list(case);
        list.map_or_else(PackedFloat64Array::new, |list| {
            list.shares_of_largest().into()
        })
    }

    fn picking_list(&self, case: u32) -> Option<Value> {
        let lesson = self.contents.picking.as_ref()?;
        Some(lesson.list(case as usize))
    }

    #[func]
    fn has_training(&self) -> bool {
        self.contents.contest.is_some()
    }

    #[func]
    fn training_settings(&self) -> Option<Gd<TrainingSettings>> {
        let contest = self.contents.contest.as_ref()?;
        Some(Gd::from_object(TrainingSettings {
            contents: contest.settings,
        }))
    }

    #[func]
    fn has_random_start(&self) -> bool {
        let contest = self.contents.contest.as_ref();
        contest.is_some_and(|contest| contest.has_random_start)
    }

    #[func]
    fn has_map(&self) -> bool {
        self.contents.map.is_some()
    }

    #[func]
    fn map_corners(&self) -> PackedStringArray {
        texts(self.contents.map.iter().flat_map(|map| &map.corners))
    }

    #[func]
    fn map_kinds(&self) -> PackedStringArray {
        texts(self.contents.map.iter().flat_map(|map| &map.kinds))
    }

    #[func]
    fn map_spots() -> PackedVector3Array {
        mix_map::spots().into_iter().map(vector_of_mix).collect()
    }

    #[func]
    fn map_triangles() -> PackedInt32Array {
        let corners = mix_map::triangles().into_iter().flatten();
        corners.map(|spot| spot as i32).collect()
    }

    #[func]
    fn map_guesses(&self, board: Gd<Board>) -> PackedFloat64Array {
        self.contents
            .guesses_across_map(&board.bind().wiring)
            .into()
    }

    #[func]
    fn map_line(guesses: PackedFloat64Array) -> PackedVector3Array {
        let line = mix_map::dividing_line(guesses.as_slice());
        line.into_iter().flatten().map(vector_of_mix).collect()
    }

    #[func]
    fn case_count(&self) -> u32 {
        self.contents.case_count() as u32
    }

    #[func]
    fn mix_in_case(&self, case: u32) -> Vector3 {
        let mix = self.contents.mix_in_case(case as usize);
        mix.map_or(Vector3::ZERO, vector_of_mix)
    }

    #[func]
    fn is_first_kind(&self, case: u32) -> bool {
        self.contents.is_first_kind(case as usize)
    }

    #[func]
    fn right_side_text(&self, board: Gd<Board>) -> GString {
        let wiring = &board.bind().wiring;
        let right = self.contents.cases_on_the_right_side(wiring);
        right
            .map_or_else(String::new, |right| {
                format!("{right} of {} right", self.contents.case_count())
            })
            .as_str()
            .into()
    }

    #[func]
    fn input_names(&self) -> PackedStringArray {
        texts(self.contents.inputs.iter().map(|input| &input.name))
    }

    #[func]
    fn output_names(&self) -> PackedStringArray {
        texts(self.contents.outputs.iter().map(|output| &output.name))
    }

    #[func]
    fn symbols(&self) -> u32 {
        self.contents.symbols() as u32
    }

    #[func]
    fn visible_cases(&self) -> i64 {
        self.contents.visible_cases() as i64
    }

    #[func]
    fn case_text(&self, case: u32) -> GString {
        self.contents.case_text(case as usize).as_str().into()
    }

    #[func]
    fn comparison_text(&self, board: Gd<Board>, case: u32) -> GString {
        let wiring = &board.bind().wiring;
        let comparisons = self.contents.comparisons(wiring, case as usize);
        let is_only_one = comparisons.len() == 1;
        let lines: Vec<String> = comparisons
            .iter()
            .map(|comparison| {
                let [wanted, actual] = comparison
                    .texts()
                    .map(|text| text.unwrap_or_else(|| NO_VALUE.to_owned()));
                let (wanted_name, output) = (comparison.wanted_name, comparison.output);
                if is_only_one {
                    format!("{wanted_name} {wanted}\n{output} {actual}")
                } else {
                    format!("{output} {actual}, {wanted_name} {wanted}")
                }
            })
            .collect();
        lines.join("\n").as_str().into()
    }

    #[func]
    fn show_case(&self, mut board: Gd<Board>, case: u32) {
        let mut board = board.bind_mut();
        board.inputs = self.contents.values_on(&board.wiring, case as usize);
        board.settle();
    }

    #[func]
    fn is_matched_with_counts(&self) -> bool {
        self.contents.is_matched_with_counts()
    }

    #[func]
    fn learns_names(&self) -> bool {
        self.contents.learns_names()
    }

    #[func]
    fn holds_out_names(&self) -> bool {
        self.contents.holds_out_names()
    }

    #[func]
    fn lowest_possible_error_on_few_names() -> f64 {
        letters::lowest_possible_error_on_few_names()
    }

    #[func]
    fn error_of_equal_chances() -> f64 {
        letters::error_of_equal_chances()
    }

    #[func]
    fn best_error_with_one_letter() -> f64 {
        letters::best_possible_error()
    }

    #[func]
    fn likeness(&self, board: Gd<Board>) -> Option<Gd<Likeness>> {
        let likeness = self.contents.likeness(&board.bind().wiring)?;
        Some(Gd::from_object(Likeness { contents: likeness }))
    }

    #[func]
    fn learned_and_counted(&self, board: Gd<Board>, case: u32) -> PackedStringArray {
        let wiring = &board.bind().wiring;
        let pairs = self.contents.learned_and_counted(wiring, case as usize);
        texts(pairs.into_iter().flatten())
    }

    #[func]
    fn letter_label(letter: u32) -> GString {
        symbol_label(letter as usize).as_str().into()
    }

    #[func]
    fn letter_name_in(&self, case: u32) -> GString {
        let letter = self.contents.letter_in_case(case as usize);
        letter.map_or_else(GString::new, |letter| symbol_name(letter).as_str().into())
    }

    #[func]
    fn letter_in(&self, case: u32) -> i64 {
        let letter = self.contents.letter_in_case(case as usize);
        letter.map_or(Report::NO_CASE, |letter| letter as i64)
    }

    #[func]
    fn case_with_letter(&self, letter: u32) -> i64 {
        let case = self.contents.case_with_letter(letter as usize);
        case.map_or(Report::NO_CASE, |case| case as i64)
    }

    #[func]
    fn has_curve(&self) -> bool {
        self.contents.spot(0).is_some()
    }

    #[func]
    fn setting_in(&self, case: u32) -> f64 {
        let spot = self.contents.spot(case as usize);
        spot.map_or(0.0, |spot| spot.setting)
    }

    #[func]
    fn curve_points(&self, case: u32) -> PackedVector2Array {
        let spot = self.contents.spot(case as usize);
        spot.map_or_else(PackedVector2Array::new, |spot| {
            vectors_on_curve(spot.curve.points())
        })
    }

    #[func]
    fn error_at(&self, case: u32, setting: f64) -> f64 {
        let spot = self.contents.spot(case as usize);
        spot.map_or(0.0, |spot| spot.curve.error_at(setting))
    }

    #[func]
    fn error_text_at(&self, case: u32, setting: f64) -> GString {
        number_text(self.error_at(case, setting)).as_str().into()
    }

    #[func]
    fn slope_line(&self, board: Gd<Board>, case: u32, setting: f64) -> PackedVector2Array {
        let wiring = &board.bind().wiring;
        let line = self.contents.slope_line(wiring, case as usize, setting);
        vectors_on_curve(line.into_iter().flatten())
    }

    #[func]
    fn steps_from(&self, board: Gd<Board>, case: u32, setting: f64) -> PackedVector2Array {
        let wiring = &board.bind().wiring;
        vectors_on_curve(self.contents.steps_from(wiring, case as usize, setting))
    }

    #[func]
    fn show_setting(&self, mut board: Gd<Board>, case: u32, setting: f64) {
        let mut board = board.bind_mut();
        board.inputs = self
            .contents
            .values_at(&board.wiring, case as usize, setting);
        board.settle();
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Likeness {
    contents: letters::Likeness,
}

#[godot_api]
impl Likeness {
    #[func]
    fn text_after(&self, letter: u32) -> GString {
        self.contents.text_after(letter as usize).as_str().into()
    }

    #[func]
    fn is_close_after(&self, letter: u32) -> bool {
        self.contents.is_close_after(letter as usize)
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Inside {
    #[var(no_set)]
    refusal: GString,
    #[var(no_set)]
    caption: GString,
    #[var(no_set)]
    level: Option<Gd<Level>>,
    #[var(no_set)]
    board: Option<Gd<Board>>,
    #[var(no_set)]
    places: PackedVector2Array,
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Report {
    #[var(no_set)]
    message: GString,
    #[var(no_set)]
    missed: PackedInt32Array,
    #[var(no_set)]
    biggest_miss: i64,
}

#[godot_api]
impl Report {
    #[constant]
    const NO_CASE: i64 = -1;
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct TrainingSettings {
    contents: training::Settings,
}

#[godot_api]
impl TrainingSettings {
    #[func]
    fn step_size_text(&self) -> GString {
        self.contents.step_size_text().as_str().into()
    }

    #[func]
    fn rounds_text(&self) -> GString {
        self.contents.rounds().to_string().as_str().into()
    }

    #[func]
    fn type_step_size(&mut self, text: GString) -> GString {
        refusal_of(self.contents.type_step_size(&text.to_string()))
    }

    #[func]
    fn type_rounds(&mut self, text: GString) -> GString {
        refusal_of(self.contents.type_rounds(&text.to_string()))
    }

    #[func]
    fn seed_text(&self) -> GString {
        self.contents.seed_text().as_str().into()
    }

    #[func]
    fn start_from_next_seed(&mut self, mut board: Gd<Board>) -> GString {
        let mut board = board.bind_mut();
        let attempt = self.contents.start_from_next_seed(&mut board.wiring);
        board.settle();
        refusal_of(attempt)
    }

    #[func]
    fn start_from_typed_seed(&mut self, text: GString, mut board: Gd<Board>) -> GString {
        let mut board = board.bind_mut();
        let attempt = self
            .contents
            .start_from_typed_seed(&text.to_string(), &mut board.wiring);
        board.settle();
        refusal_of(attempt)
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct TrainingStart {
    #[var(no_set)]
    refusal: GString,
    #[var(no_set)]
    training: Option<Gd<Training>>,
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct TrainingResult {
    #[var(no_set)]
    message: GString,
    #[var(no_set)]
    is_solved: bool,
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Training {
    contents: training::Training,
}

#[godot_api]
impl Training {
    #[func]
    fn advance(&mut self, seconds: f64) {
        self.contents.advance(seconds);
    }

    #[func]
    fn is_over(&self) -> bool {
        self.contents.is_over()
    }

    #[func]
    fn rounds(&self) -> u32 {
        self.contents.rounds() as u32
    }

    #[func]
    fn rounds_done(&self) -> u32 {
        self.contents.rounds_done() as u32
    }

    #[func]
    fn error_points(&self) -> PackedVector2Array {
        points_to_plot(self.contents.errors())
    }

    #[func]
    fn held_out_error_points(&self) -> PackedVector2Array {
        points_to_plot(self.contents.held_out_errors())
    }

    #[func]
    fn kept_point(&self) -> Vector2 {
        let round = self.contents.kept_round();
        Vector2::new(round as f32, self.contents.errors()[round] as f32)
    }

    #[func]
    fn kept_held_out_point(&self) -> Vector2 {
        let round = self.contents.kept_round();
        let error = self.contents.held_out_errors().get(round);
        error.map_or(Vector2::ZERO, |error| {
            Vector2::new(round as f32, *error as f32)
        })
    }

    #[func]
    fn show_dials(&self, mut board: Gd<Board>) {
        let mut board = board.bind_mut();
        self.contents.show_dials(&mut board.wiring);
        board.settle();
    }

    #[func]
    fn keep_dials(&self, mut board: Gd<Board>) {
        let mut board = board.bind_mut();
        self.contents.keep_dials(&mut board.wiring);
        board.settle();
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct CodeStart {
    #[var(no_set)]
    refusal: GString,
    #[var(no_set)]
    trial: Option<Gd<CodeTrial>>,
}

#[godot_api]
impl CodeStart {}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct CodeTrial {
    contents: code_trial::CodeTrial,
}

#[godot_api]
impl CodeTrial {
    #[func]
    fn advance(&mut self) {
        self.contents.advance();
    }

    #[func]
    fn is_over(&self) -> bool {
        self.contents.is_over()
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct CodeReport {
    contents: code_trial::CodeReport,
}

#[godot_api]
impl CodeReport {
    #[constant]
    const NOWHERE: i64 = -1;

    #[func]
    fn message(&self) -> GString {
        self.contents.message.as_str().into()
    }

    #[func]
    fn is_solved(&self) -> bool {
        self.contents.is_solved
    }

    #[func]
    fn line_index(&self) -> i64 {
        let line = self.contents.line;
        line.map_or(Self::NOWHERE, |line| line as i64 - 1)
    }

    #[func]
    fn case_to_show(&self) -> i64 {
        let case = self.contents.case_to_show;
        case.map_or(Self::NOWHERE, |case| case as i64)
    }

    #[func]
    fn is_missed(&self, case: u32) -> bool {
        self.contents.missed.contains(&(case as usize))
    }

    #[func]
    fn has_result(&self, case: u32) -> bool {
        self.contents.results.len() > case as usize
    }

    #[func]
    fn tally(&self, case: u32) -> PackedFloat64Array {
        self.contents.tallies[case as usize].numbers().into()
    }

    #[func]
    fn result_text(&self, case: u32) -> GString {
        self.contents.results[case as usize].as_str().into()
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Voice {
    #[var(no_set)]
    refusal: GString,
    contents: Option<Rc<speaking::Voice>>,
}

#[godot_api]
impl Voice {
    #[func]
    fn lowest_temperature() -> f64 {
        speaking::LOWEST_TEMPERATURE
    }

    #[func]
    fn highest_temperature() -> f64 {
        speaking::HIGHEST_TEMPERATURE
    }

    #[func]
    fn sample(&self, temperature: f64, seed: i64) -> Option<Gd<Speech>> {
        self.speak(temperature, seed, Occasion::Sample)
    }

    #[func]
    fn finale(&self, temperature: f64, seed: i64) -> Option<Gd<Speech>> {
        self.speak(temperature, seed, Occasion::Finale)
    }

    fn speak(&self, temperature: f64, seed: i64, occasion: Occasion) -> Option<Gd<Speech>> {
        let voice = Rc::clone(self.contents.as_ref()?);
        Some(Gd::from_object(Speech {
            contents: speaking::Speech::begin(voice, temperature, seed as u64, occasion),
        }))
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Speech {
    contents: speaking::Speech,
}

#[godot_api]
impl Speech {
    #[func]
    fn advance(&mut self) {
        self.contents.advance();
    }

    #[func]
    fn is_over(&self) -> bool {
        self.contents.is_over()
    }

    #[func]
    fn trouble(&self) -> GString {
        self.contents.trouble().unwrap_or_default().into()
    }

    #[func]
    fn names(&self) -> PackedStringArray {
        texts(self.contents.said().iter().map(|said| &said.name))
    }

    #[func]
    fn is_new(&self, place: u32) -> bool {
        self.contents.said()[place as usize].is_new
    }

    #[func]
    fn times(&self, place: u32) -> u32 {
        self.contents.said()[place as usize].times as u32
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct LoopRun {
    contents: training_loop::LoopRun,
}

#[godot_api]
impl LoopRun {
    #[func]
    fn step_names() -> PackedStringArray {
        texts(LoopStep::ALL.map(LoopStep::name))
    }

    #[func]
    fn step_title(step: GString) -> GString {
        loop_step(&step).map_or_else(GString::new, |step| step.title().into())
    }

    #[func]
    fn step_description(step: GString) -> GString {
        loop_step(&step).map_or_else(GString::new, |step| step.description().into())
    }

    #[func]
    fn message(&self) -> GString {
        self.contents.message.as_str().into()
    }

    #[func]
    fn is_solved(&self) -> bool {
        self.contents.is_solved
    }

    #[func]
    fn first_error_text(&self) -> GString {
        self.error_text(Some(self.contents.first_error))
    }

    #[func]
    fn first_error_share(&self) -> f64 {
        self.contents.share_of_worst(self.contents.first_error)
    }

    #[func]
    fn round_count(&self) -> u32 {
        self.contents.rounds.len() as u32
    }

    #[func]
    fn result_count(&self, round: u32) -> u32 {
        self.contents.rounds[round as usize].results.len() as u32
    }

    #[func]
    fn result_text(&self, round: u32, step: u32) -> GString {
        self.result(round, step).text().as_str().into()
    }

    #[func]
    fn result_note(&self, round: u32, step: u32) -> GString {
        self.result(round, step).note().as_str().into()
    }

    #[func]
    fn is_blame(&self, round: u32, step: u32) -> bool {
        self.result(round, step).is_blame()
    }

    #[func]
    fn is_stuck(&self, round: u32, step: u32) -> bool {
        self.result(round, step) == StepResult::NoGuess
    }

    #[func]
    fn has_error(&self, round: u32) -> bool {
        self.contents.rounds[round as usize].error.is_some()
    }

    #[func]
    fn round_error_text(&self, round: u32) -> GString {
        self.error_text(self.contents.rounds[round as usize].error)
    }

    #[func]
    fn round_error_share(&self, round: u32) -> f64 {
        let error = self.contents.rounds[round as usize].error;
        error.map_or(0.0, |error| self.contents.share_of_worst(error))
    }

    fn result(&self, round: u32, step: u32) -> StepResult {
        self.contents.rounds[round as usize].results[step as usize]
    }

    fn error_text(&self, error: Option<f64>) -> GString {
        error
            .map_or_else(|| NO_VALUE.to_owned(), training_loop::error_text)
            .as_str()
            .into()
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Board {
    wiring: board::Board,
    inputs: BTreeMap<NodeId, Value>,
    values: BTreeMap<Outlet, Value>,
    shapes: BTreeMap<Outlet, Shape>,
}

#[godot_api]
impl Board {
    #[constant]
    const NOTHING: i64 = -1;

    #[func]
    fn dial_limit() -> f64 {
        board::DIAL_LIMIT
    }

    #[func]
    fn with_one_dial() -> Gd<Self> {
        let mut wiring = board::Board::default();
        wiring.add_part(PartKind::Dial);
        Gd::from_object(Self {
            wiring,
            inputs: BTreeMap::new(),
            values: BTreeMap::new(),
            shapes: BTreeMap::new(),
        })
    }

    #[func]
    fn part_title(kind: GString) -> GString {
        part_kind(&kind).map_or_else(GString::new, |kind| kind.title().into())
    }

    #[func]
    fn input_nodes(&self) -> PackedInt32Array {
        self.wiring.inputs().map(|node| node.0 as i32).collect()
    }

    #[func]
    fn output_nodes(&self) -> PackedInt32Array {
        self.wiring.outputs().map(|node| node.0 as i32).collect()
    }

    #[func]
    fn part_nodes(&self) -> PackedInt32Array {
        self.wiring.parts().map(|(node, _)| node.0 as i32).collect()
    }

    #[func]
    fn title_of(&self, part: u32) -> GString {
        self.kind(part)
            .map_or_else(GString::new, |kind| kind.title().into())
    }

    #[func]
    fn is_built_by_player(&self, part: u32) -> bool {
        self.kind(part).is_some_and(PartKind::is_built_by_player)
    }

    #[func]
    fn neurons_side_by_side(&self, part: u32) -> u32 {
        self.kind(part)
            .map_or(0, |kind| kind.neurons_side_by_side() as u32)
    }

    #[func]
    fn has_dial_picture(&self, part: u32) -> bool {
        self.kind(part).is_some_and(PartKind::has_dial_picture)
    }

    #[func]
    fn dial_shades(&self, part: u32) -> PackedByteArray {
        let settings = self.wiring.dial_settings(NodeId(part));
        board::shades(settings).into()
    }

    #[func]
    fn input_names(&self, part: u32) -> PackedStringArray {
        texts(self.kind(part).map_or(&[][..], PartKind::input_names))
    }

    #[func]
    fn output_names(&self, part: u32) -> PackedStringArray {
        texts(self.kind(part).map_or(&[][..], PartKind::output_names))
    }

    #[func]
    fn dial_names(&self, part: u32) -> PackedStringArray {
        texts(self.kind(part).map_or(&[][..], PartKind::dial_names))
    }

    #[func]
    fn add_part(&mut self, kind: GString) -> i64 {
        let Some(kind) = part_kind(&kind) else {
            return Self::NOTHING;
        };
        let part = self.wiring.add_part(kind);
        self.settle();
        part.0.into()
    }

    #[func]
    fn dial_count(&self, part: u32) -> u32 {
        self.wiring.dial_settings(NodeId(part)).len() as u32
    }

    #[func]
    fn dial_count_text(&self, part: u32) -> GString {
        whole_number_text(f64::from(self.dial_count(part)))
            .as_str()
            .into()
    }

    #[func]
    fn setting_of(&self, part: u32, dial: u32) -> f64 {
        let settings = self.wiring.dial_settings(NodeId(part));
        settings.get(dial as usize).copied().unwrap_or_default()
    }

    #[func]
    fn setting_text(&self, part: u32, dial: u32) -> GString {
        number_text(self.setting_of(part, dial)).as_str().into()
    }

    #[func]
    fn turn_dial(&mut self, part: u32, dial: u32, towards: f64) {
        self.wiring.turn_dial(NodeId(part), dial as usize, towards);
        self.settle();
    }

    #[func]
    fn type_dial(&mut self, part: u32, dial: u32, text: GString) -> GString {
        let Some(setting) = typed_number(&text.to_string()) else {
            return "A dial needs a number, such as 2.5.".into();
        };
        if setting.abs() > board::DIAL_LIMIT {
            let limit = number_text(board::DIAL_LIMIT);
            return format!("A dial only goes from −{limit} to {limit}.")
                .as_str()
                .into();
        }
        self.turn_dial(part, dial, setting);
        GString::new()
    }

    #[func]
    fn remove_part(&mut self, part: u32) {
        self.wiring.remove_part(NodeId(part));
        self.settle();
    }

    #[func]
    fn add_wire(&mut self, source: u32, source_slot: u32, node: u32, slot: u32) -> GString {
        let source = outlet(source, source_slot);
        let attempt = self.wiring.connect(source, socket(node, slot));
        self.settle();
        match attempt {
            Ok(()) => GString::new(),
            Err(refusal) => refusal.to_string().as_str().into(),
        }
    }

    #[func]
    fn remove_wire(&mut self, node: u32, slot: u32) {
        self.wiring.disconnect(socket(node, slot));
        self.settle();
    }

    #[func]
    fn wire_source(&self, node: u32, slot: u32) -> i64 {
        self.wiring
            .source(socket(node, slot))
            .map_or(Self::NOTHING, |source| source.node.0.into())
    }

    #[func]
    fn wire_source_slot(&self, node: u32, slot: u32) -> i64 {
        self.wiring
            .source(socket(node, slot))
            .map_or(Self::NOTHING, |source| source.slot as i64)
    }

    #[func]
    fn input_count(&self, node: u32) -> u32 {
        self.wiring.input_count(NodeId(node)) as u32
    }

    #[func]
    fn carries_blame(&self, node: u32) -> bool {
        self.wiring.carries_blame(NodeId(node))
    }

    #[func]
    fn has_value(&self, node: u32, slot: u32) -> bool {
        self.values.contains_key(&outlet(node, slot))
    }

    #[func]
    fn value_text(&self, node: u32, slot: u32) -> GString {
        self.values
            .get(&outlet(node, slot))
            .map_or_else(|| NO_VALUE.into(), |value| value.text().as_str().into())
    }

    #[func]
    fn list_length(&self, node: u32, slot: u32) -> u32 {
        match self.shapes.get(&outlet(node, slot)) {
            Some(Shape::List(length)) => *length as u32,
            Some(Shape::Number) | None => 0,
        }
    }

    #[func]
    fn list_by_symbol(&self, node: u32, slot: u32) -> PackedStringArray {
        match self.values.get(&outlet(node, slot)) {
            Some(value) => texts(value.by_symbol()),
            None => {
                let symbols = 0..self.list_length(node, slot) as usize;
                texts(symbols.map(|symbol| format!("{} {NO_VALUE}", symbol_label(symbol))))
            }
        }
    }

    #[func]
    fn list_shares(&self, node: u32, slot: u32) -> PackedFloat64Array {
        let value = self.values.get(&outlet(node, slot));
        value.map_or_else(
            || vec![0.0; self.list_length(node, slot) as usize].into(),
            |value| value.shares_of_largest().into(),
        )
    }

    fn kind(&self, part: u32) -> Option<PartKind> {
        self.wiring.kind(NodeId(part))
    }

    fn settle(&mut self) {
        self.values = self.wiring.evaluate(&self.inputs);
        self.shapes = self.wiring.shapes().unwrap_or_default();
    }
}

fn outlet(node: u32, slot: u32) -> Outlet {
    Outlet {
        node: NodeId(node),
        slot: slot as usize,
    }
}

fn socket(node: u32, slot: u32) -> Socket {
    Socket {
        node: NodeId(node),
        slot: slot as usize,
    }
}

fn refusal_of(attempt: Result<(), String>) -> GString {
    attempt
        .err()
        .map_or_else(GString::new, |refusal| refusal.as_str().into())
}

fn optional_number_text(number: Option<f64>) -> GString {
    number.map_or_else(
        || NO_VALUE.into(),
        |number| number_text(number).as_str().into(),
    )
}

fn texts(lines: impl IntoIterator<Item = impl AsRef<str>>) -> PackedStringArray {
    lines
        .into_iter()
        .map(|line| GString::from(line.as_ref()))
        .collect()
}

fn strings(lines: &PackedStringArray) -> Vec<String> {
    lines.as_slice().iter().map(GString::to_string).collect()
}

fn pairs(places: &PackedVector2Array) -> Vec<Place> {
    let places = places.as_slice().iter();
    places.map(|place| (place.x, place.y)).collect()
}

fn vectors(places: &[Place]) -> PackedVector2Array {
    places.iter().map(|(x, y)| Vector2::new(*x, *y)).collect()
}

fn vector_of_mix(mix: Mix) -> Vector3 {
    let [left, top, right] = mix.map(|share| share as f32);
    Vector3::new(left, top, right)
}

fn points_to_plot(errors: &[f64]) -> PackedVector2Array {
    let Some(last) = errors.len().checked_sub(1) else {
        return PackedVector2Array::new();
    };
    let spacing = errors.len().div_ceil(MOST_PLOTTED_ERRORS);
    let shown = (0..last).step_by(spacing).chain([last]);
    vectors_on_curve(shown.map(|round| (round as f64, errors[round])))
}

fn vectors_on_curve(points: impl IntoIterator<Item = (f64, f64)>) -> PackedVector2Array {
    points
        .into_iter()
        .take_while(|(setting, error)| setting.is_finite() && error.is_finite())
        .map(|(setting, error)| Vector2::new(setting as f32, error as f32))
        .collect()
}

fn part_kind(name: &GString) -> Option<PartKind> {
    let kind = PartKind::from_name(&name.to_string());
    if kind.is_none() {
        godot_error!("There is no part called \"{name}\"");
    }
    kind
}

fn loop_step(name: &GString) -> Option<LoopStep> {
    let step = LoopStep::from_name(&name.to_string());
    if step.is_none() {
        godot_error!("There is no step called \"{name}\"");
    }
    step
}

fn loop_steps(names: &PackedStringArray) -> Vec<LoopStep> {
    names.as_slice().iter().filter_map(loop_step).collect()
}
