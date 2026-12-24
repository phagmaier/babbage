use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use babbage_core::board::{Board, NodeId, Outlet, PartKind, Socket};
use babbage_core::campaign::Campaign;
use babbage_core::layout::Place;
use babbage_core::level::Level;
use babbage_core::training_loop::LoopStep;

const SAVE_IN_DATA_FOLDER: &str = "Babbage/progress.toml";
const COLUMN_WIDTH: f32 = 168.0;
const COLUMNS_LEFT: f32 = 24.0;
const ROW_HEIGHT: f32 = 124.0;
const ROWS_TOP: f32 = 56.0;
const TRAINING_PAUSE: Duration = Duration::from_millis(1);

type Wiring = fn(&mut Bench) -> Result<(), String>;

enum Solution {
    Wire(Wiring),
    Train(Wiring, TypedSettings),
    Order([LoopStep; 4]),
    Write(&'static str),
}

struct TypedSettings {
    step_size: &'static str,
    rounds: &'static str,
    seed: Option<&'static str>,
}

struct Lesson {
    label: &'static str,
    solution: Solution,
    gives: &'static [&'static str],
}

enum Route {
    EveryLevel,
    EveryChallenge,
}

#[derive(Clone, Copy)]
struct Columns {
    first: usize,
    after: usize,
}

struct Bench {
    board: Board,
    places: Vec<Place>,
    columns: BTreeMap<NodeId, Columns>,
    input_names: Vec<String>,
    output_names: Vec<String>,
}

const PICK_FROM_CHANCES: &str = "\
def pick(chances, roll):
    total = 0
    for letter in range(len(chances)):
        total = total + chances[letter]
        if roll < total:
            return letter
    return 0
";

const PICK_FROM_COUNTS: &str = "\
def pick(counts, roll):
    total = 0
    for letter in range(len(counts)):
        total = total + counts[letter]
        if roll * sum(counts) < total:
            return letter
    return 0
";

const MAKE_NAME: &str = "\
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

const LESSONS: [Lesson; 33] = [
    Lesson {
        label: "1.1",
        solution: Solution::Wire(one_dial),
        gives: &["Dial", "Multiply ×"],
    },
    Lesson {
        label: "1.2",
        solution: Solution::Wire(a_head_start),
        gives: &["Add +"],
    },
    Lesson {
        label: "1.3",
        solution: Solution::Wire(how_wrong),
        gives: &["Error"],
    },
    Lesson {
        label: "1.4",
        solution: Solution::Wire(the_whole_pile),
        gives: &["Average error"],
    },
    Lesson {
        label: "the challenge for 1.5 and 1.6",
        solution: Solution::Wire(vectors),
        gives: &["Several dials", "Total", "Dot", "Neuron"],
    },
    Lesson {
        label: "1.5",
        solution: Solution::Wire(more_clues),
        gives: &["Several dials"],
    },
    Lesson {
        label: "1.6",
        solution: Solution::Wire(bundles),
        gives: &["Total", "Dot", "Neuron"],
    },
    Lesson {
        label: "1.7",
        solution: Solution::Wire(tuned_neuron),
        gives: &[],
    },
    Lesson {
        label: "the challenge for 2.1 and 2.2",
        solution: Solution::Wire(slopes_and_steps),
        gives: &["Nudge", "Step"],
    },
    Lesson {
        label: "2.1",
        solution: Solution::Wire(which_way_is_down),
        gives: &["Nudge"],
    },
    Lesson {
        label: "2.2",
        solution: Solution::Wire(how_big_a_step),
        gives: &["Step"],
    },
    Lesson {
        label: "2.3",
        solution: Solution::Wire(pass_it_on),
        gives: &["Add, backward"],
    },
    Lesson {
        label: "2.4",
        solution: Solution::Wire(blame_the_inputs),
        gives: &["Multiply, backward"],
    },
    Lesson {
        label: "2.5",
        solution: Solution::Wire(where_blame_begins),
        gives: &["Error, backward"],
    },
    Lesson {
        label: "2.6",
        solution: Solution::Wire(the_chain),
        gives: &["Total, backward", "Neuron, backward"],
    },
    Lesson {
        label: "2.7",
        solution: Solution::Wire(two_roads),
        gives: &["Split, backward"],
    },
    Lesson {
        label: "2.8",
        solution: Solution::Order([
            LoopStep::Guess,
            LoopStep::Blame,
            LoopStep::Turn,
            LoopStep::Clear,
        ]),
        gives: &["Trainer"],
    },
    Lesson {
        label: "2.9",
        solution: Solution::Train(
            untuned_neuron,
            TypedSettings {
                step_size: "0.02",
                rounds: "3000",
                seed: None,
            },
        ),
        gives: &[],
    },
    Lesson {
        label: "2.10",
        solution: Solution::Train(
            the_bend,
            TypedSettings {
                step_size: "0.05",
                rounds: "2000",
                seed: Some("1"),
            },
        ),
        gives: &["Layer", "Bend"],
    },
    Lesson {
        label: "3.1",
        solution: Solution::Wire(letters_in),
        gives: &["Letter input"],
    },
    Lesson {
        label: "the challenge for 3.2 and 3.3",
        solution: Solution::Write(PICK_FROM_COUNTS),
        gives: &["Divide ÷", "Count table", "Picker"],
    },
    Lesson {
        label: "3.2",
        solution: Solution::Wire(what_comes_next),
        gives: &["Divide ÷", "Count table"],
    },
    Lesson {
        label: "3.3",
        solution: Solution::Write(PICK_FROM_CHANCES),
        gives: &["Picker"],
    },
    Lesson {
        label: "the challenge for 3.4 and 3.5",
        solution: Solution::Wire(surprise_and_entropy),
        gives: &["Surprise", "Entropy meter"],
    },
    Lesson {
        label: "3.4",
        solution: Solution::Wire(surprise),
        gives: &["Surprise"],
    },
    Lesson {
        label: "3.5",
        solution: Solution::Wire(the_best_possible_score),
        gives: &["Entropy meter"],
    },
    Lesson {
        label: "3.6",
        solution: Solution::Wire(scores_to_chances),
        gives: &["Softmax"],
    },
    Lesson {
        label: "3.7",
        solution: Solution::Wire(grade_the_guess),
        gives: &["Letter error"],
    },
    Lesson {
        label: "3.8",
        solution: Solution::Wire(blame_the_scores),
        gives: &["Subtract −", "Letter error, backward"],
    },
    Lesson {
        label: "3.9",
        solution: Solution::Train(
            one_letter_model,
            TypedSettings {
                step_size: "10",
                rounds: "11000",
                seed: None,
            },
        ),
        gives: &["Letter model"],
    },
    Lesson {
        label: "3.10",
        solution: Solution::Train(
            name_model,
            TypedSettings {
                step_size: "2",
                rounds: "700",
                seed: Some("1"),
            },
        ),
        gives: &["Name model"],
    },
    Lesson {
        label: "3.11",
        solution: Solution::Train(
            as_it_is,
            TypedSettings {
                step_size: "2",
                rounds: "150",
                seed: Some("1"),
            },
        ),
        gives: &["Test split"],
    },
    Lesson {
        label: "3.12",
        solution: Solution::Write(MAKE_NAME),
        gives: &["Babbage’s voice"],
    },
];

fn one_dial(bench: &mut Bench) -> Result<(), String> {
    let [seconds] = bench.inputs(["seconds"])?;
    let speed = bench.dial(2.5)?;
    let guess = bench.part(PartKind::Multiply, [seconds, speed])?;
    bench.deliver(guess, "guess")
}

fn a_head_start(bench: &mut Bench) -> Result<(), String> {
    let [seconds] = bench.inputs(["seconds"])?;
    let speed = bench.dial(1.5)?;
    let covered = bench.part(PartKind::Multiply, [seconds, speed])?;
    let start = bench.dial(4.0)?;
    let guess = bench.part(PartKind::Add, [covered, start])?;
    bench.deliver(guess, "guess")
}

fn how_wrong(bench: &mut Bench) -> Result<(), String> {
    let miss = bench.difference("guess", "answer")?;
    let error = bench.part(PartKind::Multiply, [miss, miss])?;
    bench.deliver(error, "error")
}

fn the_whole_pile(bench: &mut Bench) -> Result<(), String> {
    let example_a = bench.inputs(["guess A", "answer A"])?;
    let example_b = bench.inputs(["guess B", "answer B"])?;
    let error_a = bench.part(PartKind::Error, example_a)?;
    let error_b = bench.part(PartKind::Error, example_b)?;
    let total = bench.part(PartKind::Add, [error_a, error_b])?;
    let average = bench.scaled(total, 0.5)?;
    bench.deliver(average, "average error")
}

fn more_clues(bench: &mut Bench) -> Result<(), String> {
    let [sun, water, snails] = bench.inputs(["sun", "water", "snails"])?;
    let from_sun = bench.scaled(sun, 1.5)?;
    let from_water = bench.scaled(water, 0.7)?;
    let from_snails = bench.scaled(snails, -0.4)?;
    let from_two = bench.part(PartKind::Add, [from_sun, from_water])?;
    let guess = bench.part(PartKind::Add, [from_two, from_snails])?;
    bench.deliver(guess, "guess")
}

fn bundles(bench: &mut Bench) -> Result<(), String> {
    let dot = neuron_from_basic_parts(bench)?;
    bench.deliver(dot, "dot")
}

fn vectors(bench: &mut Bench) -> Result<(), String> {
    neuron_from_basic_parts(bench).map(|_| ())
}

fn neuron_from_basic_parts(bench: &mut Bench) -> Result<Outlet, String> {
    let [clues, dials, start] = bench.inputs(["clues", "dials", "start"])?;
    let products = bench.part(PartKind::Multiply, [clues, dials])?;
    let dot = bench.part(PartKind::Total, [products])?;
    let neuron = bench.part(PartKind::Add, [dot, start])?;
    bench.deliver(neuron, "neuron")?;
    Ok(dot)
}

fn tuned_neuron(bench: &mut Bench) -> Result<(), String> {
    neuron_with(bench, [1.7, -0.3, -0.6, 6.0])
}

fn untuned_neuron(bench: &mut Bench) -> Result<(), String> {
    neuron_with(bench, [0.0; 4])
}

fn neuron_with(bench: &mut Bench, settings: [f64; 4]) -> Result<(), String> {
    let [clues] = bench.inputs(["clues"])?;
    let guess = bench.part_with_dials(PartKind::Neuron, &settings, [clues])?;
    bench.deliver(guess, "guess")
}

fn which_way_is_down(bench: &mut Bench) -> Result<(), String> {
    let change = bench.difference("nudged error", "error")?;
    let slope = bench.scaled(change, 10.0)?;
    bench.deliver(slope, "slope")
}

fn how_big_a_step(bench: &mut Bench) -> Result<(), String> {
    let [setting, slope] = bench.inputs(["setting", "slope"])?;
    let step = bench.scaled(slope, -0.3)?;
    let next = bench.part(PartKind::Add, [setting, step])?;
    bench.deliver(next, "next setting")
}

fn slopes_and_steps(bench: &mut Bench) -> Result<(), String> {
    let clues = bench.inputs(["setting", "error", "nudged error"])?;
    let next = bench.part_with_dials(PartKind::SeveralDials, &[1.0, 3.0, -3.0], clues)?;
    bench.deliver(next, "next setting")
}

fn pass_it_on(bench: &mut Bench) -> Result<(), String> {
    let [incoming] = bench.inputs(["incoming blame"])?;
    bench.deliver(incoming, "blame for a")?;
    bench.deliver(incoming, "blame for b")
}

fn blame_the_inputs(bench: &mut Bench) -> Result<(), String> {
    let [a, b, incoming] = bench.inputs(["a", "b", "incoming blame"])?;
    let for_a = bench.part(PartKind::Multiply, [b, incoming])?;
    let for_b = bench.part(PartKind::Multiply, [a, incoming])?;
    bench.deliver(for_a, "blame for a")?;
    bench.deliver(for_b, "blame for b")
}

fn where_blame_begins(bench: &mut Bench) -> Result<(), String> {
    let miss = bench.difference("guess", "answer")?;
    let blame = bench.scaled(miss, 2.0)?;
    bench.deliver(blame, "blame for guess")
}

fn the_chain(bench: &mut Bench) -> Result<(), String> {
    let guess_and_answer = bench.inputs(["guess", "answer"])?;
    let [clues, dials] = bench.inputs(["clues", "dials"])?;
    let for_guess = bench.part(PartKind::ErrorBackward, guess_and_answer)?;
    let for_total = bench.part(PartKind::AddBackward, [for_guess])?;
    let for_products = bench.part(PartKind::TotalBackward, [for_total])?;
    let for_clues = bench.part(PartKind::MultiplyBackward, [clues, dials, for_products])?;
    bench.deliver(second_output_beside(for_clues), "blame for dials")?;
    bench.deliver(second_output_beside(for_total), "blame for start")
}

fn second_output_beside(first: Outlet) -> Outlet {
    Outlet { slot: 1, ..first }
}

fn two_roads(bench: &mut Bench) -> Result<(), String> {
    let road_a = bench.inputs(["clue A", "blame for guess A"])?;
    let road_b = bench.inputs(["clue B", "blame for guess B"])?;
    let from_a = bench.part(PartKind::Multiply, road_a)?;
    let from_b = bench.part(PartKind::Multiply, road_b)?;
    let blame = bench.part(PartKind::Add, [from_a, from_b])?;
    bench.deliver(blame, "blame for dial")
}

fn the_bend(bench: &mut Bench) -> Result<(), String> {
    let machine = [PartKind::Layer, PartKind::Bend, PartKind::Neuron];
    bench.chain("clues", &machine, "guess")
}

fn letters_in(bench: &mut Bench) -> Result<(), String> {
    let [letter] = bench.inputs(["letter"])?;
    let is_end = bench.part_with_dials(PartKind::Match, &[0.0], [letter])?;
    let is_a = bench.part_with_dials(PartKind::Match, &[1.0], [letter])?;
    let is_b = bench.part_with_dials(PartKind::Match, &[2.0], [letter])?;
    let list = bench.part(PartKind::Bundle, [is_end, is_a, is_b])?;
    bench.deliver(list, "list")
}

fn what_comes_next(bench: &mut Bench) -> Result<(), String> {
    let [letter] = bench.inputs(["letter"])?;
    let counts = bench.part(PartKind::Tally, [letter])?;
    let chances = bench.shares(counts)?;
    bench.deliver(chances, "chances")
}

fn surprise(bench: &mut Bench) -> Result<(), String> {
    let [chance] = bench.inputs(["chance"])?;
    let logarithm = bench.part(PartKind::Log, [chance])?;
    let surprise = bench.scaled(logarithm, -1.0)?;
    bench.deliver(surprise, "surprise")
}

fn the_best_possible_score(bench: &mut Bench) -> Result<(), String> {
    let [chances] = bench.inputs(["chances"])?;
    let surprises = bench.part(PartKind::Surprise, [chances])?;
    let average = bench.part(PartKind::Dot, [chances, surprises])?;
    bench.deliver(average, "average surprise")
}

fn surprise_and_entropy(bench: &mut Bench) -> Result<(), String> {
    let [chances] = bench.inputs(["chances"])?;
    let logarithms = bench.part(PartKind::Log, [chances])?;
    let below_zero = bench.part(PartKind::Dot, [chances, logarithms])?;
    let average = bench.scaled(below_zero, -1.0)?;
    bench.deliver(average, "average surprise")
}

fn scores_to_chances(bench: &mut Bench) -> Result<(), String> {
    let [scores] = bench.inputs(["scores"])?;
    let above_zero = bench.part(PartKind::Exp, [scores])?;
    let chances = bench.shares(above_zero)?;
    bench.deliver(chances, "chances")
}

fn grade_the_guess(bench: &mut Bench) -> Result<(), String> {
    let [chances, next_letter] = bench.inputs(["chances", "next letter"])?;
    let surprises = bench.part(PartKind::Surprise, [chances])?;
    let truth = bench.part(PartKind::LetterInput, [next_letter])?;
    let error = bench.part(PartKind::Dot, [surprises, truth])?;
    bench.deliver(error, "error")
}

fn blame_the_scores(bench: &mut Bench) -> Result<(), String> {
    let [scores, next_letter] = bench.inputs(["scores", "next letter"])?;
    let chances = bench.part(PartKind::Softmax, [scores])?;
    let truth = bench.part(PartKind::LetterInput, [next_letter])?;
    let blame = bench.part(PartKind::Subtract, [chances, truth])?;
    bench.deliver(blame, "blame for scores")
}

fn one_letter_model(bench: &mut Bench) -> Result<(), String> {
    let machine = [
        PartKind::LetterInput,
        PartKind::LetterLayer,
        PartKind::Softmax,
    ];
    bench.chain("letter", &machine, "chances")
}

fn name_model(bench: &mut Bench) -> Result<(), String> {
    let machine = [
        PartKind::ContextInput,
        PartKind::HiddenLayer,
        PartKind::Bend,
        PartKind::ScoreLayer,
        PartKind::Softmax,
    ];
    bench.chain("last letters", &machine, "chances")
}

fn as_it_is(_: &mut Bench) -> Result<(), String> {
    Ok(())
}

impl Bench {
    fn wired(campaign: &Campaign, index: usize, wiring: Wiring) -> Result<Self, String> {
        let level = level_at(campaign, index)?;
        let (board, places) = campaign.board(index);
        let mut bench = Self {
            board,
            places,
            columns: BTreeMap::new(),
            input_names: level.inputs.iter().map(|it| it.name.clone()).collect(),
            output_names: level.outputs.iter().map(|it| it.name.clone()).collect(),
        };
        wiring(&mut bench)?;
        let offered = campaign.parts_for(index);
        let missing = bench.board.parts().find(|(_, it)| !offered.contains(it));
        match missing {
            Some((_, kind)) => Err(format!("it needs {} and doesn’t offer it", kind.title())),
            None => Ok(bench),
        }
    }

    fn inputs<const COUNT: usize>(&self, names: [&str; COUNT]) -> Result<[Outlet; COUNT], String> {
        let mut found = [Outlet::from(NodeId(0)); COUNT];
        for (outlet, name) in found.iter_mut().zip(names) {
            let named = self.input_names.iter().position(|input| input == name);
            let node = named.and_then(|index| self.board.inputs().nth(index));
            *outlet = node
                .ok_or_else(|| format!("it has no input “{name}”"))?
                .into();
        }
        Ok(found)
    }

    fn dial(&mut self, setting: f64) -> Result<Outlet, String> {
        self.part_with_dials(PartKind::Dial, &[setting], [])
    }

    fn part<const COUNT: usize>(
        &mut self,
        kind: PartKind,
        sources: [Outlet; COUNT],
    ) -> Result<Outlet, String> {
        self.part_with_dials(kind, &[], sources)
    }

    fn part_with_dials<const COUNT: usize>(
        &mut self,
        kind: PartKind,
        settings: &[f64],
        sources: [Outlet; COUNT],
    ) -> Result<Outlet, String> {
        let node = self.board.add_part(kind);
        for (dial, setting) in settings.iter().enumerate() {
            self.board.turn_dial(node, dial, *setting);
        }
        for (slot, source) in sources.into_iter().enumerate() {
            self.connect(source, Socket { node, slot })?;
        }
        self.place(node, kind, &sources);
        Ok(node.into())
    }

    fn place(&mut self, part: NodeId, kind: PartKind, sources: &[Outlet]) {
        let columns_before = sources
            .iter()
            .filter_map(|source| self.columns.get(&source.node));
        let first = columns_before.map(|before| before.after).max().unwrap_or(1);
        let is_wide = kind.dial_count() > 1
            || kind == PartKind::Match
            || !kind.input_names().is_empty()
            || !kind.output_names().is_empty();
        let after = first + if is_wide { 2 } else { 1 };
        let above = |other: &&Columns| other.first < after && first < other.after;
        let row = self.columns.values().filter(above).count();
        self.columns.insert(part, Columns { first, after });
        self.places.push((
            COLUMNS_LEFT + first as f32 * COLUMN_WIDTH,
            ROWS_TOP + row as f32 * ROW_HEIGHT,
        ));
    }

    fn connect(&mut self, source: Outlet, socket: Socket) -> Result<(), String> {
        self.board
            .connect(source, socket)
            .map_err(|refusal| refusal.to_string())
    }

    fn deliver(&mut self, source: Outlet, name: &str) -> Result<(), String> {
        let named = self.output_names.iter().position(|output| output == name);
        let node = named
            .and_then(|index| self.board.outputs().nth(index))
            .ok_or_else(|| format!("it has no output “{name}”"))?;
        self.connect(source, Socket { node, slot: 0 })
    }

    fn scaled(&mut self, source: Outlet, setting: f64) -> Result<Outlet, String> {
        let dial = self.dial(setting)?;
        self.part(PartKind::Multiply, [source, dial])
    }

    fn difference(&mut self, amount: &str, taken_away: &str) -> Result<Outlet, String> {
        let [amount, taken_away] = self.inputs([amount, taken_away])?;
        let opposite = self.scaled(taken_away, -1.0)?;
        self.part(PartKind::Add, [amount, opposite])
    }

    fn shares(&mut self, amounts: Outlet) -> Result<Outlet, String> {
        let total = self.part(PartKind::Total, [amounts])?;
        self.part(PartKind::Divide, [amounts, total])
    }

    fn chain(&mut self, input: &str, kinds: &[PartKind], output: &str) -> Result<(), String> {
        let [mut last] = self.inputs([input])?;
        for kind in kinds {
            last = self.part(*kind, [last])?;
        }
        self.deliver(last, output)
    }
}

fn level_at(campaign: &Campaign, index: usize) -> Result<&Level, String> {
    campaign.stages[index]
        .level
        .as_deref()
        .map_err(ToString::to_string)
}

fn play(campaign: &mut Campaign, route: Route) -> Result<(), String> {
    let labels: Vec<String> = campaign.stages.iter().map(|it| it.label()).collect();
    let expected: Vec<&str> = LESSONS.iter().map(|lesson| lesson.label).collect();
    if labels != expected {
        return Err(format!(
            "the level files are {labels:?}, but there are solutions for {expected:?}"
        ));
    }
    for (index, lesson) in LESSONS.iter().enumerate() {
        let is_passed_over = match route {
            Route::EveryLevel => campaign.stages[index].skipped_labels().is_some(),
            Route::EveryChallenge => campaign.is_skipped(index),
        };
        if !is_passed_over {
            learn(campaign, index, lesson)
                .map_err(|reason| format!("{} can’t be solved: {reason}", lesson.label))?;
            println!("solved {}", lesson.label);
        }
    }
    Ok(())
}

fn learn(campaign: &mut Campaign, index: usize, lesson: &Lesson) -> Result<(), String> {
    level_at(campaign, index)?;
    if !campaign.is_open(index) {
        return Err("it is still locked".to_owned());
    }
    let known = campaign.toolbox_titles();
    let message = solve(campaign, index, &lesson.solution)?;
    if !campaign.is_solved(index) {
        return Err(message);
    }
    if let Some(problem) = &campaign.save_problem {
        return Err(problem.clone());
    }
    let mut gained = campaign.toolbox_titles();
    gained.retain(|title| !known.contains(title));
    if gained != lesson.gives {
        return Err(format!(
            "it should add {:?} to the toolbox, but it adds {gained:?}",
            lesson.gives
        ));
    }
    Ok(())
}

fn solve(campaign: &mut Campaign, index: usize, solution: &Solution) -> Result<String, String> {
    let of_another_kind = || "it isn’t the kind of level its solution is for".to_owned();
    match solution {
        Solution::Wire(wiring) => {
            let bench = Bench::wired(campaign, index, *wiring)?;
            let report = campaign.test(index, &bench.board, &bench.places);
            Ok(report.ok_or_else(of_another_kind)?.message)
        }
        Solution::Train(wiring, typed) => {
            let mut bench = Bench::wired(campaign, index, *wiring)?;
            let contest = level_at(campaign, index)?.contest.as_ref();
            let mut settings = contest.ok_or_else(of_another_kind)?.settings;
            settings.type_step_size(typed.step_size)?;
            settings.type_rounds(typed.rounds)?;
            if let Some(seed) = typed.seed {
                settings.start_from_typed_seed(seed, &mut bench.board)?;
            }
            let mut training = campaign.begin_training(index, &bench.board, settings)?;
            while !training.is_over() {
                training.advance(1.0);
                thread::sleep(TRAINING_PAUSE);
            }
            let result = campaign.end_training(index, &training, &bench.places);
            Ok(result.ok_or_else(of_another_kind)?.message)
        }
        Solution::Order(steps) => {
            let run = campaign.run_loop(index, steps);
            Ok(run.ok_or_else(of_another_kind)?.message)
        }
        Solution::Write(code) => {
            let mut trial = campaign.begin_code_trial(index, code)?;
            while !trial.is_over() {
                trial.advance();
            }
            Ok(campaign.end_code_trial(index, &trial).message)
        }
    }
}

fn level_files() -> Result<Vec<(String, String)>, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game/levels");
    let unreadable = |problem| format!("{}: {problem}", folder.display());
    let mut files = Vec::new();
    for entry in fs::read_dir(&folder).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".toml") {
            files.push((name, fs::read_to_string(entry.path()).map_err(unreadable)?));
        }
    }
    Ok(files)
}

fn open(save: PathBuf, files: &[(String, String)]) -> Campaign {
    let files = files.iter();
    Campaign::open(save, files.map(|(name, text)| (&**name, &**text)))
}

impl Route {
    fn read(argument: Option<&str>) -> Result<Self, String> {
        match argument {
            None => Ok(Self::EveryLevel),
            Some("challenges") => Ok(Self::EveryChallenge),
            Some(other) => Err(format!(
                "expected \"challenges\" or nothing, got \"{other}\""
            )),
        }
    }
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = arguments
        .first()
        .ok_or("name the folder to write the finished save to")?;
    let route = Route::read(arguments.get(1).map(String::as_str))?;
    let save = Path::new(folder).join(SAVE_IN_DATA_FOLDER);
    if save.exists() {
        return Err(format!("{} already exists", save.display()));
    }
    play(&mut open(save.clone(), &level_files()?), route)?;
    println!("wrote {}", save.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use tempfile::TempDir;

    const CHALLENGES: [&str; 4] = [
        "the challenge for 1.5 and 1.6",
        "the challenge for 2.1 and 2.2",
        "the challenge for 3.2 and 3.3",
        "the challenge for 3.4 and 3.5",
    ];
    const REPLACED: [&str; 8] = ["1.5", "1.6", "2.1", "2.2", "3.2", "3.3", "3.4", "3.5"];

    fn unsolved(campaign: &Campaign) -> Vec<String> {
        let stages = campaign.stages.iter().enumerate();
        stages
            .filter(|(index, _)| !campaign.is_solved(*index))
            .map(|(_, stage)| stage.label())
            .collect()
    }

    fn unsolved_after(route: Route) -> Vec<String> {
        let folder = TempDir::new().unwrap();
        let save = folder.path().join(SAVE_IN_DATA_FOLDER);
        let files = level_files().unwrap();
        let mut campaign = open(save.clone(), &files);
        assert_eq!(unsolved(&campaign).len(), LESSONS.len());
        play(&mut campaign, route).unwrap_or_else(|problem| panic!("{problem}"));
        drop(campaign);

        let campaign = open(save, &files);
        assert_eq!(campaign.notice, None);
        assert_eq!(campaign.voice().err(), None);
        unsolved(&campaign)
    }

    #[test]
    fn every_level_can_be_solved_in_order_with_the_parts_it_offers() {
        assert_eq!(unsolved_after(Route::EveryLevel), CHALLENGES);
    }

    #[test]
    fn the_skip_challenges_replace_their_levels_all_the_way_to_the_end() {
        assert_eq!(unsolved_after(Route::EveryChallenge), REPLACED);
    }

    #[test]
    fn a_part_missing_from_a_level_file_is_reported_with_its_level() {
        for (name, line, without_it, problem) in [
            (
                "1-01.toml",
                "unlocks = [\"dial\", \"multiply\"]",
                "unlocks = [\"dial\"]",
                "1.1 can’t be solved: it should add [\"Dial\", \"Multiply ×\"] to the toolbox, \
                 but it adds [\"Dial\"]",
            ),
            (
                "1-06.toml",
                "parts = [\"total\"]",
                "parts = []",
                "1.6 can’t be solved: it needs Total and doesn’t offer it",
            ),
        ] {
            let mut files = level_files().unwrap();
            let (_, text) = files.iter_mut().find(|(file, _)| file == name).unwrap();
            assert!(text.contains(line), "{name}");
            *text = text.replace(line, without_it);
            let folder = TempDir::new().unwrap();
            let mut campaign = open(folder.path().join(SAVE_IN_DATA_FOLDER), &files);
            assert_eq!(
                play(&mut campaign, Route::EveryLevel),
                Err(problem.to_owned())
            );
        }
    }
}
