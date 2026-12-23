use std::collections::BTreeMap;
use std::sync::Arc;

use super::Mistake;
use super::tokens::{Placed, Token};

const DEEPEST_NESTING: usize = 60;
const TOO_NESTED: &str =
    "This has too many pieces inside each other. Split it into several shorter lines.";

#[derive(Debug)]
pub struct Function {
    pub line: usize,
    pub inputs: usize,
    pub names: Vec<String>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub struct Statement {
    pub line: usize,
    pub action: Action,
}

#[derive(Debug)]
pub enum Action {
    Pass,
    Break,
    Continue,
    Return(Option<Expression>),
    WorkOut(Expression),
    Store {
        targets: Vec<Target>,
        value: Expression,
    },
    Change {
        target: Target,
        operator: Operator,
        value: Expression,
    },
    Choose {
        branches: Vec<(Expression, Vec<Statement>)>,
        otherwise: Vec<Statement>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    For {
        targets: Vec<Target>,
        items: Expression,
        body: Vec<Statement>,
    },
}

#[derive(Debug)]
pub enum Target {
    Name(usize),
    Place { list: Expression, place: Expression },
}

#[derive(Debug)]
pub struct Expression {
    pub line: usize,
    pub kind: Kind,
    depth: usize,
}

#[derive(Debug)]
pub enum Kind {
    Nothing,
    Truth(bool),
    Number(f64),
    Text(Arc<[char]>),
    Name(usize),
    List(Vec<Expression>),
    Place(Box<[Expression; 2]>),
    Slice {
        whole: Box<Expression>,
        start: Option<Box<Expression>>,
        end: Option<Box<Expression>>,
    },
    Call {
        name: String,
        inputs: Vec<Expression>,
    },
    Append(Box<[Expression; 2]>),
    Negative(Box<Expression>),
    Not(Box<Expression>),
    And(Box<[Expression; 2]>),
    Or(Box<[Expression; 2]>),
    Combine(Operator, Box<[Expression; 2]>),
    Compare {
        first: Box<Expression>,
        others: Vec<(Comparison, Expression)>,
    },
}

impl Kind {
    fn deepest_piece(&self) -> usize {
        let deepest = |pieces: &[Expression]| pieces.iter().map(|it| it.depth).max().unwrap_or(0);
        match self {
            Self::Nothing | Self::Truth(_) | Self::Number(_) | Self::Text(_) | Self::Name(_) => 0,
            Self::List(pieces) | Self::Call { inputs: pieces, .. } => deepest(pieces),
            Self::Place(pair)
            | Self::Append(pair)
            | Self::And(pair)
            | Self::Or(pair)
            | Self::Combine(_, pair) => deepest(&pair[..]),
            Self::Negative(piece) | Self::Not(piece) => piece.depth,
            Self::Slice { whole, start, end } => [Some(whole), start.as_ref(), end.as_ref()]
                .into_iter()
                .flatten()
                .map(|piece| piece.depth)
                .max()
                .unwrap_or(0),
            Self::Compare { first, others } => {
                let others = others.iter().map(|(_, piece)| piece.depth);
                others.fold(first.depth, usize::max)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    DivideDown,
    Remainder,
    Power,
}

impl Operator {
    const ALL: [Self; 7] = [
        Self::Add,
        Self::Subtract,
        Self::Multiply,
        Self::Divide,
        Self::DivideDown,
        Self::Remainder,
        Self::Power,
    ];

    pub fn sign(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::DivideDown => "//",
            Self::Remainder => "%",
            Self::Power => "**",
        }
    }

    fn from_change(sign: &str) -> Option<Self> {
        let operator = sign.strip_suffix('=')?;
        Self::ALL.into_iter().find(|it| it.sign() == operator)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    Different,
    Less,
    LessOrEqual,
    More,
    MoreOrEqual,
    In,
    NotIn,
}

struct Parser {
    tokens: Vec<Placed>,
    next: usize,
    names: Vec<String>,
    slots: BTreeMap<String, usize>,
    nesting: usize,
    loops: usize,
}

pub fn parse(tokens: Vec<Placed>) -> Result<BTreeMap<String, Function>, Mistake> {
    let mut parser = Parser {
        tokens,
        next: 0,
        names: Vec::new(),
        slots: BTreeMap::new(),
        nesting: 0,
        loops: 0,
    };
    let mut functions = BTreeMap::new();
    while *parser.token() != Token::CodeEnd {
        let line = parser.line();
        let (name, function) = parser.function()?;
        if functions.contains_key(&name) {
            let message = format!("There is already a function called “{name}” further up.");
            return Err(Mistake::at(line, message));
        }
        functions.insert(name, function);
    }
    Ok(functions)
}

impl Parser {
    fn token(&self) -> &Token {
        &self.tokens[self.next].token
    }

    fn line(&self) -> usize {
        self.tokens[self.next].line
    }

    fn advance(&mut self) {
        if self.next + 1 < self.tokens.len() {
            self.next += 1;
        }
    }

    fn takes(&mut self, token: &Token) -> bool {
        let is_next = self.token() == token;
        if is_next {
            self.advance();
        }
        is_next
    }

    fn takes_sign(&mut self, sign: &'static str) -> bool {
        self.takes(&Token::Sign(sign))
    }

    fn takes_keyword(&mut self, word: &'static str) -> bool {
        self.takes(&Token::Keyword(word))
    }

    fn mistake<T>(&self, message: impl Into<String>) -> Result<T, Mistake> {
        Err(Mistake::at(self.line(), message))
    }

    fn needs_sign(&mut self, sign: &'static str, place: &str) -> Result<(), Mistake> {
        if self.takes_sign(sign) {
            return Ok(());
        }
        let found = self.token().shown();
        self.mistake(format!(
            "There should be a “{sign}” {place}, but here is {found}."
        ))
    }

    fn needs_line_end(&mut self) -> Result<(), Mistake> {
        if self.takes(&Token::LineEnd) {
            return Ok(());
        }
        let found = self.token().shown();
        self.mistake(format!("The line should end before {found}."))
    }

    fn needs_name(&mut self, purpose: &str) -> Result<String, Mistake> {
        let Token::Name(name) = self.token() else {
            let found = self.token().shown();
            return self.mistake(format!(
                "There should be a name for {purpose}, but here is {found}."
            ));
        };
        let name = name.clone();
        self.advance();
        Ok(name)
    }

    fn slot(&mut self, name: String) -> usize {
        if let Some(slot) = self.slots.get(&name) {
            return *slot;
        }
        let slot = self.names.len();
        self.names.push(name.clone());
        self.slots.insert(name, slot);
        slot
    }

    fn deeper<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, Mistake>,
    ) -> Result<T, Mistake> {
        if self.nesting == DEEPEST_NESTING {
            return self.mistake(TOO_NESTED);
        }
        self.nesting += 1;
        let result = parse(self);
        self.nesting -= 1;
        result
    }

    fn function(&mut self) -> Result<(String, Function), Mistake> {
        let line = self.line();
        if *self.token() == Token::Indent {
            return self.mistake("This line shouldn’t be indented.");
        }
        if !self.takes_keyword("def") {
            return self.mistake("Code has to be inside a function, which starts with “def”.");
        }
        self.names.clear();
        self.slots.clear();
        let name = self.needs_name("the function")?;
        self.needs_sign("(", "after the function’s name")?;
        while !self.takes_sign(")") {
            let input = self.needs_name("each value the function takes")?;
            if self.slots.contains_key(&input) {
                return self.mistake(format!("Two values can’t both be called “{input}”."));
            }
            self.slot(input);
            if *self.token() != Token::Sign(")") {
                self.needs_sign(",", "between the values a function takes")?;
            }
        }
        let inputs = self.names.len();
        let body = self.block("def")?;
        let names = std::mem::take(&mut self.names);
        Ok((
            name,
            Function {
                line,
                inputs,
                names,
                body,
            },
        ))
    }

    fn block(&mut self, owner: &str) -> Result<Vec<Statement>, Mistake> {
        if *self.token() == Token::Sign("=") {
            return self.mistake("One “=” stores a value. To compare two values, write “==”.");
        }
        self.needs_sign(":", &format!("at the end of the “{owner}” line"))?;
        if !self.takes(&Token::LineEnd) {
            return self.mistake("What comes after “:” has to go on a line of its own.");
        }
        if !self.takes(&Token::Indent) {
            return self.mistake(format!(
                "The lines that belong to “{owner}” have to start with more space than it does."
            ));
        }
        self.deeper(|parser| {
            let mut statements = Vec::new();
            while !parser.takes(&Token::Dedent) {
                statements.push(parser.statement()?);
            }
            Ok(statements)
        })
    }

    fn loop_body(&mut self, owner: &str) -> Result<Vec<Statement>, Mistake> {
        self.loops += 1;
        let body = self.block(owner);
        self.loops -= 1;
        body
    }

    fn statement(&mut self) -> Result<Statement, Mistake> {
        let line = self.line();
        let word = match self.token() {
            Token::Keyword(word) => *word,
            Token::Indent => {
                return self.mistake("This line is indented further than it should be.");
            }
            _ => "",
        };
        let action = match word {
            "pass" => self.short(Action::Pass)?,
            "break" | "continue" if self.loops == 0 => {
                return self.mistake(format!("“{word}” only works inside a loop."));
            }
            "break" => self.short(Action::Break)?,
            "continue" => self.short(Action::Continue)?,
            "return" => {
                self.advance();
                let value = if *self.token() == Token::LineEnd {
                    None
                } else {
                    Some(self.values()?)
                };
                self.needs_line_end()?;
                Action::Return(value)
            }
            "if" => self.choice()?,
            "elif" | "else" => {
                return self.mistake(format!(
                    "“{word}” needs an “if” above it that starts with the same amount of space."
                ));
            }
            "while" => {
                self.advance();
                let condition = self.expression()?;
                let body = self.loop_body("while")?;
                Action::While { condition, body }
            }
            "for" => self.for_loop()?,
            "def" => {
                return self.mistake("A function can’t be made inside another one. Start “def” without any space before it.");
            }
            _ => self.assignment()?,
        };
        Ok(Statement { line, action })
    }

    fn short(&mut self, action: Action) -> Result<Action, Mistake> {
        self.advance();
        self.needs_line_end()?;
        Ok(action)
    }

    fn choice(&mut self) -> Result<Action, Mistake> {
        self.advance();
        let condition = self.expression()?;
        let mut branches = vec![(condition, self.block("if")?)];
        while self.takes_keyword("elif") {
            let condition = self.expression()?;
            branches.push((condition, self.block("elif")?));
        }
        let otherwise = if self.takes_keyword("else") {
            self.block("else")?
        } else {
            Vec::new()
        };
        Ok(Action::Choose {
            branches,
            otherwise,
        })
    }

    fn for_loop(&mut self) -> Result<Action, Mistake> {
        self.advance();
        let mut targets = Vec::new();
        loop {
            let name = self.needs_name("each item of the loop")?;
            targets.push(Target::Name(self.slot(name)));
            if !self.takes_sign(",") {
                break;
            }
        }
        if !self.takes_keyword("in") {
            let found = self.token().shown();
            return self.mistake(format!(
                "There should be an “in” after the name in “for”, but here is {found}."
            ));
        }
        let items = self.values()?;
        let body = self.loop_body("for")?;
        Ok(Action::For {
            targets,
            items,
            body,
        })
    }

    fn assignment(&mut self) -> Result<Action, Mistake> {
        let line = self.line();
        let value = self.values()?;
        let Token::Sign(sign) = *self.token() else {
            self.needs_line_end()?;
            return Ok(Action::WorkOut(value));
        };
        let action = if sign == "=" {
            self.advance();
            let targets = match value.kind {
                Kind::List(pieces) if !pieces.is_empty() => pieces
                    .into_iter()
                    .map(|piece| target(piece, line))
                    .collect::<Result<_, _>>()?,
                _ => vec![target(value, line)?],
            };
            let value = self.values()?;
            Action::Store { targets, value }
        } else if let Some(operator) = Operator::from_change(sign) {
            self.advance();
            let target = target(value, line)?;
            let value = self.values()?;
            Action::Change {
                target,
                operator,
                value,
            }
        } else {
            Action::WorkOut(value)
        };
        self.needs_line_end()?;
        Ok(action)
    }

    fn values(&mut self) -> Result<Expression, Mistake> {
        let line = self.line();
        let first = self.expression()?;
        if *self.token() != Token::Sign(",") {
            return Ok(first);
        }
        let mut pieces = vec![first];
        while self.takes_sign(",") {
            pieces.push(self.expression()?);
        }
        built(line, Kind::List(pieces))
    }

    fn expression(&mut self) -> Result<Expression, Mistake> {
        self.deeper(|parser| {
            let mut left = parser.both()?;
            while *parser.token() == Token::Keyword("or") {
                let line = parser.line();
                parser.advance();
                left = built(line, Kind::Or(Box::new([left, parser.both()?])))?;
            }
            Ok(left)
        })
    }

    fn both(&mut self) -> Result<Expression, Mistake> {
        let mut left = self.negation()?;
        while *self.token() == Token::Keyword("and") {
            let line = self.line();
            self.advance();
            left = built(line, Kind::And(Box::new([left, self.negation()?])))?;
        }
        Ok(left)
    }

    fn negation(&mut self) -> Result<Expression, Mistake> {
        let line = self.line();
        if self.takes_keyword("not") {
            let piece = self.deeper(Self::negation)?;
            return built(line, Kind::Not(Box::new(piece)));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Expression, Mistake> {
        let first = self.sum()?;
        let line = self.line();
        let mut others = Vec::new();
        while let Some(comparison) = self.takes_comparison()? {
            others.push((comparison, self.sum()?));
        }
        if others.is_empty() {
            return Ok(first);
        }
        let first = Box::new(first);
        built(line, Kind::Compare { first, others })
    }

    fn takes_comparison(&mut self) -> Result<Option<Comparison>, Mistake> {
        let comparison = match self.token() {
            Token::Sign("==") => Comparison::Equal,
            Token::Sign("!=") => Comparison::Different,
            Token::Sign("<") => Comparison::Less,
            Token::Sign("<=") => Comparison::LessOrEqual,
            Token::Sign(">") => Comparison::More,
            Token::Sign(">=") => Comparison::MoreOrEqual,
            Token::Keyword("in") => Comparison::In,
            Token::Keyword("is") => {
                return self.mistake("To compare two values, write “==” or “!=” instead of “is”.");
            }
            Token::Keyword("not") => {
                self.advance();
                if *self.token() != Token::Keyword("in") {
                    return self.mistake("After a value, “not” only works as “not in”.");
                }
                Comparison::NotIn
            }
            _ => return Ok(None),
        };
        self.advance();
        Ok(Some(comparison))
    }

    fn sum(&mut self) -> Result<Expression, Mistake> {
        self.chain(&[Operator::Add, Operator::Subtract], Self::product)
    }

    fn product(&mut self) -> Result<Expression, Mistake> {
        let operators = [
            Operator::Multiply,
            Operator::Divide,
            Operator::DivideDown,
            Operator::Remainder,
        ];
        self.chain(&operators, Self::signed)
    }

    fn chain(
        &mut self,
        operators: &[Operator],
        piece: fn(&mut Self) -> Result<Expression, Mistake>,
    ) -> Result<Expression, Mistake> {
        let mut left = piece(self)?;
        loop {
            let line = self.line();
            let operator = operators
                .iter()
                .find(|operator| *self.token() == Token::Sign(operator.sign()));
            let Some(operator) = operator else {
                return Ok(left);
            };
            self.advance();
            let pair = Box::new([left, piece(self)?]);
            left = built(line, Kind::Combine(*operator, pair))?;
        }
    }

    fn signed(&mut self) -> Result<Expression, Mistake> {
        let line = self.line();
        if self.takes_sign("-") {
            let piece = self.deeper(Self::signed)?;
            return built(line, Kind::Negative(Box::new(piece)));
        }
        let base = self.value_with_places()?;
        let line = self.line();
        if self.takes_sign("**") {
            let power = self.deeper(Self::signed)?;
            return built(
                line,
                Kind::Combine(Operator::Power, Box::new([base, power])),
            );
        }
        Ok(base)
    }

    fn value_with_places(&mut self) -> Result<Expression, Mistake> {
        let mut value = self.single_value()?;
        loop {
            let line = self.line();
            if self.takes_sign("[") {
                value = self.place_in(value, line)?;
            } else if self.takes_sign(".") {
                let method = self.needs_name("what to do after the “.”")?;
                if method != "append" {
                    let message = format!(
                        "“.{method}” isn’t available. The only one is “.append”, which adds an item to the end of a list."
                    );
                    return Err(Mistake::at(line, message));
                }
                self.needs_sign("(", "after “.append”")?;
                let mut inputs = self.items_until(")")?;
                let (Some(item), true) = (inputs.pop(), inputs.is_empty()) else {
                    return Err(Mistake::at(line, "“.append” adds exactly one item."));
                };
                value = built(line, Kind::Append(Box::new([value, item])))?;
            } else if *self.token() == Token::Sign("(") {
                return self.mistake("Only a function’s name can come right before “(”.");
            } else {
                return Ok(value);
            }
        }
    }

    fn place_in(&mut self, whole: Expression, line: usize) -> Result<Expression, Mistake> {
        let start = if *self.token() == Token::Sign(":") {
            None
        } else {
            Some(self.expression()?)
        };
        if !self.takes_sign(":") {
            self.needs_sign("]", "after the place number")?;
            let Some(place) = start else {
                return self.mistake("There should be a place number between “[” and “]”.");
            };
            return built(line, Kind::Place(Box::new([whole, place])));
        }
        let end = if *self.token() == Token::Sign("]") {
            None
        } else {
            Some(self.expression()?)
        };
        self.needs_sign("]", "after the last place number")?;
        built(
            line,
            Kind::Slice {
                whole: Box::new(whole),
                start: start.map(Box::new),
                end: end.map(Box::new),
            },
        )
    }

    fn items_until(&mut self, bracket: &'static str) -> Result<Vec<Expression>, Mistake> {
        let mut items = Vec::new();
        while !self.takes_sign(bracket) {
            items.push(self.expression()?);
            match self.token() {
                Token::Sign("=") => {
                    return self
                        .mistake("“=” can’t be used inside brackets. To compare, write “==”.");
                }
                Token::Keyword("for") => {
                    return self.mistake("A “for” inside brackets isn’t available. Use a loop with “.append” instead.");
                }
                Token::Sign(sign) if *sign == bracket => {}
                _ => self.needs_sign(",", "between the items")?,
            }
        }
        Ok(items)
    }

    fn single_value(&mut self) -> Result<Expression, Mistake> {
        let line = self.line();
        let kind = match self.token().clone() {
            Token::Number(number) => Kind::Number(number),
            Token::Text(letters) => Kind::Text(letters),
            Token::Keyword("None") => Kind::Nothing,
            Token::Keyword("True") => Kind::Truth(true),
            Token::Keyword("False") => Kind::Truth(false),
            Token::Name(name) => {
                self.advance();
                let kind = if self.takes_sign("(") {
                    let inputs = self.items_until(")")?;
                    Kind::Call { name, inputs }
                } else {
                    Kind::Name(self.slot(name))
                };
                return built(line, kind);
            }
            Token::Sign("(") => {
                self.advance();
                let value = self.values()?;
                self.needs_sign(")", "to close the bracket")?;
                return Ok(value);
            }
            Token::Sign("[") => {
                self.advance();
                return built(line, Kind::List(self.items_until("]")?));
            }
            other => {
                return self.mistake(format!("There should be a value before {}.", other.shown()));
            }
        };
        self.advance();
        built(line, kind)
    }
}

fn built(line: usize, kind: Kind) -> Result<Expression, Mistake> {
    let depth = kind.deepest_piece() + 1;
    if depth > DEEPEST_NESTING {
        return Err(Mistake::at(line, TOO_NESTED));
    }
    Ok(Expression { line, kind, depth })
}

fn target(expression: Expression, line: usize) -> Result<Target, Mistake> {
    match expression.kind {
        Kind::Name(slot) => Ok(Target::Name(slot)),
        Kind::Place(pair) => {
            let [list, place] = *pair;
            Ok(Target::Place { list, place })
        }
        _ => Err(Mistake::at(
            line,
            "Only a name or a place in a list can go before “=”.",
        )),
    }
}
