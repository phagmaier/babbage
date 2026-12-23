use serde::{Deserialize, Serialize};

use crate::board::{Board, NodeId, PartKind, Socket};

pub type Place = (f32, f32);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    parts: Vec<PlacedPart>,
    wires: Vec<Wire>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacedPart {
    kind: String,
    at: Place,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    setting: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    from: Source,
    to: Target,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Input(usize),
    Part(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Target {
    Output(usize),
    Part { index: usize, slot: usize },
}

impl Layout {
    pub fn of(board: &Board, places: &[Place]) -> Self {
        let inputs: Vec<NodeId> = board.inputs().collect();
        let outputs: Vec<NodeId> = board.outputs().collect();
        let parts: Vec<NodeId> = board.parts().map(|(id, _)| id).collect();
        let index_in = |nodes: &[NodeId], id| nodes.iter().position(|node| *node == id);
        Self {
            parts: board
                .parts()
                .enumerate()
                .map(|(index, (id, kind))| PlacedPart {
                    kind: kind.name().to_owned(),
                    at: places.get(index).copied().unwrap_or_default(),
                    setting: board.dial_setting(id),
                })
                .collect(),
            wires: board
                .wires()
                .filter_map(|(source, socket)| {
                    let from = index_in(&inputs, source)
                        .map(Source::Input)
                        .or_else(|| index_in(&parts, source).map(Source::Part))?;
                    let to = index_in(&outputs, socket.node)
                        .map(Target::Output)
                        .or_else(|| {
                            index_in(&parts, socket.node).map(|index| Target::Part {
                                index,
                                slot: socket.slot,
                            })
                        })?;
                    Some(Wire { from, to })
                })
                .collect(),
        }
    }

    pub fn restore(&self, mut board: Board) -> Option<(Board, Vec<Place>)> {
        let inputs: Vec<NodeId> = board.inputs().collect();
        let outputs: Vec<NodeId> = board.outputs().collect();
        let mut parts = Vec::new();
        let mut places = Vec::new();
        for part in &self.parts {
            let (x, y) = part.at;
            if !(x.is_finite() && y.is_finite()) {
                return None;
            }
            let id = board.add_part(PartKind::from_name(&part.kind)?);
            match (board.dial_setting(id), part.setting) {
                (Some(_), Some(setting)) if setting.is_finite() => board.set_dial(id, setting),
                (None, None) => {}
                _ => return None,
            }
            parts.push(id);
            places.push(part.at);
        }
        for wire in &self.wires {
            let source = match wire.from {
                Source::Input(index) => *inputs.get(index)?,
                Source::Part(index) => *parts.get(index)?,
            };
            let socket = match wire.to {
                Target::Output(index) => Socket {
                    node: *outputs.get(index)?,
                    slot: 0,
                },
                Target::Part { index, slot } => Socket {
                    node: *parts.get(index)?,
                    slot,
                },
            };
            board.connect(source, socket).ok()?;
        }
        Some((board, places))
    }
}
