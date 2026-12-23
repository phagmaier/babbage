use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const DIAL_LIMIT: f64 = 10.0;
const DIAL_STEPS_PER_UNIT: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Socket {
    pub node: NodeId,
    pub slot: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Forward,
    Blame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Dial,
    Multiply,
    Add,
    Error,
    AverageError,
    SeveralDials,
}

impl PartKind {
    const ALL: [Self; 6] = [
        Self::Dial,
        Self::Multiply,
        Self::Add,
        Self::Error,
        Self::AverageError,
        Self::SeveralDials,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dial => "dial",
            Self::Multiply => "multiply",
            Self::Add => "add",
            Self::Error => "error",
            Self::AverageError => "average_error",
            Self::SeveralDials => "several_dials",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Dial => "Dial",
            Self::Multiply => "Multiply ×",
            Self::Add => "Add +",
            Self::Error => "Error",
            Self::AverageError => "Average error",
            Self::SeveralDials => "Several dials",
        }
    }

    pub fn input_count(self) -> usize {
        match self {
            Self::Dial => 0,
            Self::Multiply | Self::Add | Self::Error => 2,
            Self::SeveralDials => 3,
            Self::AverageError => 4,
        }
    }

    pub fn input_names(self) -> &'static [&'static str] {
        match self {
            Self::Error => &["guess", "answer"],
            Self::AverageError => &["guess A", "answer A", "guess B", "answer B"],
            Self::Dial | Self::Multiply | Self::Add | Self::SeveralDials => &[],
        }
    }

    pub fn dial_count(self) -> usize {
        match self {
            Self::Dial => 1,
            Self::SeveralDials => 3,
            Self::Multiply | Self::Add | Self::Error | Self::AverageError => 0,
        }
    }

    pub fn is_built_by_player(self) -> bool {
        match self {
            Self::Error | Self::AverageError | Self::SeveralDials => true,
            Self::Dial | Self::Multiply | Self::Add => false,
        }
    }

    pub fn output(self, inputs: &[f64], dials: &[f64]) -> f64 {
        match self {
            Self::Dial => dials[0],
            Self::Multiply => inputs.iter().product(),
            Self::Add => inputs.iter().sum(),
            Self::Error => squared_error(inputs[0], inputs[1]),
            Self::AverageError => {
                let (examples, _) = inputs.as_chunks::<2>();
                let errors = examples
                    .iter()
                    .map(|[guess, answer]| squared_error(*guess, *answer));
                errors.sum::<f64>() / examples.len() as f64
            }
            Self::SeveralDials => inputs
                .iter()
                .zip(dials)
                .map(|(clue, dial)| clue * dial)
                .sum(),
        }
    }
}

fn squared_error(guess: f64, answer: f64) -> f64 {
    (guess - answer).powi(2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WiringError {
    Loop,
    NoSuchOutput,
    NoSuchInput,
}

impl fmt::Display for WiringError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Loop => "That would make a loop: the part would be waiting for its own answer.",
            Self::NoSuchOutput => "There is no output there to take a wire from.",
            Self::NoSuchInput => "There is no input there to connect to.",
        })
    }
}

impl std::error::Error for WiringError {}

#[derive(Clone, Copy)]
enum Node {
    Input(Signal),
    Output,
    Part(PartKind),
}

impl Node {
    fn input_count(self) -> usize {
        match self {
            Self::Input(_) => 0,
            Self::Output => 1,
            Self::Part(kind) => kind.input_count(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Board {
    nodes: BTreeMap<NodeId, Node>,
    wires: BTreeMap<Socket, NodeId>,
    dial_settings: BTreeMap<NodeId, Vec<f64>>,
    nodes_ever_added: u32,
}

impl Board {
    pub fn add_input(&mut self, signal: Signal) -> NodeId {
        self.add(Node::Input(signal))
    }

    pub fn add_output(&mut self) -> NodeId {
        self.add(Node::Output)
    }

    pub fn add_part(&mut self, kind: PartKind) -> NodeId {
        let part = self.add(Node::Part(kind));
        self.dial_settings
            .insert(part, vec![0.0; kind.dial_count()]);
        part
    }

    pub fn dial_settings(&self, part: NodeId) -> &[f64] {
        self.dial_settings.get(&part).map_or(&[], Vec::as_slice)
    }

    pub fn set_dial(&mut self, part: NodeId, dial: usize, setting: f64) {
        let settings = self.dial_settings.get_mut(&part);
        if let Some(current) = settings.and_then(|settings| settings.get_mut(dial)) {
            *current = setting;
        }
    }

    pub fn turn_dial(&mut self, part: NodeId, dial: usize, towards: f64) {
        let step = (towards * DIAL_STEPS_PER_UNIT).round() / DIAL_STEPS_PER_UNIT;
        self.set_dial(part, dial, step.clamp(-DIAL_LIMIT, DIAL_LIMIT));
    }

    pub fn remove_part(&mut self, part: NodeId) {
        if let Some(Node::Part(_)) = self.nodes.get(&part) {
            self.nodes.remove(&part);
            self.dial_settings.remove(&part);
            self.wires
                .retain(|socket, source| socket.node != part && *source != part);
        }
    }

    pub fn connect(&mut self, source: NodeId, socket: Socket) -> Result<(), WiringError> {
        if matches!(self.nodes.get(&source), None | Some(Node::Output)) {
            return Err(WiringError::NoSuchOutput);
        }
        if socket.slot >= self.input_count(socket.node) {
            return Err(WiringError::NoSuchInput);
        }
        if self.upstream(source).contains(&socket.node) {
            return Err(WiringError::Loop);
        }
        self.wires.insert(socket, source);
        Ok(())
    }

    pub fn disconnect(&mut self, socket: Socket) {
        self.wires.remove(&socket);
    }

    pub fn source(&self, socket: Socket) -> Option<NodeId> {
        self.wires.get(&socket).copied()
    }

    pub fn inputs(&self) -> impl Iterator<Item = NodeId> {
        self.nodes_where(|node| matches!(node, Node::Input(_)))
    }

    pub fn outputs(&self) -> impl Iterator<Item = NodeId> {
        self.nodes_where(|node| matches!(node, Node::Output))
    }

    pub fn parts(&self) -> impl Iterator<Item = (NodeId, PartKind)> {
        self.nodes.iter().filter_map(|(id, node)| match node {
            Node::Part(kind) => Some((*id, *kind)),
            Node::Input(_) | Node::Output => None,
        })
    }

    pub fn kind(&self, part: NodeId) -> Option<PartKind> {
        match self.nodes.get(&part)? {
            Node::Part(kind) => Some(*kind),
            Node::Input(_) | Node::Output => None,
        }
    }

    pub fn wires(&self) -> impl Iterator<Item = (NodeId, Socket)> {
        self.wires.iter().map(|(socket, source)| (*source, *socket))
    }

    pub fn part_count(&self) -> usize {
        self.parts().count()
    }

    pub fn input_count(&self, node: NodeId) -> usize {
        self.nodes.get(&node).map_or(0, |node| node.input_count())
    }

    pub fn carries_blame(&self, node: NodeId) -> bool {
        self.upstream(node)
            .iter()
            .any(|id| matches!(self.nodes.get(id), Some(Node::Input(Signal::Blame))))
    }

    pub fn evaluate(&self, inputs: &BTreeMap<NodeId, f64>) -> BTreeMap<NodeId, f64> {
        let mut settled = BTreeMap::new();
        for node in self.nodes.keys() {
            self.settle(*node, inputs, &mut settled);
        }
        settled
            .into_iter()
            .filter_map(|(node, value)| Some((node, value?)))
            .collect()
    }

    fn settle(
        &self,
        id: NodeId,
        inputs: &BTreeMap<NodeId, f64>,
        settled: &mut BTreeMap<NodeId, Option<f64>>,
    ) -> Option<f64> {
        if let Some(value) = settled.get(&id) {
            return *value;
        }
        let node = self.nodes[&id];
        let arriving: Option<Vec<f64>> = self
            .sources(id, node)
            .map(|source| self.settle(source?, inputs, settled))
            .collect();
        let value = match node {
            Node::Input(_) => inputs.get(&id).copied(),
            Node::Output => arriving.map(|values| values[0]),
            Node::Part(kind) => arriving.map(|values| kind.output(&values, self.dial_settings(id))),
        };
        settled.insert(id, value);
        value
    }

    fn upstream(&self, start: NodeId) -> BTreeSet<NodeId> {
        let mut found = BTreeSet::new();
        let mut waiting = vec![start];
        while let Some(id) = waiting.pop() {
            if let Some(node) = self.nodes.get(&id)
                && found.insert(id)
            {
                waiting.extend(self.sources(id, *node).flatten());
            }
        }
        found
    }

    fn sources(&self, id: NodeId, node: Node) -> impl Iterator<Item = Option<NodeId>> {
        (0..node.input_count()).map(move |slot| self.source(Socket { node: id, slot }))
    }

    fn nodes_where(&self, matches: fn(&Node) -> bool) -> impl Iterator<Item = NodeId> {
        self.nodes
            .iter()
            .filter(move |(_, node)| matches(node))
            .map(|(id, _)| *id)
    }

    fn add(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.nodes_ever_added);
        self.nodes_ever_added += 1;
        self.nodes.insert(id, node);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Example {
        board: Board,
        a: NodeId,
        blame: NodeId,
        blame_for_b: NodeId,
        inputs: BTreeMap<NodeId, f64>,
    }

    fn example() -> Example {
        let mut board = Board::default();
        let a = board.add_input(Signal::Forward);
        let blame = board.add_input(Signal::Blame);
        let blame_for_b = board.add_output();
        Example {
            board,
            a,
            blame,
            blame_for_b,
            inputs: BTreeMap::from([(a, 3.0), (blame, 2.0)]),
        }
    }

    fn socket(node: NodeId, slot: usize) -> Socket {
        Socket { node, slot }
    }

    impl Example {
        fn wire(&mut self, source: NodeId, node: NodeId, slot: usize) {
            self.board.connect(source, socket(node, slot)).unwrap();
        }

        fn value(&self, node: NodeId) -> Option<f64> {
            self.board.evaluate(&self.inputs).get(&node).copied()
        }
    }

    #[test]
    fn values_pass_through_parts_to_the_outputs() {
        let mut example = example();
        let product = example.board.add_part(PartKind::Multiply);
        let sum = example.board.add_part(PartKind::Add);
        example.wire(example.a, product, 0);
        example.wire(example.blame, product, 1);
        example.wire(product, sum, 0);
        example.wire(example.a, sum, 1);
        example.wire(sum, example.blame_for_b, 0);
        assert_eq!(example.value(product), Some(6.0));
        assert_eq!(example.value(example.blame_for_b), Some(9.0));
    }

    #[test]
    fn a_part_has_no_value_until_every_input_is_wired() {
        let mut example = example();
        let product = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, product, 0);
        example.wire(product, example.blame_for_b, 0);
        assert_eq!(example.value(product), None);
        assert_eq!(example.value(example.blame_for_b), None);
    }

    #[test]
    fn a_dial_sends_out_its_setting_and_stays_within_reach() {
        let mut example = example();
        let dial = example.board.add_part(PartKind::Dial);
        example.wire(dial, example.blame_for_b, 0);
        assert_eq!(example.value(example.blame_for_b), Some(0.0));
        for (towards, setting) in [(2.5, 2.5), (-1.2345, -1.23), (0.1 + 0.2, 0.3), (99.0, 10.0)] {
            example.board.turn_dial(dial, 0, towards);
            assert_eq!(example.value(example.blame_for_b), Some(setting));
        }
        example.board.turn_dial(example.a, 0, 4.0);
        assert!(example.board.dial_settings(example.a).is_empty());
        assert_eq!(
            example.board.connect(example.a, socket(dial, 0)),
            Err(WiringError::NoSuchInput)
        );
    }

    #[test]
    fn each_dial_in_a_part_multiplies_its_own_input() {
        let mut example = example();
        let part = example.board.add_part(PartKind::SeveralDials);
        for (slot, source) in [example.a, example.blame, example.a]
            .into_iter()
            .enumerate()
        {
            example.wire(source, part, slot);
        }
        for (dial, setting) in [1.5, -2.0, 0.25].into_iter().enumerate() {
            example.board.turn_dial(part, dial, setting);
        }
        assert_eq!(
            example.value(part),
            Some(3.0 * 1.5 - 2.0 * 2.0 + 3.0 * 0.25)
        );
        example.board.turn_dial(part, 3, 9.0);
        assert_eq!(example.board.dial_settings(part), [1.5, -2.0, 0.25]);
    }

    #[test]
    fn a_second_wire_into_an_input_replaces_the_first() {
        let mut example = example();
        example.wire(example.a, example.blame_for_b, 0);
        example.wire(example.blame, example.blame_for_b, 0);
        assert_eq!(example.value(example.blame_for_b), Some(2.0));
        example.board.disconnect(socket(example.blame_for_b, 0));
        assert_eq!(example.value(example.blame_for_b), None);
    }

    #[test]
    fn one_output_feeds_many_inputs() {
        let mut example = example();
        let square = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, square, 0);
        example.wire(example.a, square, 1);
        example.wire(example.a, example.blame_for_b, 0);
        assert_eq!(example.value(square), Some(9.0));
        assert_eq!(example.value(example.blame_for_b), Some(3.0));
    }

    #[test]
    fn a_loop_is_refused_and_leaves_the_wiring_alone() {
        let mut example = example();
        let first = example.board.add_part(PartKind::Add);
        let second = example.board.add_part(PartKind::Add);
        example.wire(example.a, first, 0);
        example.wire(first, second, 0);
        for source in [first, second] {
            let refusal = example.board.connect(source, socket(first, 0));
            assert_eq!(refusal, Err(WiringError::Loop));
        }
        assert_eq!(example.board.source(socket(first, 0)), Some(example.a));
        assert!(WiringError::Loop.to_string().contains("loop"));
    }

    #[test]
    fn wires_need_a_real_output_and_a_real_input() {
        let mut example = example();
        let part = example.board.add_part(PartKind::Add);
        let attempts = [
            (
                example.blame_for_b,
                socket(part, 0),
                WiringError::NoSuchOutput,
            ),
            (example.a, socket(part, 2), WiringError::NoSuchInput),
            (
                example.a,
                socket(example.blame, 0),
                WiringError::NoSuchInput,
            ),
        ];
        for (source, socket, refusal) in attempts {
            assert_eq!(example.board.connect(source, socket), Err(refusal));
        }
    }

    #[test]
    fn removing_a_part_removes_its_wires_and_never_reuses_its_id() {
        let mut example = example();
        let part = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, part, 0);
        example.wire(part, example.blame_for_b, 0);
        example.board.remove_part(part);
        assert_eq!(example.board.source(socket(part, 0)), None);
        assert_eq!(example.board.source(socket(example.blame_for_b, 0)), None);
        assert_ne!(example.board.add_part(PartKind::Multiply), part);
    }

    #[test]
    fn the_levels_own_inputs_and_outputs_cannot_be_removed() {
        let mut example = example();
        example.wire(example.a, example.blame_for_b, 0);
        example.board.remove_part(example.a);
        example.board.remove_part(example.blame_for_b);
        assert_eq!(example.value(example.blame_for_b), Some(3.0));
    }

    #[test]
    fn anything_fed_by_blame_carries_blame() {
        let mut example = example();
        let product = example.board.add_part(PartKind::Multiply);
        example.wire(example.a, product, 0);
        assert!(!example.board.carries_blame(product));
        example.wire(example.blame, product, 1);
        example.wire(product, example.blame_for_b, 0);
        assert!(example.board.carries_blame(example.blame_for_b));
        assert!(!example.board.carries_blame(example.a));
    }

    #[test]
    fn a_long_chain_of_doubled_wires_settles_quickly() {
        let mut example = example();
        let mut last = example.a;
        for _ in 0..200 {
            let double = example.board.add_part(PartKind::Add);
            example.wire(last, double, 0);
            example.wire(last, double, 1);
            last = double;
        }
        assert_eq!(example.value(last), Some(3.0 * 2f64.powi(200)));
        assert!(!example.board.carries_blame(last));
    }
}
