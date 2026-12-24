use serde::{Deserialize, Serialize};

use crate::board::{Board, NodeId, Outlet, PartKind, Socket};
use crate::dial_files::DialSet;

const MOST_DIALS_IN_THE_SAVE: usize = 1000;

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
    setting: Option<Setting>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Setting {
    One(f64),
    Several(Vec<f64>),
    InFile(DialSet),
}

impl Setting {
    fn of(settings: &[f64]) -> Option<Self> {
        match settings {
            [] => None,
            [only] => Some(Self::One(*only)),
            many if many.len() > MOST_DIALS_IN_THE_SAVE => Some(Self::InFile(DialSet::of(many))),
            several => Some(Self::Several(several.to_vec())),
        }
    }

    fn values(&self) -> &[f64] {
        match self {
            Self::One(only) => std::slice::from_ref(only),
            Self::Several(several) => several,
            Self::InFile(set) => set.settings(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    #[serde(default, skip_serializing_if = "is_first")]
    from_output: usize,
    from: Source,
    to: Target,
}

fn is_first(output: &usize) -> bool {
    *output == 0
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
                    setting: Setting::of(board.dial_settings(id)),
                })
                .collect(),
            wires: board
                .wires()
                .filter_map(|(source, socket)| {
                    let from = index_in(&inputs, source.node)
                        .map(Source::Input)
                        .or_else(|| index_in(&parts, source.node).map(Source::Part))?;
                    let to = index_in(&outputs, socket.node)
                        .map(Target::Output)
                        .or_else(|| {
                            index_in(&parts, socket.node).map(|index| Target::Part {
                                index,
                                slot: socket.slot,
                            })
                        })?;
                    Some(Wire {
                        from_output: source.slot,
                        from,
                        to,
                    })
                })
                .collect(),
        }
    }

    pub fn dial_sets(&self) -> impl Iterator<Item = &DialSet> {
        self.parts.iter().filter_map(|part| match &part.setting {
            Some(Setting::InFile(set)) => Some(set),
            _ => None,
        })
    }

    pub fn dial_sets_mut(&mut self) -> impl Iterator<Item = &mut DialSet> {
        self.parts
            .iter_mut()
            .filter_map(|part| match &mut part.setting {
                Some(Setting::InFile(set)) => Some(set),
                _ => None,
            })
    }

    pub fn put_missing_dials_at_0(&mut self) {
        for part in &mut self.parts {
            if let Some(Setting::InFile(set)) = &mut part.setting
                && set.settings().is_empty()
            {
                let dials = PartKind::from_name(&part.kind).map_or(0, PartKind::dial_count);
                *set = DialSet::of(&vec![0.0; dials]);
            }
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
            let kind = PartKind::from_name(&part.kind)?;
            let settings = part.setting.as_ref().map_or(&[][..], Setting::values);
            if settings.len() != kind.dial_count() || !settings.iter().all(|it| it.is_finite()) {
                return None;
            }
            let id = board.add_part(kind);
            board.set_dials(id, settings);
            parts.push(id);
            places.push(part.at);
        }
        for wire in &self.wires {
            let node = match wire.from {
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
            let source = Outlet {
                node,
                slot: wire.from_output,
            };
            board.connect(source, socket).ok()?;
        }
        Some((board, places))
    }
}
