use std::collections::BTreeMap;

use babbage_core::board::{self, NodeId, PartKind, Socket};
use babbage_core::level;
use babbage_core::number_text::number_text;
use godot::prelude::*;

struct BabbageExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BabbageExtension {}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct LevelFile {
    #[var(no_set)]
    problem: GString,
    #[var(no_set)]
    level: Option<Gd<Level>>,
}

#[godot_api]
impl LevelFile {
    #[func]
    fn read(file_name: GString, text: GString) -> Gd<Self> {
        let outcome = level::Level::parse(&file_name.to_string(), &text.to_string());
        Gd::from_object(match outcome {
            Ok(contents) => Self {
                problem: GString::new(),
                level: Some(Gd::from_object(Level { contents })),
            },
            Err(problem) => Self {
                problem: problem.to_string().as_str().into(),
                level: None,
            },
        })
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Level {
    contents: level::Level,
}

#[godot_api]
impl Level {
    #[func]
    fn title(&self) -> GString {
        self.contents.title.as_str().into()
    }

    #[func]
    fn story(&self) -> PackedStringArray {
        texts(&self.contents.story)
    }

    #[func]
    fn goal(&self) -> GString {
        self.contents.goal.as_str().into()
    }

    #[func]
    fn hints(&self) -> PackedStringArray {
        texts(&self.contents.hints)
    }

    #[func]
    fn parts(&self) -> PackedStringArray {
        texts(self.contents.parts.iter().map(|kind| kind.name()))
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
    fn visible_cases(&self) -> i64 {
        self.contents.visible_cases() as i64
    }

    #[func]
    fn case_text(&self, case: u32) -> GString {
        self.contents.case_text(case as usize).as_str().into()
    }

    #[func]
    fn empty_board(&self) -> Gd<Board> {
        Gd::from_object(Board {
            wiring: self.contents.empty_board(),
            inputs: BTreeMap::new(),
            values: BTreeMap::new(),
        })
    }

    #[func]
    fn show_case(&self, mut board: Gd<Board>, case: u32) {
        let mut board = board.bind_mut();
        board.inputs = self.contents.values_on(&board.wiring, case as usize);
        board.settle();
    }

    #[func]
    fn test(&self, board: Gd<Board>) -> Gd<Report> {
        let report = self.contents.test(&board.bind().wiring);
        Gd::from_object(Report {
            message: report.message.as_str().into(),
            missed: report.missed.iter().map(|case| *case as i32).collect(),
        })
    }
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Report {
    #[var(no_set)]
    message: GString,
    #[var(no_set)]
    missed: PackedInt32Array,
}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Board {
    wiring: board::Board,
    inputs: BTreeMap<NodeId, f64>,
    values: BTreeMap<NodeId, f64>,
}

#[godot_api]
impl Board {
    #[constant]
    const NOTHING: i64 = -1;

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
    fn add_part(&mut self, kind: GString) -> i64 {
        part_kind(&kind).map_or(Self::NOTHING, |kind| self.wiring.add_part(kind).0.into())
    }

    #[func]
    fn remove_part(&mut self, part: u32) {
        self.wiring.remove_part(NodeId(part));
        self.settle();
    }

    #[func]
    fn add_wire(&mut self, source: u32, node: u32, slot: u32) -> GString {
        let attempt = self.wiring.connect(NodeId(source), socket(node, slot));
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
            .map_or(Self::NOTHING, |source| source.0.into())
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
    fn has_value(&self, node: u32) -> bool {
        self.values.contains_key(&NodeId(node))
    }

    #[func]
    fn value_text(&self, node: u32) -> GString {
        self.values
            .get(&NodeId(node))
            .map_or_else(|| "–".into(), |value| number_text(*value).as_str().into())
    }

    fn settle(&mut self) {
        self.values = self.wiring.evaluate(&self.inputs);
    }
}

fn socket(node: u32, slot: u32) -> Socket {
    Socket {
        node: NodeId(node),
        slot: slot as usize,
    }
}

fn texts(lines: impl IntoIterator<Item = impl AsRef<str>>) -> PackedStringArray {
    lines
        .into_iter()
        .map(|line| GString::from(line.as_ref()))
        .collect()
}

fn part_kind(name: &GString) -> Option<PartKind> {
    let kind = PartKind::from_name(&name.to_string());
    if kind.is_none() {
        godot_error!("There is no part called \"{name}\"");
    }
    kind
}
