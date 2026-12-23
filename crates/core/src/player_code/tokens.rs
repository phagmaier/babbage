use std::sync::Arc;

use super::Mistake;

const SIGNS: [&str; 28] = [
    "**=", "//=", "**", "//", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "+", "-", "*",
    "/", "%", "<", ">", "=", "(", ")", "[", "]", ",", ":", ".",
];
const KEYWORDS: [&str; 18] = [
    "and", "break", "continue", "def", "elif", "else", "for", "if", "in", "not", "or", "pass",
    "return", "while", "None", "True", "False", "is",
];
const UNAVAILABLE_WORDS: [&str; 15] = [
    "as", "assert", "async", "await", "class", "del", "except", "finally", "global", "lambda",
    "nonlocal", "raise", "try", "with", "yield",
];
const LOADING_WORDS: [&str; 2] = ["import", "from"];

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Name(String),
    Number(f64),
    Text(Arc<[char]>),
    Sign(&'static str),
    Keyword(&'static str),
    LineEnd,
    Indent,
    Dedent,
    CodeEnd,
}

impl Token {
    pub fn shown(&self) -> String {
        match self {
            Self::Name(name) => format!("“{name}”"),
            Self::Number(number) => format!("“{number}”"),
            Self::Text(_) => "some text in quotes".to_owned(),
            Self::Sign(sign) => format!("“{sign}”"),
            Self::Keyword(word) => format!("“{word}”"),
            Self::LineEnd => "the end of the line".to_owned(),
            Self::Indent => "a line that is indented further".to_owned(),
            Self::Dedent => "a line that is indented less".to_owned(),
            Self::CodeEnd => "the end of the code".to_owned(),
        }
    }
}

#[derive(Debug)]
pub struct Placed {
    pub token: Token,
    pub line: usize,
}

struct Reader {
    tokens: Vec<Placed>,
    indents: Vec<String>,
    open_brackets: Vec<(&'static str, usize)>,
}

pub fn read(code: &str) -> Result<Vec<Placed>, Mistake> {
    let mut reader = Reader {
        tokens: Vec::new(),
        indents: vec![String::new()],
        open_brackets: Vec::new(),
    };
    let mut last_line = 1;
    for (index, text) in code.lines().enumerate() {
        last_line = index + 1;
        reader.read_line(text, last_line)?;
    }
    if let Some((bracket, line)) = reader.open_brackets.last() {
        let message = format!("The bracket “{bracket}” is opened here but never closed.");
        return Err(Mistake::at(*line, message));
    }
    for _ in 1..reader.indents.len() {
        reader.add(Token::Dedent, last_line);
    }
    reader.add(Token::CodeEnd, last_line);
    Ok(reader.tokens)
}

fn closing(bracket: &str) -> &'static str {
    if bracket == "(" { ")" } else { "]" }
}

fn text_length(text: &str, belongs: impl Fn(char) -> bool) -> usize {
    text.find(|letter| !belongs(letter)).unwrap_or(text.len())
}

fn is_part_of_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

impl Reader {
    fn add(&mut self, token: Token, line: usize) {
        self.tokens.push(Placed { token, line });
    }

    fn read_line(&mut self, text: &str, line: usize) -> Result<(), Mistake> {
        let mut rest = text.trim_start();
        if rest.is_empty() || rest.starts_with('#') {
            return Ok(());
        }
        if self.open_brackets.is_empty() {
            self.read_indent(&text[..text.len() - rest.len()], line)?;
        }
        while !rest.is_empty() && !rest.starts_with('#') {
            let length = self.read_token(rest, line)?;
            rest = rest[length..].trim_start();
        }
        if self.open_brackets.is_empty() {
            self.add(Token::LineEnd, line);
        }
        Ok(())
    }

    fn read_indent(&mut self, indent: &str, line: usize) -> Result<(), Mistake> {
        let current = self.indents.last().map_or("", String::as_str);
        if indent == current {
            return Ok(());
        }
        if indent.starts_with(current) {
            self.indents.push(indent.to_owned());
            self.add(Token::Indent, line);
            return Ok(());
        }
        let Some(level) = self.indents.iter().position(|known| known == indent) else {
            return Err(Mistake::at(
                line,
                "The space at the start of this line doesn’t line up with any line above it.",
            ));
        };
        while self.indents.len() > level + 1 {
            self.indents.pop();
            self.add(Token::Dedent, line);
        }
        Ok(())
    }

    fn read_token(&mut self, rest: &str, line: usize) -> Result<usize, Mistake> {
        let first = rest.chars().next().unwrap_or_default();
        if first.is_ascii_digit() || (first == '.' && rest[1..].starts_with(is_digit)) {
            return self.read_number(rest, line);
        }
        if is_part_of_name(first) {
            return self.read_word(rest, line);
        }
        if first == '"' || first == '\'' {
            return self.read_text(rest, first, line);
        }
        let sign = SIGNS.into_iter().find(|sign| rest.starts_with(sign));
        let Some(sign) = sign else {
            let message = match first {
                '“' | '”' | '‘' | '’' => {
                    "Text needs straight quotes, like \"a\", not curly ones.".to_owned()
                }
                _ => format!("“{first}” can’t be used in this code."),
            };
            return Err(Mistake::at(line, message));
        };
        self.follow_brackets(sign, line)?;
        self.add(Token::Sign(sign), line);
        Ok(sign.len())
    }

    fn follow_brackets(&mut self, sign: &'static str, line: usize) -> Result<(), Mistake> {
        if sign == "(" || sign == "[" {
            self.open_brackets.push((sign, line));
        } else if sign == ")" || sign == "]" {
            match self.open_brackets.pop() {
                Some((opened, _)) if closing(opened) == sign => {}
                Some((opened, _)) => {
                    let needed = closing(opened);
                    let message =
                        format!("“{opened}” has to be closed with “{needed}”, not with “{sign}”.");
                    return Err(Mistake::at(line, message));
                }
                None => {
                    let message = format!("This “{sign}” closes a bracket that was never opened.");
                    return Err(Mistake::at(line, message));
                }
            }
        }
        Ok(())
    }

    fn read_number(&mut self, rest: &str, line: usize) -> Result<usize, Mistake> {
        let mut length = text_length(rest, |letter| is_part_of_name(letter) || letter == '.');
        let has_signed_power = rest[..length].ends_with(['e', 'E'])
            && rest[length..].starts_with(['-', '+'])
            && rest[length + 1..].starts_with(is_digit);
        if has_signed_power {
            length += 1 + text_length(&rest[length + 1..], is_part_of_name);
        }
        let written = &rest[..length];
        match written.parse::<f64>() {
            Ok(number) if number.is_finite() => self.add(Token::Number(number), line),
            Ok(_) => return Err(Mistake::at(line, "This number is too big to work with.")),
            Err(_) => {
                let message =
                    format!("“{written}” isn’t a number, and a name can’t start with a digit.");
                return Err(Mistake::at(line, message));
            }
        }
        Ok(length)
    }

    fn read_word(&mut self, rest: &str, line: usize) -> Result<usize, Mistake> {
        let length = text_length(rest, is_part_of_name);
        let word = &rest[..length];
        if rest[length..].starts_with(['"', '\'']) {
            let message = format!(
                "Remove the “{word}” right before the quote. Text starts with the quote itself."
            );
            return Err(Mistake::at(line, message));
        }
        if LOADING_WORDS.contains(&word) {
            let message =
                format!("“{word}” isn’t available, because this code can’t load other code.");
            return Err(Mistake::at(line, message));
        }
        if UNAVAILABLE_WORDS.contains(&word) {
            let message = format!("“{word}” isn’t part of this small language.");
            return Err(Mistake::at(line, message));
        }
        let keyword = KEYWORDS.into_iter().find(|keyword| *keyword == word);
        self.add(
            keyword.map_or_else(|| Token::Name(word.to_owned()), Token::Keyword),
            line,
        );
        Ok(length)
    }

    fn read_text(&mut self, rest: &str, quote: char, line: usize) -> Result<usize, Mistake> {
        let mut letters = Vec::new();
        let mut characters = rest.char_indices().skip(1);
        while let Some((index, letter)) = characters.next() {
            if letter == quote {
                self.add(Token::Text(letters.into()), line);
                return Ok(index + letter.len_utf8());
            }
            if letter != '\\' {
                letters.push(letter);
                continue;
            }
            match characters.next() {
                Some((_, 'n')) => letters.push('\n'),
                Some((_, escaped @ ('\\' | '"' | '\''))) => letters.push(escaped),
                Some((_, escaped)) => {
                    let message = format!(
                        "“\\{escaped}” has no meaning in text. Write “\\\\” for a single \\."
                    );
                    return Err(Mistake::at(line, message));
                }
                None => break,
            }
        }
        let message = format!("This text is missing its closing quote ({quote}).");
        Err(Mistake::at(line, message))
    }
}

fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit()
}
