use std::collections::BTreeMap;

use babbage_core::board::{self, NodeId, PartKind, Signal, Socket};
use babbage_core::number_text::number_text;
use godot::prelude::*;

struct BabbageExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BabbageExtension {}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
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
    fn add_input(&mut self, value: f64, is_blame: bool) -> i64 {
        let signal = if is_blame {
            Signal::Blame
        } else {
            Signal::Forward
        };
        let node = self.wiring.add_input(signal);
        self.inputs.insert(node, value);
        self.settle();
        node.0.into()
    }

    #[func]
    fn add_output(&mut self) -> i64 {
        self.wiring.add_output().0.into()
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

fn part_kind(name: &GString) -> Option<PartKind> {
    let kind = PartKind::from_name(&name.to_string());
    if kind.is_none() {
        godot_error!("There is no part called \"{name}\"");
    }
    kind
}
