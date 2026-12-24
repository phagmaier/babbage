use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::parser::{Action, Comparison, Expression, Function, Kind, Operator, Statement, Target};
use super::{Answer, CodeValue, Mistake, Supplied, Supplier};
use crate::number_text::{number_text, whole_number_text};

const MOST_STEPS: usize = 1_000_000;
const MOST_ITEMS: usize = 100_000;
const DEEPEST_RUN: usize = 300;
const DEEPEST_LIST: usize = 20;
const LARGEST_COUNTED_OUT: f64 = 1e15;
const ROUNDS_WORTH_BLAMING: usize = 1_000;
const BUILT_IN: [&str; 8] = [
    "abs",
    "enumerate",
    "int",
    "len",
    "max",
    "min",
    "range",
    "sum",
];

type Functions = BTreeMap<String, Function>;
type Names = Vec<Option<Held>>;

#[derive(Clone, Debug)]
enum Held {
    Nothing,
    Truth(bool),
    Number(f64),
    Text(Arc<[char]>),
    List(usize),
}

impl Held {
    fn kind(&self) -> &'static str {
        match self {
            Self::Nothing => "None",
            Self::Truth(_) => "True or False",
            Self::Number(_) => "a number",
            Self::Text(_) => "text",
            Self::List(_) => "a list",
        }
    }
}

enum Flow {
    Onward,
    Break,
    Continue,
    Return(Held),
}

struct Loop {
    line: usize,
    rounds: usize,
}

struct Run<'a> {
    functions: &'a Functions,
    lists: Vec<Vec<Held>>,
    steps: usize,
    depth: usize,
    waiting: usize,
    loops: Vec<Loop>,
    supplier: &'a mut dyn Supplier,
}

pub fn call(
    functions: &Functions,
    name: &str,
    inputs: &[CodeValue],
    supplier: &mut dyn Supplier,
) -> Result<Answer, Mistake> {
    let Some(function) = functions.get(name) else {
        return Err(Mistake {
            line: None,
            message: format!("There is no function called “{name}”. Start one with “def {name}”."),
        });
    };
    let mut run = Run {
        functions,
        lists: Vec::new(),
        steps: 0,
        depth: 0,
        waiting: 0,
        loops: Vec::new(),
        supplier,
    };
    let inputs = inputs.iter().map(|input| run.take_in(input)).collect();
    let result = run.call_function(name, function, inputs, function.line)?;
    let value = run.hand_out(&result, function.line, 0)?;
    Ok(Answer {
        value,
        steps: run.steps,
    })
}

fn values_text(count: usize) -> String {
    match count {
        0 => "no values".to_owned(),
        1 => "1 value".to_owned(),
        _ => format!("{count} values"),
    }
}

fn check_input_count(name: &str, wanted: usize, given: usize, line: usize) -> Result<(), Mistake> {
    if given == wanted {
        return Ok(());
    }
    let [wanted, given] = [wanted, given].map(values_text);
    let message = format!("“{name}” takes {wanted}, but it is given {given}.");
    Err(Mistake::at(line, message))
}

impl<'a> Run<'a> {
    fn take_in(&mut self, value: &CodeValue) -> Held {
        match value {
            CodeValue::Nothing => Held::Nothing,
            CodeValue::Truth(truth) => Held::Truth(*truth),
            CodeValue::Number(number) => Held::Number(*number),
            CodeValue::Text(text) => Held::Text(text.chars().collect()),
            CodeValue::List(items) => {
                let items = items.iter().map(|item| self.take_in(item)).collect();
                self.add_list(items)
            }
        }
    }

    fn hand_out(&mut self, held: &Held, line: usize, level: usize) -> Result<CodeValue, Mistake> {
        self.step(1, line)?;
        Ok(match held {
            Held::Nothing => CodeValue::Nothing,
            Held::Truth(truth) => CodeValue::Truth(*truth),
            Held::Number(number) => CodeValue::Number(*number),
            Held::Text(letters) => {
                self.step(letters.len(), line)?;
                CodeValue::Text(letters.iter().collect())
            }
            Held::List(list) => {
                check_list_level(level, line)?;
                let mut items = Vec::new();
                for index in 0..self.lists[*list].len() {
                    let item = self.lists[*list][index].clone();
                    items.push(self.hand_out(&item, line, level + 1)?);
                }
                CodeValue::List(items)
            }
        })
    }

    fn add_list(&mut self, items: Vec<Held>) -> Held {
        self.lists.push(items);
        Held::List(self.lists.len() - 1)
    }

    fn step(&mut self, steps: usize, line: usize) -> Result<(), Mistake> {
        self.steps = self.steps.saturating_add(steps);
        if self.steps <= MOST_STEPS {
            return Ok(());
        }
        let busiest = self.loops.iter().max_by_key(|it| it.rounds);
        Err(match busiest {
            Some(it) if it.rounds >= ROUNDS_WORTH_BLAMING => Mistake::at(
                it.line,
                format!(
                    "This loop had started round {} and was still going, so the code was stopped. \
                     Check that something ends it.",
                    whole_number_text(it.rounds as f64)
                ),
            ),
            _ => Mistake::at(
                line,
                format!(
                    "The code was still running here after {} steps, so it was stopped.",
                    whole_number_text(MOST_STEPS as f64)
                ),
            ),
        })
    }

    fn check_size(&self, size: f64, unit: &str, line: usize) -> Result<(), Mistake> {
        if size <= MOST_ITEMS as f64 {
            return Ok(());
        }
        let whole = if size < LARGEST_COUNTED_OUT {
            whole_number_text(size)
        } else {
            "far too many".to_owned()
        };
        let kind = if unit == "letters" { "text" } else { "a list" };
        let most = whole_number_text(MOST_ITEMS as f64);
        let message = format!("This would make {kind} with {whole} {unit}. The most is {most}.");
        Err(Mistake::at(line, message))
    }

    fn make_room(&mut self, size: f64, unit: &str, line: usize) -> Result<(), Mistake> {
        self.check_size(size, unit, line)?;
        self.step(size as usize, line)
    }

    fn go_deeper(&mut self, line: usize) -> Result<(), Mistake> {
        self.depth += 1;
        if self.depth <= DEEPEST_RUN {
            return Ok(());
        }
        let message = format!(
            "Functions kept calling functions until {} were waiting for each other, so the code \
             was stopped. Check that a function that calls itself stops at some point.",
            self.waiting
        );
        Err(Mistake::at(line, message))
    }

    fn call_function(
        &mut self,
        name: &str,
        function: &'a Function,
        inputs: Vec<Held>,
        line: usize,
    ) -> Result<Held, Mistake> {
        check_input_count(name, function.inputs, inputs.len(), line)?;
        self.waiting += 1;
        self.go_deeper(line)?;
        self.step(function.names.len(), line)?;
        let mut names: Names = inputs.into_iter().map(Some).collect();
        names.resize_with(function.names.len(), || None);
        let flow = self.run_all(&function.body, function, &mut names)?;
        self.depth -= 1;
        self.waiting -= 1;
        Ok(match flow {
            Flow::Return(value) => value,
            Flow::Onward | Flow::Break | Flow::Continue => Held::Nothing,
        })
    }

    fn run_all(
        &mut self,
        statements: &'a [Statement],
        function: &'a Function,
        names: &mut Names,
    ) -> Result<Flow, Mistake> {
        for statement in statements {
            self.go_deeper(statement.line)?;
            self.step(1, statement.line)?;
            let flow = self.run_one(statement, function, names)?;
            self.depth -= 1;
            if !matches!(flow, Flow::Onward) {
                return Ok(flow);
            }
        }
        Ok(Flow::Onward)
    }

    fn run_one(
        &mut self,
        statement: &'a Statement,
        function: &'a Function,
        names: &mut Names,
    ) -> Result<Flow, Mistake> {
        let line = statement.line;
        match &statement.action {
            Action::Pass => {}
            Action::Break => return Ok(Flow::Break),
            Action::Continue => return Ok(Flow::Continue),
            Action::Return(None) => return Ok(Flow::Return(Held::Nothing)),
            Action::Return(Some(value)) => {
                return Ok(Flow::Return(self.work_out(value, function, names)?));
            }
            Action::WorkOut(value) => {
                self.work_out(value, function, names)?;
            }
            Action::Store { targets, value } => {
                let value = self.work_out(value, function, names)?;
                self.store_all(targets, value, function, names, line)?;
            }
            Action::Change {
                target,
                operator,
                value,
            } => self.change(target, *operator, value, function, names, line)?,
            Action::Choose {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    let condition = self.work_out(condition, function, names)?;
                    if self.is_true(&condition) {
                        return self.run_all(body, function, names);
                    }
                }
                return self.run_all(otherwise, function, names);
            }
            Action::While { condition, body } => {
                self.loops.push(Loop { line, rounds: 0 });
                loop {
                    let condition = self.work_out(condition, function, names)?;
                    if !self.is_true(&condition) {
                        break;
                    }
                    match self.go_around(body, function, names)? {
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(self.leave_loop(Flow::Return(value))),
                        Flow::Onward | Flow::Continue => {}
                    }
                }
                self.leave_loop(Flow::Onward);
            }
            Action::For {
                targets,
                items,
                body,
            } => {
                let items = self.work_out(items, function, names)?;
                self.loops.push(Loop { line, rounds: 0 });
                let mut index = 0;
                while let Some(item) = self.item_at(&items, index, line)? {
                    index += 1;
                    self.store_all(targets, item, function, names, line)?;
                    match self.go_around(body, function, names)? {
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(self.leave_loop(Flow::Return(value))),
                        Flow::Onward | Flow::Continue => {}
                    }
                }
                self.leave_loop(Flow::Onward);
            }
        }
        Ok(Flow::Onward)
    }

    fn go_around(
        &mut self,
        body: &'a [Statement],
        function: &'a Function,
        names: &mut Names,
    ) -> Result<Flow, Mistake> {
        if let Some(it) = self.loops.last_mut() {
            it.rounds += 1;
        }
        self.run_all(body, function, names)
    }

    fn leave_loop(&mut self, flow: Flow) -> Flow {
        self.loops.pop();
        flow
    }

    fn item_at(&self, items: &Held, index: usize, line: usize) -> Result<Option<Held>, Mistake> {
        match items {
            Held::List(list) => Ok(self.lists[*list].get(index).cloned()),
            Held::Text(letters) => Ok(letters.get(index).map(|letter| one_letter(*letter))),
            Held::Number(_) => Err(Mistake::at(
                line,
                "“for” can’t go through a number. To count up to it, use “range(…)”.",
            )),
            other => Err(Mistake::at(
                line,
                format!(
                    "“for” goes through a list or text, but this is {}.",
                    other.kind()
                ),
            )),
        }
    }

    fn store_all(
        &mut self,
        targets: &'a [Target],
        value: Held,
        function: &'a Function,
        names: &mut Names,
        line: usize,
    ) -> Result<(), Mistake> {
        if let [target] = targets {
            return self.store(target, value, function, names, line);
        }
        self.step(targets.len(), line)?;
        let items = match &value {
            Held::List(list) if self.lists[*list].len() == targets.len() => {
                self.lists[*list].clone()
            }
            Held::List(list) => {
                let message = format!(
                    "There are {} names here for a list with {}.",
                    targets.len(),
                    values_text(self.lists[*list].len())
                );
                return Err(Mistake::at(line, message));
            }
            other => {
                let message = format!(
                    "Several names need a list with a value for each, but this is {}.",
                    other.kind()
                );
                return Err(Mistake::at(line, message));
            }
        };
        for (target, item) in targets.iter().zip(items) {
            self.store(target, item, function, names, line)?;
        }
        Ok(())
    }

    fn store(
        &mut self,
        target: &'a Target,
        value: Held,
        function: &'a Function,
        names: &mut Names,
        line: usize,
    ) -> Result<(), Mistake> {
        match target {
            Target::Name(slot) => names[*slot] = Some(value),
            Target::Place { list, place } => {
                let (list, index) = self.find_place(list, place, function, names, line)?;
                self.lists[list][index] = value;
            }
        }
        Ok(())
    }

    fn find_place(
        &mut self,
        list: &'a Expression,
        place: &'a Expression,
        function: &'a Function,
        names: &mut Names,
        line: usize,
    ) -> Result<(usize, usize), Mistake> {
        let list = self.work_out(list, function, names)?;
        let place = self.work_out(place, function, names)?;
        let Held::List(list) = list else {
            let message = format!(
                "Only a list has places to store values in, but this is {}.",
                list.kind()
            );
            return Err(Mistake::at(line, message));
        };
        let index = place_index(&place, self.lists[list].len(), "list", "places")
            .map_err(|message| Mistake::at(line, message))?;
        Ok((list, index))
    }

    fn change(
        &mut self,
        target: &'a Target,
        operator: Operator,
        value: &'a Expression,
        function: &'a Function,
        names: &mut Names,
        line: usize,
    ) -> Result<(), Mistake> {
        match target {
            Target::Name(slot) => {
                let current = self.named(*slot, function, names, line)?;
                let value = self.work_out(value, function, names)?;
                names[*slot] = Some(self.changed(current, operator, value, line)?);
            }
            Target::Place { list, place } => {
                let (list, index) = self.find_place(list, place, function, names, line)?;
                let current = self.lists[list][index].clone();
                let value = self.work_out(value, function, names)?;
                self.lists[list][index] = self.changed(current, operator, value, line)?;
            }
        }
        Ok(())
    }

    fn changed(
        &mut self,
        current: Held,
        operator: Operator,
        value: Held,
        line: usize,
    ) -> Result<Held, Mistake> {
        if let (Operator::Add, Held::List(list), Held::List(added)) = (operator, &current, &value) {
            let size = self.lists[*list].len() + self.lists[*added].len();
            self.check_size(size as f64, "places", line)?;
            self.step(self.lists[*added].len(), line)?;
            let added = self.lists[*added].clone();
            self.lists[*list].extend(added);
            return Ok(current);
        }
        self.combine(operator, current, value, line)
    }

    fn named(
        &self,
        slot: usize,
        function: &Function,
        names: &Names,
        line: usize,
    ) -> Result<Held, Mistake> {
        if let Some(value) = &names[slot] {
            return Ok(value.clone());
        }
        let name = &function.names[slot];
        let message = if self.is_function(name) {
            let inputs = if self.takes_nothing(name) { "" } else { "…" };
            format!(
                "“{name}” is a function. To use it, put brackets after it, like “{name}({inputs})”."
            )
        } else {
            format!("Nothing is stored under the name “{name}” yet.")
        };
        Err(Mistake::at(line, message))
    }

    fn is_function(&self, name: &str) -> bool {
        self.functions.contains_key(name)
            || BUILT_IN.contains(&name)
            || self.supplied(name).is_some()
    }

    fn unknown_function(&self, name: &str, is_value: bool) -> String {
        if is_value {
            return format!(
                "“{name}” is a value, not a function. To look up a place in it, use square \
                 brackets, like “{name}[0]”."
            );
        }
        let supplied = self.supplier.functions().iter().map(|it| it.name);
        let known: Vec<&str> = supplied.chain(BUILT_IN).collect();
        let (last, others) = known.split_last().unwrap_or((&"", &[]));
        format!(
            "There is no function called “{name}”. Besides your own, there are {} and {last}.",
            others.join(", ")
        )
    }

    fn takes_nothing(&self, name: &str) -> bool {
        let own = self.functions.get(name).map(|function| function.inputs);
        own.or_else(|| Some(self.supplied(name)?.inputs)) == Some(0)
    }

    fn supplied(&self, name: &str) -> Option<Supplied> {
        let mut functions = self.supplier.functions().iter();
        functions.find(|supplied| supplied.name == name).copied()
    }

    fn call_supplied(
        &mut self,
        supplied: Supplied,
        inputs: &[Held],
        line: usize,
    ) -> Result<Held, Mistake> {
        check_input_count(supplied.name, supplied.inputs, inputs.len(), line)?;
        let mut given = Vec::with_capacity(inputs.len());
        for input in inputs {
            given.push(self.hand_out(input, line, 0)?);
        }
        let answer = self.supplier.call(supplied.name, &given);
        let answer = answer.map_err(|message| Mistake::at(line, message))?;
        self.step(answer.steps, line)?;
        if let CodeValue::List(items) = &answer.value {
            self.step(items.len(), line)?;
        }
        Ok(self.take_in(&answer.value))
    }

    fn work_out(
        &mut self,
        expression: &'a Expression,
        function: &'a Function,
        names: &mut Names,
    ) -> Result<Held, Mistake> {
        let line = expression.line;
        self.go_deeper(line)?;
        self.step(1, line)?;
        let value = match &expression.kind {
            Kind::Nothing => Held::Nothing,
            Kind::Truth(truth) => Held::Truth(*truth),
            Kind::Number(number) => Held::Number(*number),
            Kind::Text(letters) => Held::Text(letters.clone()),
            Kind::Name(slot) => self.named(*slot, function, names, line)?,
            Kind::List(pieces) => {
                let items = self.work_out_all(pieces, function, names)?;
                self.add_list(items)
            }
            Kind::Place(pair) => {
                let [whole, place] = self.work_out_pair(pair, function, names)?;
                self.item_in(&whole, &place)
                    .map_err(|message| Mistake::at(line, message))?
            }
            Kind::Slice { whole, start, end } => {
                let whole = self.work_out(whole, function, names)?;
                let mut limits = [None, None];
                for (limit, piece) in limits.iter_mut().zip([start, end]) {
                    if let Some(piece) = piece {
                        *limit = Some(self.work_out(piece, function, names)?);
                    }
                }
                self.slice(&whole, limits, line)?
            }
            Kind::Call { name, inputs } => {
                let inputs = self.work_out_all(inputs, function, names)?;
                if let Some(called) = self.functions.get(name) {
                    self.call_function(name, called, inputs, line)?
                } else if BUILT_IN.contains(&name.as_str()) {
                    self.call_built_in(name, &inputs, line)?
                } else if let Some(supplied) = self.supplied(name) {
                    self.call_supplied(supplied, &inputs, line)?
                } else {
                    let slot = function.names.iter().position(|known| known == name);
                    let is_value = slot.is_some_and(|slot| names[slot].is_some());
                    return Err(Mistake::at(line, self.unknown_function(name, is_value)));
                }
            }
            Kind::Append(pair) => {
                let [list, item] = self.work_out_pair(pair, function, names)?;
                let Held::List(list) = list else {
                    let message = format!(
                        "“.append” only works on a list, but this is {}.",
                        list.kind()
                    );
                    return Err(Mistake::at(line, message));
                };
                self.check_size(self.lists[list].len() as f64 + 1.0, "places", line)?;
                self.lists[list].push(item);
                Held::Nothing
            }
            Kind::Negative(piece) => match self.work_out(piece, function, names)? {
                Held::Number(number) => Held::Number(-number),
                other => {
                    let message =
                        format!("“-” needs a number after it, but this is {}.", other.kind());
                    return Err(Mistake::at(line, message));
                }
            },
            Kind::Not(piece) => {
                let value = self.work_out(piece, function, names)?;
                Held::Truth(!self.is_true(&value))
            }
            Kind::And(pair) => {
                let left = self.work_out(&pair[0], function, names)?;
                if self.is_true(&left) {
                    self.work_out(&pair[1], function, names)?
                } else {
                    left
                }
            }
            Kind::Or(pair) => {
                let left = self.work_out(&pair[0], function, names)?;
                if self.is_true(&left) {
                    left
                } else {
                    self.work_out(&pair[1], function, names)?
                }
            }
            Kind::Combine(operator, pair) => {
                let [left, right] = self.work_out_pair(pair, function, names)?;
                self.combine(*operator, left, right, line)?
            }
            Kind::Compare { first, others } => {
                let mut left = self.work_out(first, function, names)?;
                let mut holds = true;
                for (comparison, right) in others {
                    let right = self.work_out(right, function, names)?;
                    holds = self.compare(*comparison, &left, &right, line)?;
                    if !holds {
                        break;
                    }
                    left = right;
                }
                Held::Truth(holds)
            }
        };
        self.depth -= 1;
        Ok(value)
    }

    fn work_out_all(
        &mut self,
        pieces: &'a [Expression],
        function: &'a Function,
        names: &mut Names,
    ) -> Result<Vec<Held>, Mistake> {
        let mut values = Vec::with_capacity(pieces.len());
        for piece in pieces {
            values.push(self.work_out(piece, function, names)?);
        }
        Ok(values)
    }

    fn work_out_pair(
        &mut self,
        pair: &'a [Expression; 2],
        function: &'a Function,
        names: &mut Names,
    ) -> Result<[Held; 2], Mistake> {
        let first = self.work_out(&pair[0], function, names)?;
        let second = self.work_out(&pair[1], function, names)?;
        Ok([first, second])
    }

    fn is_true(&self, value: &Held) -> bool {
        match value {
            Held::Nothing => false,
            Held::Truth(truth) => *truth,
            Held::Number(number) => *number != 0.0,
            Held::Text(letters) => !letters.is_empty(),
            Held::List(list) => !self.lists[*list].is_empty(),
        }
    }

    fn item_in(&self, whole: &Held, place: &Held) -> Result<Held, String> {
        match whole {
            Held::List(list) => {
                let items = &self.lists[*list];
                Ok(items[place_index(place, items.len(), "list", "places")?].clone())
            }
            Held::Text(letters) => {
                let index = place_index(place, letters.len(), "text", "letters")?;
                Ok(one_letter(letters[index]))
            }
            other => Err(format!(
                "Only a list or text has places to look up, but this is {}.",
                other.kind()
            )),
        }
    }

    fn slice(
        &mut self,
        whole: &Held,
        limits: [Option<Held>; 2],
        line: usize,
    ) -> Result<Held, Mistake> {
        let length = match whole {
            Held::List(list) => self.lists[*list].len(),
            Held::Text(letters) => letters.len(),
            other => {
                let message = format!(
                    "Only a list or text can be cut with “:”, but this is {}.",
                    other.kind()
                );
                return Err(Mistake::at(line, message));
            }
        };
        let [start, end] = limits;
        let start = start.map_or(Ok(0), |limit| slice_limit(&limit, length));
        let end = end.map_or(Ok(length), |limit| slice_limit(&limit, length));
        let start = start.map_err(|message| Mistake::at(line, message))?;
        let end = end
            .map_err(|message| Mistake::at(line, message))?
            .max(start);
        self.step(end - start, line)?;
        Ok(match whole {
            Held::List(list) => {
                let items = self.lists[*list][start..end].to_vec();
                self.add_list(items)
            }
            Held::Text(letters) => Held::Text(letters[start..end].into()),
            _ => Held::Nothing,
        })
    }

    fn combine(
        &mut self,
        operator: Operator,
        left: Held,
        right: Held,
        line: usize,
    ) -> Result<Held, Mistake> {
        match (operator, &left, &right) {
            (_, Held::Number(left), Held::Number(right)) => calculate(operator, *left, *right)
                .map(Held::Number)
                .map_err(|message| Mistake::at(line, message)),
            (Operator::Add, Held::Text(left), Held::Text(right)) => {
                self.make_room((left.len() + right.len()) as f64, "letters", line)?;
                Ok(Held::Text(
                    left.iter().chain(right.iter()).copied().collect(),
                ))
            }
            (Operator::Add, Held::List(left), Held::List(right)) => {
                let size = self.lists[*left].len() + self.lists[*right].len();
                self.make_room(size as f64, "places", line)?;
                let items = [&self.lists[*left][..], &self.lists[*right][..]].concat();
                Ok(self.add_list(items))
            }
            (Operator::Multiply, whole @ (Held::Text(_) | Held::List(_)), Held::Number(times))
            | (Operator::Multiply, Held::Number(times), whole @ (Held::Text(_) | Held::List(_))) => {
                self.repeat(whole, *times, line)
            }
            _ => {
                let message = format!(
                    "“{}” doesn’t work between {} and {}.",
                    operator.sign(),
                    left.kind(),
                    right.kind()
                );
                Err(Mistake::at(line, message))
            }
        }
    }

    fn repeat(&mut self, whole: &Held, times: f64, line: usize) -> Result<Held, Mistake> {
        if times.fract() != 0.0 {
            let message = format!(
                "{} can only be repeated a whole number of times, not {}.",
                if matches!(whole, Held::List(_)) {
                    "A list"
                } else {
                    "Text"
                },
                number_text(times)
            );
            return Err(Mistake::at(line, message));
        }
        let times = times.max(0.0);
        match whole {
            Held::List(list) => {
                self.make_room(self.lists[*list].len() as f64 * times, "places", line)?;
                let items = &self.lists[*list];
                let times = if items.is_empty() { 0 } else { times as usize };
                let items = vec![&items[..]; times].concat();
                Ok(self.add_list(items))
            }
            Held::Text(letters) => {
                self.make_room(letters.len() as f64 * times, "letters", line)?;
                let times = if letters.is_empty() {
                    0
                } else {
                    times as usize
                };
                Ok(Held::Text(letters.repeat(times).into()))
            }
            _ => Ok(Held::Nothing),
        }
    }

    fn compare(
        &mut self,
        comparison: Comparison,
        left: &Held,
        right: &Held,
        line: usize,
    ) -> Result<bool, Mistake> {
        let accepts: fn(Ordering) -> bool = match comparison {
            Comparison::Equal => return self.are_equal(left, right, line, 0),
            Comparison::Different => return Ok(!self.are_equal(left, right, line, 0)?),
            Comparison::In => return self.contains(right, left, line),
            Comparison::NotIn => return Ok(!self.contains(right, left, line)?),
            Comparison::Less => Ordering::is_lt,
            Comparison::LessOrEqual => Ordering::is_le,
            Comparison::More => Ordering::is_gt,
            Comparison::MoreOrEqual => Ordering::is_ge,
        };
        Ok(accepts(self.order(left, right, line)?))
    }

    fn order(&mut self, left: &Held, right: &Held, line: usize) -> Result<Ordering, Mistake> {
        match (left, right) {
            (Held::Number(left), Held::Number(right)) => {
                Ok(left.partial_cmp(right).unwrap_or(Ordering::Equal))
            }
            (Held::Text(left), Held::Text(right)) => {
                self.step(left.len().min(right.len()), line)?;
                Ok(left.cmp(right))
            }
            _ => {
                let message = format!(
                    "There is no bigger or smaller between {} and {}.",
                    left.kind(),
                    right.kind()
                );
                Err(Mistake::at(line, message))
            }
        }
    }

    fn are_equal(
        &mut self,
        left: &Held,
        right: &Held,
        line: usize,
        level: usize,
    ) -> Result<bool, Mistake> {
        self.step(1, line)?;
        Ok(match (left, right) {
            (Held::Nothing, Held::Nothing) => true,
            (Held::Truth(left), Held::Truth(right)) => left == right,
            (Held::Number(left), Held::Number(right)) => left == right,
            (Held::Truth(truth), Held::Number(number))
            | (Held::Number(number), Held::Truth(truth)) => *number == f64::from(*truth),
            (Held::Text(left), Held::Text(right)) => {
                self.step(left.len().min(right.len()), line)?;
                left == right
            }
            (Held::List(left), Held::List(right)) => {
                check_list_level(level, line)?;
                if self.lists[*left].len() != self.lists[*right].len() {
                    return Ok(false);
                }
                for index in 0..self.lists[*left].len() {
                    let pair = [*left, *right].map(|list| self.lists[list][index].clone());
                    if !self.are_equal(&pair[0], &pair[1], line, level + 1)? {
                        return Ok(false);
                    }
                }
                true
            }
            _ => false,
        })
    }

    fn contains(&mut self, whole: &Held, item: &Held, line: usize) -> Result<bool, Mistake> {
        match (whole, item) {
            (Held::List(list), _) => {
                for index in 0..self.lists[*list].len() {
                    let candidate = self.lists[*list][index].clone();
                    if self.are_equal(&candidate, item, line, 0)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Held::Text(letters), Held::Text(piece)) => {
                self.step(letters.len().saturating_mul(piece.len().max(1)), line)?;
                let mut windows = letters.windows(piece.len().max(1));
                Ok(piece.is_empty() || windows.any(|window| *window == **piece))
            }
            _ => {
                let message = format!(
                    "“in” can’t look for {} inside {}.",
                    item.kind(),
                    whole.kind()
                );
                Err(Mistake::at(line, message))
            }
        }
    }

    fn call_built_in(&mut self, name: &str, inputs: &[Held], line: usize) -> Result<Held, Mistake> {
        match (name, inputs) {
            ("len", [Held::List(list)]) => Ok(Held::Number(self.lists[*list].len() as f64)),
            ("len", [Held::Text(letters)]) => Ok(Held::Number(letters.len() as f64)),
            ("abs", [Held::Number(number)]) => Ok(Held::Number(number.abs())),
            ("int", [Held::Number(number)]) => Ok(Held::Number(number.trunc())),
            ("sum", [Held::List(list)]) => {
                self.step(self.lists[*list].len(), line)?;
                let mut total = 0.0;
                for item in &self.lists[*list] {
                    let Held::Number(number) = item else {
                        let message = format!(
                            "“sum” only adds numbers, but this list holds {}.",
                            item.kind()
                        );
                        return Err(Mistake::at(line, message));
                    };
                    total += number;
                }
                finite(total)
                    .map(Held::Number)
                    .map_err(|message| Mistake::at(line, message))
            }
            ("max" | "min", [Held::List(list)]) => {
                self.step(self.lists[*list].len(), line)?;
                let items = self.lists[*list].clone();
                self.furthest(name, &items, line)
            }
            ("max" | "min", [_, _, ..]) => self.furthest(name, inputs, line),
            ("range", [Held::Number(end)]) => self.range([0.0, *end, 1.0], line),
            ("range", [Held::Number(start), Held::Number(end)]) => {
                self.range([*start, *end, 1.0], line)
            }
            ("range", [Held::Number(start), Held::Number(end), Held::Number(step)]) => {
                self.range([*start, *end, *step], line)
            }
            ("enumerate", [items @ (Held::List(_) | Held::Text(_))]) => {
                let mut pairs = Vec::new();
                while let Some(item) = self.item_at(items, pairs.len(), line)? {
                    self.step(2, line)?;
                    let pair = vec![Held::Number(pairs.len() as f64), item];
                    pairs.push(self.add_list(pair));
                }
                Ok(self.add_list(pairs))
            }
            _ => {
                let needs = match name {
                    "len" | "enumerate" => "one list or text",
                    "sum" => "one list of numbers",
                    "max" | "min" => "a list, or two or more values",
                    "range" => "one to three numbers",
                    _ => "one number",
                };
                let given: Vec<&str> = inputs.iter().map(Held::kind).collect();
                let given = if given.is_empty() {
                    "nothing".to_owned()
                } else {
                    given.join(" and ")
                };
                let message = format!("“{name}” needs {needs}, but it is given {given}.");
                Err(Mistake::at(line, message))
            }
        }
    }

    fn furthest(&mut self, name: &str, items: &[Held], line: usize) -> Result<Held, Mistake> {
        let Some((first, others)) = items.split_first() else {
            let message = format!("“{name}” can’t choose from an empty list.");
            return Err(Mistake::at(line, message));
        };
        let wanted = if name == "max" {
            Ordering::Greater
        } else {
            Ordering::Less
        };
        let mut furthest = first;
        for item in others {
            if self.order(item, furthest, line)? == wanted {
                furthest = item;
            }
        }
        Ok(furthest.clone())
    }

    fn range(&mut self, [start, end, step]: [f64; 3], line: usize) -> Result<Held, Mistake> {
        if let Some(number) = [start, end, step].iter().find(|it| it.fract() != 0.0) {
            let message = format!(
                "“range” only counts in whole numbers, but it is given {}.",
                number_text(*number)
            );
            return Err(Mistake::at(line, message));
        }
        if step == 0.0 {
            return Err(Mistake::at(line, "“range” can’t count in steps of 0."));
        }
        let count = ((end - start) / step).ceil().max(0.0);
        self.make_room(count, "places", line)?;
        let numbers = (0..count as usize).map(|index| Held::Number(start + step * index as f64));
        let numbers = numbers.collect();
        Ok(self.add_list(numbers))
    }
}

fn one_letter(letter: char) -> Held {
    Held::Text([letter].into())
}

fn check_list_level(level: usize, line: usize) -> Result<(), Mistake> {
    if level < DEEPEST_LIST {
        return Ok(());
    }
    let message = format!("This list has lists inside lists, more than {DEEPEST_LIST} deep.");
    Err(Mistake::at(line, message))
}

fn whole_place(place: &Held) -> Result<f64, String> {
    match place {
        Held::Number(number) if number.fract() == 0.0 => Ok(*number),
        Held::Number(number) => Err(format!(
            "A place has to be a whole number, but this is {}.",
            number_text(*number)
        )),
        other => Err(format!(
            "A place has to be a whole number, but this is {}.",
            other.kind()
        )),
    }
}

fn place_index(place: &Held, length: usize, whole: &str, unit: &str) -> Result<usize, String> {
    let place = whole_place(place)?;
    let size = length as f64;
    let index = if place < 0.0 { place + size } else { place };
    if (0.0..size).contains(&index) {
        return Ok(index as usize);
    }
    let shown = number_text(place);
    Err(match length {
        0 => format!("This {whole} is empty, so it has no place {shown}."),
        1 => format!("This {whole} only has place 0, so it has no place {shown}."),
        _ => format!(
            "This {whole} has {length} {unit}, numbered 0 to {}, so it has no place {shown}.",
            length - 1
        ),
    })
}

fn slice_limit(limit: &Held, length: usize) -> Result<usize, String> {
    let place = whole_place(limit)?;
    let size = length as f64;
    let index = if place < 0.0 { place + size } else { place };
    Ok(index.clamp(0.0, size) as usize)
}

fn finite(number: f64) -> Result<f64, String> {
    if number.is_finite() {
        Ok(number)
    } else {
        Err("The result is too big to work with.".to_owned())
    }
}

fn calculate(operator: Operator, left: f64, right: f64) -> Result<f64, String> {
    let divides = matches!(
        operator,
        Operator::Divide | Operator::DivideDown | Operator::Remainder
    );
    if (divides && right == 0.0) || (operator == Operator::Power && left == 0.0 && right < 0.0) {
        return Err("This divides by 0, which has no answer.".to_owned());
    }
    let remainder = || {
        let remainder = left % right;
        let has_other_sign = remainder != 0.0 && (remainder < 0.0) != (right < 0.0);
        if has_other_sign {
            remainder + right
        } else {
            remainder
        }
    };
    finite(match operator {
        Operator::Add => left + right,
        Operator::Subtract => left - right,
        Operator::Multiply => left * right,
        Operator::Divide => left / right,
        Operator::DivideDown => ((left - remainder()) / right).round(),
        Operator::Remainder => remainder(),
        Operator::Power if left < 0.0 && right.fract() != 0.0 => {
            return Err("A number below 0 can’t be raised to a power that isn’t whole.".to_owned());
        }
        Operator::Power => left.powf(right),
    })
}
