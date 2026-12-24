use std::rc::Rc;
use std::time::Instant;

use serde::Deserialize;

use crate::code_trial::CodeReport;
use crate::letter_model::{LONGEST_NAME, LetterModel, chances_counted_in};
use crate::names::{
    CONTEXT_LETTERS, ContextCounts, END_MARK, Name, SYMBOLS, count_contexts, counts_after_context,
    is_in_training, is_rude, names_in_the_game, parse_names, spell,
};
use crate::picking::{LONGEST_ADVANCE, PICK, letter_in, returned_text};
use crate::player_code::{Answer, CodeValue, Mistake, Program, Supplied, Supplier, check_length};
use crate::random::Random;

pub const USUAL_TEMPERATURE: f64 = 1.0;
pub const LOWEST_TEMPERATURE: f64 = 0.1;
pub const HIGHEST_TEMPERATURE: f64 = 2.0;
pub const UNTRIED: &str = "made –";
const MAKE_NAME: &str = "make_name";
const GUESS: &str = "guess";
const ROLL: &str = "roll";
const SUPPLIED: [Supplied; 3] = [
    Supplied {
        name: GUESS,
        inputs: 1,
    },
    Supplied {
        name: PICK,
        inputs: 2,
    },
    Supplied {
        name: ROLL,
        inputs: 0,
    },
];
const UNSEEN_SHORT_NAMES: usize = 11;
const UNSEEN_LONG_NAME: &str = "bartholomewjuniperly";
const TRIES_WITH_SEVERAL_NAMES: usize = 60;
const MOST_LETTERS_IN_PRACTICE: usize = 100;
const MOST_GUESSES_FOR_ONE_LETTER: usize = 500;
const PRACTICE_SEED: u64 = 1;
const SAME_CHANCE: f64 = 1e-9;
const NAMES_IN_A_SAMPLE: usize = 12;
const NAMES_IN_THE_FINALE: usize = 5;
const TRIES_AT_A_LOW_TEMPERATURE: usize = 100;
const MOST_TRIES: usize = 300;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeakingEntry {
    starter: String,
    knows: Vec<Vec<String>>,
}

impl SpeakingEntry {
    pub fn read(self) -> Result<Speaking, String> {
        if let Err(mistake) = Program::parse(&self.starter) {
            return Err(format!("the starter code has a mistake. {mistake}"));
        }
        let mut practices = Vec::new();
        for names in &self.knows {
            let practice = Practice::with(parse_names(&names.join("\n"))?);
            practice.check()?;
            practices.push(practice);
        }
        if practices.is_empty() {
            return Err("knows needs the names of at least one practice machine".to_owned());
        }
        let shown = practices.len();
        let shown_names: Vec<&Name> = practices.iter().flat_map(|it| &it.names).collect();
        let unseen: Vec<Practice> = names_in_the_game()
            .training
            .iter()
            .filter(|name| !shown_names.contains(name))
            .map(|name| Practice::with(vec![name.clone()]))
            .filter(|practice| practice.check().is_ok())
            .take(UNSEEN_SHORT_NAMES)
            .collect();
        practices.extend(unseen);
        practices.push(Practice::with(parse_names(UNSEEN_LONG_NAME)?));
        Ok(Speaking {
            starter: self.starter,
            practices: practices.into(),
            shown,
        })
    }
}

#[derive(Debug)]
pub struct Speaking {
    pub starter: String,
    practices: Rc<[Practice]>,
    shown: usize,
}

impl Speaking {
    pub fn visible_cases(&self) -> usize {
        self.shown
    }

    pub fn case_text(&self, case: usize) -> String {
        let names: Vec<String> = self.practices[case].spelled();
        format!("knows {}", names.join(", "))
    }
}

#[derive(Debug)]
struct Practice {
    names: Vec<Name>,
    counts: Vec<ContextCounts>,
}

impl Practice {
    fn with(names: Vec<Name>) -> Self {
        Self {
            counts: count_contexts(&names, CONTEXT_LETTERS),
            names,
        }
    }

    fn check(&self) -> Result<(), String> {
        let is_too_long = |name: &&Name| name.len() > LONGEST_NAME;
        if let Some(name) = self.names.iter().find(is_too_long) {
            return Err(format!("“{}” has too many letters", spell(name)));
        }
        let fair_share = 1.0 / self.names.len() as f64;
        let is_unfair = |name: &&Name| (self.chance_of(name) - fair_share).abs() > SAME_CHANCE;
        match self.names.iter().find(is_unfair) {
            Some(name) => Err(format!(
                "a machine that knows {} doesn’t say “{}” as often as each of the others",
                quoted_in_a_row(&self.names),
                spell(name)
            )),
            None => Ok(()),
        }
    }

    fn chance_of(&self, name: &Name) -> f64 {
        let next = name.iter().chain([&END_MARK]);
        contexts_in(name)
            .iter()
            .zip(next)
            .map(|(context, next)| self.chances_after(context)[usize::from(*next)])
            .product()
    }

    fn chances_after(&self, context: &[u8]) -> [f64; SYMBOLS] {
        counts_after_context(context, &self.counts).map_or_else(certain_end, chances_counted_in)
    }

    fn spelled(&self) -> Vec<String> {
        self.names.iter().map(|name| spell(name)).collect()
    }

    fn tries(&self) -> usize {
        match self.names.len() {
            1 => 1,
            _ => TRIES_WITH_SEVERAL_NAMES,
        }
    }

    fn fault_in(&self, take: &Take) -> Option<String> {
        let returned = take.name();
        if returned.as_ref().is_some_and(|it| self.names.contains(it)) {
            return None;
        }
        Some(match (&self.names[..], returned) {
            ([name], returned) => what_went_wrong(name, take, returned.as_deref()),
            (_, Some(returned)) if returned.contains(&END_MARK) => format!(
                "make_name returned {}, with the end mark in it. Call pick once for each letter. \
                 When it returns the end mark, the name is over, even where another letter had a \
                 chance too.",
                quoted(&returned)
            ),
            (_, Some(returned)) => format!(
                "make_name returned {}, but this Babbage only knows {}. The letter that joins the \
                 name also has to be the one that guess gets next. Call pick once for each letter, \
                 and keep what it returns.",
                quoted(&returned),
                quoted_in_a_row(&self.names)
            ),
            (names, None) => why_not_a_name(take, &names[0]),
        })
    }

    fn fault_in_all(&self, takes: &[Take]) -> Option<String> {
        let heard = self.heard_in(takes);
        if heard.len() == self.names.len() {
            return None;
        }
        if let Some((longer, begun)) = self.only_missing_longer_name(&heard) {
            return Some(format!(
                "in {} tries {} never came up. After {} the end mark has a chance, but another \
                 letter has one too. The name is only over when pick returns the end mark.",
                takes.len(),
                quoted(longer),
                quoted(begun)
            ));
        }
        Some(format!(
            "in {} tries only {} came up, but this Babbage gives all {} names the same chance. \
             Every letter needs a roll of its own, and roll() gives a new one each time it is \
             called.",
            takes.len(),
            quoted_in_a_row(&heard),
            self.names.len()
        ))
    }

    fn only_missing_longer_name<'a>(&'a self, heard: &'a [Name]) -> Option<(&'a Name, &'a Name)> {
        let mut missing = self.names.iter().filter(|name| !heard.contains(name));
        let longer = missing.next().filter(|_| missing.next().is_none())?;
        let begun = heard.iter().find(|name| longer.starts_with(name))?;
        Some((longer, begun))
    }

    fn heard_in(&self, takes: &[Take]) -> Vec<Name> {
        let heard: Vec<Name> = takes.iter().filter_map(Take::name).collect();
        let names = self.names.iter();
        names.filter(|name| heard.contains(name)).cloned().collect()
    }
}

fn certain_end() -> [f64; SYMBOLS] {
    let mut chances = [0.0; SYMBOLS];
    chances[usize::from(END_MARK)] = 1.0;
    chances
}

fn contexts_in(name: &[u8]) -> Vec<Name> {
    let started = [&[END_MARK; CONTEXT_LETTERS][..], name].concat();
    let contexts = started.windows(CONTEXT_LETTERS);
    contexts.map(<[u8]>::to_vec).collect()
}

fn as_list(letters: &[u8]) -> String {
    let numbers: Vec<String> = letters.iter().map(u8::to_string).collect();
    format!("[{}]", numbers.join(", "))
}

fn quoted(name: &[u8]) -> String {
    if name.is_empty() {
        "an empty list".to_owned()
    } else if name.contains(&END_MARK) {
        as_list(name)
    } else {
        format!("“{}”", spell(name))
    }
}

fn quoted_in_a_row(names: &[Name]) -> String {
    let names: Vec<String> = names.iter().map(|name| quoted(name)).collect();
    match names.as_slice() {
        [earlier @ .., last] if earlier.len() > 1 => format!("{}, and {last}", earlier.join(", ")),
        _ => names.join(" and "),
    }
}

fn what_went_wrong(name: &Name, take: &Take, returned: Option<&[u8]>) -> String {
    let wanted = contexts_in(name);
    let mut asked = take.asked.clone();
    asked.dedup();
    let Some(first) = asked.first() else {
        return "your code never calls guess, so Babbage has no say in the name.".to_owned();
    };
    if *first != wanted[0] {
        let begun: Name = first.iter().copied().filter(|it| *it != END_MARK).collect();
        return format!(
            "the first call of guess got {}, as if the name already had {} in it. Before the first \
             letter there are only end marks, and the end mark is 0.",
            as_list(first),
            quoted(&begun)
        );
    }
    let never_moved = asked.len() == 1 && take.guesses_for_last_letter > 1;
    if never_moved || (take.was_cut_off && asked.len() < wanted.len()) {
        return format!(
            "guess got the same three letters over and over, {}, so Babbage kept guessing what \
             comes after them. Once a letter is picked, it has to join the last three, and the \
             oldest has to leave.",
            as_list(&asked[asked.len() - 1])
        );
    }
    let turns = asked.iter().zip(&wanted);
    if let Some(turn) = turns.clone().position(|(asked, wanted)| asked != wanted) {
        return format!(
            "after {}, guess got {} instead of {}. The newest letter goes last, and the oldest \
             leaves.",
            quoted(&name[..turn]),
            as_list(&asked[turn]),
            as_list(&wanted[turn])
        );
    }
    if asked.len() > wanted.len() || take.was_cut_off {
        return format!(
            "Babbage picked the end mark after {}, but your code went on. The end mark says that \
             the name is over, so nothing may be picked after it.",
            quoted(name)
        );
    }
    let picked = &name[..asked.len().min(name.len())];
    let has_ended = asked.len() == wanted.len();
    match returned {
        None => why_not_a_name(take, picked),
        Some(returned)
            if returned.first() == Some(&END_MARK) && returned.iter().any(|it| *it != END_MARK) =>
        {
            format!(
                "make_name returned {}. The end marks before the first letter are only there for \
                 guess, so they don’t belong in the name.",
                as_list(returned)
            )
        }
        Some(returned) if returned.contains(&END_MARK) => {
            "make_name returned the end mark as part of the name. It only says that the name is \
             over, so it doesn’t belong in the list."
                .to_owned()
        }
        Some(returned) if returned == picked && !has_ended => format!(
            "make_name stopped at {}, but Babbage hadn’t picked the end mark yet. Names have all \
             kinds of lengths, and only the end mark says when one is over.",
            quoted(picked)
        ),
        Some(returned) => format!(
            "Babbage picked {}, but make_name returned {}. Every letter that is picked has to join \
             the end of the name once.",
            quoted(picked),
            quoted(returned)
        ),
    }
}

fn why_not_a_name(take: &Take, picked: &[u8]) -> String {
    match &take.returned {
        Ok(CodeValue::Nothing) => format!(
            "Babbage picked {}, but make_name returned nothing. Once the name is over, hand it \
             back with return.",
            quoted(picked)
        ),
        Ok(CodeValue::List(_)) => format!(
            "make_name returned a list with something in it that isn’t a letter. {WHAT_A_NAME_IS}"
        ),
        Ok(other) => format!(
            "make_name returned {}. {WHAT_A_NAME_IS}",
            returned_text(other)
        ),
        Err(mistake) => mistake.to_string(),
    }
}

const WHAT_A_NAME_IS: &str = "A name is a list of letters, such as [1, 4, 1] for “ada”.";

struct Take {
    returned: Result<CodeValue, Mistake>,
    asked: Vec<Name>,
    guesses_for_last_letter: usize,
    was_cut_off: bool,
}

impl Take {
    fn name(&self) -> Option<Name> {
        let Ok(CodeValue::List(items)) = &self.returned else {
            return None;
        };
        let letters = items.iter().map(|item| Some(letter_in(item)?? as u8));
        letters.collect()
    }

    fn mistake(&self) -> Option<&Mistake> {
        let mistake = self.returned.as_ref().err();
        mistake.filter(|_| !self.was_cut_off)
    }

    fn result_text(&self) -> String {
        if self.was_cut_off {
            return "never finished".to_owned();
        }
        match (self.name(), &self.returned) {
            (Some(name), _) if name.is_empty() => "made an empty list".to_owned(),
            (Some(name), _) if name.contains(&END_MARK) => {
                let letters = name.iter().filter(|letter| **letter != END_MARK);
                let letters: Name = letters.copied().collect();
                if letters.is_empty() {
                    "made only the end mark".to_owned()
                } else if name.starts_with(&letters) {
                    format!("made {} and the end mark", spell(&letters))
                } else {
                    format!("made {} with end marks in it", spell(&letters))
                }
            }
            (Some(name), _) => format!("made {}", spell(&name)),
            (None, Ok(returned)) => format!("made {}", returned_text(returned)),
            (None, Err(_)) => UNTRIED.to_owned(),
        }
    }
}

type ChancesAfter<'a> = &'a dyn Fn(usize, &[u8]) -> Option<[f64; SYMBOLS]>;

struct Assistant<'a> {
    chances_after: ChancesAfter<'a>,
    picker: &'a Program,
    random: &'a mut Random,
    asked: Vec<Name>,
    guesses_for_this_letter: usize,
    was_cut_off: bool,
}

fn perform(
    make_name: &Program,
    picker: &Program,
    random: &mut Random,
    chances_after: ChancesAfter,
) -> Take {
    let mut assistant = Assistant {
        chances_after,
        picker,
        random,
        asked: Vec::new(),
        guesses_for_this_letter: 0,
        was_cut_off: false,
    };
    let answer = make_name.call_with(MAKE_NAME, &[], &mut assistant);
    Take {
        returned: answer.map(|answer| answer.value),
        asked: assistant.asked,
        guesses_for_last_letter: assistant.guesses_for_this_letter,
        was_cut_off: assistant.was_cut_off,
    }
}

impl Supplier for Assistant<'_> {
    fn functions(&self) -> &'static [Supplied] {
        &SUPPLIED
    }

    fn call(&mut self, name: &str, inputs: &[CodeValue]) -> Result<Answer, String> {
        match (name, inputs) {
            (GUESS, [last]) => self.guess(last),
            (PICK, [chances, roll]) => self.pick(chances, roll),
            _ => Ok(Answer {
                value: CodeValue::Number(self.random.unit()),
                steps: 0,
            }),
        }
    }
}

impl Assistant<'_> {
    fn guess(&mut self, last: &CodeValue) -> Result<Answer, String> {
        let last = last_letters(last)?;
        if self.may_have_another_letter(&last) {
            self.asked.push(last.clone());
            self.guesses_for_this_letter = 0;
        }
        self.guesses_for_this_letter += 1;
        let letters_before = self.asked.len() - 1;
        let chances = (self.guesses_for_this_letter <= MOST_GUESSES_FOR_ONE_LETTER)
            .then(|| (self.chances_after)(letters_before, &last))
            .flatten();
        let Some(chances) = chances else {
            self.was_cut_off = true;
            return Err("“guess” was called too often for a single name.".to_owned());
        };
        Ok(Answer {
            value: CodeValue::List(chances.map(CodeValue::Number).to_vec()),
            steps: 0,
        })
    }

    fn may_have_another_letter(&self, last: &Name) -> bool {
        let one_letter_repeated = [last[0]; CONTEXT_LETTERS];
        let hides_a_new_letter = last[0] != END_MARK && last[..] == one_letter_repeated;
        hides_a_new_letter || self.asked.last() != Some(last)
    }

    fn pick(&self, chances: &CodeValue, roll: &CodeValue) -> Result<Answer, String> {
        let likely = likely_letters(chances).filter(|_| matches!(roll, CodeValue::Number(_)));
        let Some(likely) = likely else {
            return Err(format!(
                "“pick” takes the {SYMBOLS} chances from guess and then a roll, but it is given {} \
                 and {}.",
                returned_text(chances),
                returned_text(roll)
            ));
        };
        let answer = self
            .picker
            .call_and_count(PICK, &[chances.clone(), roll.clone()])
            .map_err(|mistake| format!("Your Picker stopped on a mistake of its own. {mistake}"))?;
        let letter = letter_in(&answer.value).flatten().unwrap_or(likely);
        Ok(Answer {
            value: CodeValue::Number(letter as f64),
            steps: answer.steps,
        })
    }
}

fn last_letters(last: &CodeValue) -> Result<Name, String> {
    let CodeValue::List(items) = last else {
        return Err(format!(
            "“guess” takes a list of the last three letters, but it is given {}.",
            returned_text(last)
        ));
    };
    if items.len() != CONTEXT_LETTERS {
        let advice = if items.len() > CONTEXT_LETTERS {
            "When a new letter joins, the oldest has to leave."
        } else {
            "Where the name has no letter yet, the end mark, 0, takes the place."
        };
        return Err(format!(
            "“guess” takes a list of exactly three letters, but this one has {}. {advice}",
            items.len()
        ));
    }
    items
        .iter()
        .map(|item| match letter_in(item).flatten() {
            Some(letter) => Ok(letter as u8),
            None => Err(format!(
                "“guess” takes three letters, each a whole number from 0 to 26, but this list \
                 holds {}.",
                returned_text(item)
            )),
        })
        .collect()
}

fn likely_letters(chances: &CodeValue) -> Option<usize> {
    let CodeValue::List(chances) = chances else {
        return None;
    };
    let chances: Option<Vec<f64>> = chances
        .iter()
        .map(|chance| match chance {
            CodeValue::Number(chance) => Some(*chance),
            _ => None,
        })
        .collect();
    let chances = chances.filter(|chances| chances.len() == SYMBOLS)?;
    let last_possible = chances.iter().rposition(|chance| *chance > 0.0);
    Some(last_possible.unwrap_or_default())
}

pub struct Rehearsal {
    code: String,
    make_name: Option<Program>,
    picker: Program,
    practices: Rc<[Practice]>,
    shown: usize,
    random: Random,
    takes: Vec<Vec<Take>>,
    faults: Vec<Option<String>>,
    mistake: Option<Mistake>,
}

impl Rehearsal {
    pub fn begin(speaking: &Speaking, code: &str, picker: Program) -> Self {
        let parsed = check_length(code).and_then(|()| Program::parse(code));
        let (make_name, mistake) = match parsed {
            Ok(program) => (Some(program), None),
            Err(mistake) => (None, Some(mistake)),
        };
        Self {
            code: code.to_owned(),
            make_name,
            picker,
            practices: Rc::clone(&speaking.practices),
            shown: speaking.shown,
            random: Random::from_seed(PRACTICE_SEED),
            takes: Vec::new(),
            faults: Vec::new(),
            mistake,
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn advance(&mut self) {
        let started = Instant::now();
        while !self.is_over() && started.elapsed() < LONGEST_ADVANCE {
            self.try_once();
        }
    }

    pub fn is_over(&self) -> bool {
        self.mistake.is_some() || self.faults.len() == self.practices.len()
    }

    fn try_once(&mut self) {
        let Some(make_name) = &self.make_name else {
            return;
        };
        let case = self.faults.len();
        if self.takes.len() == case {
            self.takes.push(Vec::new());
        }
        let practice = &self.practices[case];
        let take = perform(
            make_name,
            &self.picker,
            &mut self.random,
            &|letters, last| {
                (letters < MOST_LETTERS_IN_PRACTICE).then(|| practice.chances_after(last))
            },
        );
        self.mistake = take.mistake().cloned();
        let fault = practice.fault_in(&take);
        let takes = &mut self.takes[case];
        takes.push(take);
        if self.mistake.is_some() {
            return;
        }
        if fault.is_some() {
            self.faults.push(fault);
        } else if takes.len() == practice.tries() {
            self.faults.push(practice.fault_in_all(takes));
        }
    }

    pub fn report(&self) -> CodeReport {
        let numbered = self.faults.iter().enumerate();
        let missed: Vec<usize> = numbered
            .filter(|(_, fault)| fault.is_some())
            .map(|(case, _)| case)
            .collect();
        let mut report = CodeReport {
            results: (0..self.faults.len())
                .map(|case| self.result_text(case))
                .collect(),
            case_to_show: missed.first().copied(),
            missed,
            ..CodeReport::default()
        };
        let first_fault = self.faults.iter().flatten().next();
        if let (Some(case), Some(fault)) = (report.case_to_show, first_fault) {
            report.message = format!("Case {}: {fault}", case + 1);
        } else if let Some(mistake) = &self.mistake {
            report.message = mistake.to_string();
            report.line = mistake.line;
            if !self.takes.is_empty() {
                let case = self.faults.len();
                report.message += &format!(" This happened in case {}.", case + 1);
                report.case_to_show = Some(case);
                report.missed.push(case);
            }
        } else {
            report.is_solved = true;
            report.message = format!(
                "All {} cases pass, including {} you hadn’t seen. Now Babbage makes up names with \
                 your own Name model.",
                self.practices.len(),
                self.practices.len() - self.shown
            );
        }
        report
    }

    fn result_text(&self, case: usize) -> String {
        let (practice, takes) = (&self.practices[case], &self.takes[case]);
        let heard = practice.heard_in(takes);
        let last = takes.last().map_or_else(String::new, Take::result_text);
        if practice.names.len() == 1 || takes.len() < practice.tries() {
            last
        } else if heard.len() == practice.names.len() {
            format!("made all {}", heard.len())
        } else {
            let heard: Vec<String> = heard.iter().map(|name| spell(name)).collect();
            format!("made only {}", heard.join(", "))
        }
    }
}

pub struct Voice {
    make_name: Program,
    picker: Program,
    model: LetterModel,
}

impl Voice {
    pub fn new(make_name: Program, picker: Program, model: LetterModel) -> Self {
        Self {
            make_name,
            picker,
            model,
        }
    }

    fn say(&self, temperature: f64, random: &mut Random) -> Result<Name, String> {
        let take = perform(&self.make_name, &self.picker, random, &|letters, last| {
            Some(if letters < LONGEST_NAME {
                self.model.chances_at(last, temperature)
            } else {
                certain_end()
            })
        });
        take.name().ok_or_else(|| {
            let picked: Name = take.asked.iter().skip(1).map(|last| last[2]).collect();
            why_not_a_name(&take, &picked)
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Occasion {
    Sample,
    Finale,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub name: String,
    pub is_new: bool,
    pub times: usize,
}

pub struct Speech {
    voice: Rc<Voice>,
    temperature: f64,
    random: Random,
    occasion: Occasion,
    said: Vec<Said>,
    tries: usize,
    trouble: Option<String>,
}

impl Speech {
    pub fn begin(voice: Rc<Voice>, temperature: f64, seed: u64, occasion: Occasion) -> Self {
        Self {
            voice,
            temperature,
            random: Random::from_seed(seed),
            occasion,
            said: Vec::new(),
            tries: 0,
            trouble: None,
        }
    }

    pub fn advance(&mut self) {
        let started = Instant::now();
        while !self.is_over() && started.elapsed() < LONGEST_ADVANCE {
            self.try_once();
        }
    }

    pub fn is_over(&self) -> bool {
        let has_said_enough = match self.occasion {
            Occasion::Sample => self.names_said() == NAMES_IN_A_SAMPLE,
            Occasion::Finale => self.said.len() == NAMES_IN_THE_FINALE,
        };
        has_said_enough || self.trouble.is_some() || self.tries == MOST_TRIES
    }

    pub fn said(&self) -> &[Said] {
        &self.said
    }

    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
    }

    fn names_said(&self) -> usize {
        self.said.iter().map(|said| said.times).sum()
    }

    fn try_once(&mut self) {
        let temperature = if self.tries < TRIES_AT_A_LOW_TEMPERATURE {
            self.temperature
        } else {
            self.temperature.max(USUAL_TEMPERATURE)
        };
        self.tries += 1;
        match self.voice.say(temperature, &mut self.random) {
            Ok(name) => self.hear(&name),
            Err(trouble) => self.trouble = Some(trouble),
        }
    }

    fn hear(&mut self, name: &Name) {
        let (is_new, spelled) = (!is_in_training(name), spell(name));
        if name.is_empty() || is_rude(name) {
            return;
        }
        if let Some(earlier) = self.said.iter_mut().find(|said| said.name == spelled) {
            earlier.times += 1;
            return;
        }
        let is_last_of_the_finale =
            self.occasion == Occasion::Finale && self.said.len() + 1 == NAMES_IN_THE_FINALE;
        if is_last_of_the_finale && !is_new && !self.said.iter().any(|said| said.is_new) {
            return;
        }
        self.said.push(Said {
            name: spelled,
            is_new,
            times: 1,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use crate::names::{counts_after_three_letters, few_names, rude_words, symbol_spelled};

    const FIRST_WORDS: &str = include_str!("../../../game/levels/3-12.toml");
    const PICKER: &str = "\
def pick(chances, roll):
    total = 0
    for letter in range(27):
        total += chances[letter]
        if roll < total:
            return letter
";
    const LOOP: &str = "\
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

    fn lesson() -> Speaking {
        let level = Level::parse("3-12.toml", FIRST_WORDS).unwrap();
        level.speaking.unwrap()
    }

    fn rehearse_with(picker: &str, code: &str) -> CodeReport {
        let picker = Program::parse(picker).unwrap();
        let mut rehearsal = Rehearsal::begin(&lesson(), code, picker);
        while !rehearsal.is_over() {
            rehearsal.advance();
        }
        rehearsal.report()
    }

    fn rehearse(code: &str) -> CodeReport {
        rehearse_with(PICKER, code)
    }

    fn changed(from: &str, to: &str) -> String {
        assert!(LOOP.contains(from), "{from}");
        LOOP.replacen(from, to, 1)
    }

    fn letters(name: &str) -> Name {
        let symbols = name.chars().map(|it| symbol_spelled(&it.to_string()));
        symbols.map(|symbol| symbol.unwrap() as u8).collect()
    }

    #[test]
    fn a_right_loop_passes_however_it_is_written() {
        let counted = changed("while True:", "for turn in range(21):");
        let joined = changed("[last[1], last[2], letter]", "last[1:] + [letter]");
        let from_the_name = "\
def make_name():
    name = [0, 0, 0]
    letter = pick(guess(name[len(name) - 3:]), roll())
    while letter != 0:
        name += [letter]
        chances = guess(name[len(name) - 3:])
        roll = roll()
        letter = pick(chances, roll)
    return name[3:]
";
        let asks_twice = changed(
            "        letter = pick(guess(last), roll())",
            "        guess(last)\n        letter = pick(guess(last), roll())",
        );
        let picks_inline = changed(
            "        letter = pick(guess(last), roll())",
            "        dice = roll()
        total = 0
        for letter in range(27):
            total += guess(last)[letter]
            if dice < total:
                break",
        );
        let own_picker = format!("{LOOP}{}", PICKER.replace("range(27)", "range(26, -1, -1)"));
        for code in [
            LOOP,
            &counted,
            &joined,
            from_the_name,
            &asks_twice,
            &picks_inline,
            &own_picker,
        ] {
            let report = rehearse(code);
            assert!(report.is_solved, "{code}{}", report.message);
            assert_eq!(
                report.message,
                "All 15 cases pass, including 12 you hadn’t seen. Now Babbage makes up names with \
                 your own Name model."
            );
            assert_eq!(report.missed, []);
            assert_eq!(report.results[..3], ["made ada", "made emma", "made all 4"]);
        }
    }

    #[test]
    fn every_wrong_loop_is_told_apart() {
        let never_moves = "last = [last[1], last[2], letter]";
        let ends = "        if letter == 0:\n            return name\n";
        let ten_turns = |code: &str| {
            let turns = code.replacen("while True:", "for turn in range(10):", 1);
            format!("{turns}    return name\n")
        };
        for (code, message) in [
            (
                lesson().starter.clone(),
                "the first call of guess got [1, 1, 1], as if the name already had “aaa” in it. \
                 Before the first letter there are only end marks, and the end mark is 0.",
            ),
            (
                changed("[0, 0, 0]", "[0, 0, 1]"),
                "the first call of guess got [0, 0, 1], as if the name already had “a” in it. \
                 Before the first letter there are only end marks, and the end mark is 0.",
            ),
            (
                changed(never_moves, "pass"),
                "guess got the same three letters over and over, [0, 0, 0], so Babbage kept \
                 guessing what comes after them. Once a letter is picked, it has to join the last \
                 three, and the oldest has to leave.",
            ),
            (
                ten_turns(&changed(never_moves, "pass")),
                "guess got the same three letters over and over, [0, 0, 0], so Babbage kept \
                 guessing what comes after them. Once a letter is picked, it has to join the last \
                 three, and the oldest has to leave.",
            ),
            (
                changed(never_moves, "last = [letter, last[0], last[1]]"),
                "after “a”, guess got [1, 0, 0] instead of [0, 0, 1]. The newest letter goes last, \
                 and the oldest leaves.",
            ),
            (
                changed(never_moves, "last = [0, 0, letter]"),
                "after “ad”, guess got [0, 0, 4] instead of [0, 1, 4]. The newest letter goes \
                 last, and the oldest leaves.",
            ),
            (
                changed(ends, ""),
                "Babbage picked the end mark after “ada”, but your code went on. The end mark says \
                 that the name is over, so nothing may be picked after it.",
            ),
            (
                ten_turns(&changed(ends, "")),
                "Babbage picked the end mark after “ada”, but your code went on. The end mark says \
                 that the name is over, so nothing may be picked after it.",
            ),
            (
                changed("return name", "continue"),
                "Babbage picked the end mark after “ada”, but your code went on. The end mark says \
                 that the name is over, so nothing may be picked after it.",
            ),
            (
                changed("return name", "return name + [letter]"),
                "make_name returned the end mark as part of the name. It only says that the name \
                 is over, so it doesn’t belong in the list.",
            ),
            (
                changed("return name", "return [0, 0, 0] + name"),
                "make_name returned [0, 0, 0, 1, 4, 1]. The end marks before the first letter are \
                 only there for guess, so they don’t belong in the name.",
            ),
            (
                changed("return name", "break"),
                "Babbage picked “ada”, but make_name returned nothing. Once the name is over, hand \
                 it back with return.",
            ),
            (
                lesson().starter.replace("[1, 1, 1]", "[0, 0, 0]"),
                "make_name stopped at “a”, but Babbage hadn’t picked the end mark yet. Names have \
                 all kinds of lengths, and only the end mark says when one is over.",
            ),
            (
                changed("        name.append(letter)\n", ""),
                "Babbage picked “ada”, but make_name returned an empty list. Every letter that is \
                 picked has to join the end of the name once.",
            ),
            (
                changed("name.append(letter)", "name = [letter] + name")
                    .replace("return name", "return name[1:]"),
                "Babbage picked “ada”, but make_name returned “da”. Every letter that is picked \
                 has to join the end of the name once.",
            ),
            (
                changed("return name", "return len(name)"),
                "make_name returned 3. A name is a list of letters, such as [1, 4, 1] for “ada”.",
            ),
            (
                changed("return name", "return [name]"),
                "make_name returned a list with something in it that isn’t a letter. A name is a \
                 list of letters, such as [1, 4, 1] for “ada”.",
            ),
        ] {
            let report = rehearse(&code);
            assert_eq!(report.message, format!("Case 1: {message}"), "{code}");
            assert_eq!(report.case_to_show, Some(0), "{code}");
            assert_eq!(report.line, None, "{code}");
            assert!(!report.is_solved && report.missed.contains(&0), "{code}");
        }
    }

    #[test]
    fn a_loop_that_only_fits_some_machines_is_caught_by_the_others() {
        let one_pick_for_each_use = changed(
            "last = [last[1], last[2], letter]",
            "last = [last[1], last[2], pick(guess(last), roll())]",
        );
        let picks_again = "\
def make_name():
    last = [0, 0, 0]
    name = []
    while pick(guess(last), roll()) != 0:
        letter = pick(guess(last), roll())
        name.append(letter)
        last = [last[1], last[2], letter]
    return name
";
        let ends_if = |condition: &str| {
            changed(
                "        letter = pick(guess(last), roll())\n        if letter == 0:",
                &format!(
                    "        chances = guess(last)\n        letter = pick(chances, roll())\n        \
                     if {condition}:"
                ),
            )
        };
        let end_mark_joined = "with the end mark in it. Call pick once for each letter. When it \
            returns the end mark, the name is over, even where another letter had a chance too.";
        let ended_too_soon = "in 60 tries “anna” never came up. After “ann” the end mark has a \
            chance, but another letter has one too. The name is only over when pick returns the \
            end mark.";
        let one_roll = changed("    name = []", "    name = []\n    once = roll()")
            .replace("pick(guess(last), roll())", "pick(guess(last), once)");
        for (code, case, message) in [
            (
                "def make_name():\n    return [1, 4, 1]".to_owned(),
                1,
                "your code never calls guess, so Babbage has no say in the name.",
            ),
            (
                one_roll,
                2,
                "in 60 tries only “mia” and “ann” came up, but this Babbage gives all 4 names the \
                 same chance. Every letter needs a roll of its own, and roll() gives a new one \
                 each time it is called.",
            ),
            (
                changed("roll()", "0.3"),
                2,
                "in 60 tries only “ann” came up, but this Babbage gives all 4 names the same \
                 chance. Every letter needs a roll of its own, and roll() gives a new one each \
                 time it is called.",
            ),
            (
                one_pick_for_each_use,
                2,
                "but this Babbage only knows “mia”, “mae”, “ann”, and “anna”. The letter that \
                 joins the name also has to be the one that guess gets next. Call pick once for each \
                 letter, and keep what it returns.",
            ),
            (picks_again.to_owned(), 2, end_mark_joined),
            (ends_if("chances[0] == 1"), 2, end_mark_joined),
            (ends_if("chances[0] > 0"), 2, ended_too_soon),
            (ends_if("chances[0] == max(chances)"), 2, ended_too_soon),
            (
                changed("while True:", "for turn in range(20):"),
                14,
                "Babbage picked “bartholomewjuniperly”, but make_name returned nothing. Once the \
                 name is over, hand it back with return.",
            ),
        ] {
            let report = rehearse(&code);
            assert!(
                report.message.starts_with(&format!("Case {}: ", case + 1))
                    && report.message.ends_with(message),
                "{code}{}",
                report.message
            );
            assert_eq!(report.case_to_show, Some(case), "{code}");
            assert_eq!(report.missed[0], case, "{code}");
        }
    }

    #[test]
    fn a_case_shows_what_was_made_even_with_end_marks_in_it() {
        for (returned, shown) in [
            ("[0]", "made only the end mark"),
            ("name + [0]", "made ada and the end mark"),
            ("[0, 0, 0] + name", "made ada with end marks in it"),
            ("[1, 0, 4, 1, 0]", "made ada with end marks in it"),
        ] {
            let report = rehearse(&changed("return name", &format!("return {returned}")));
            assert_eq!(report.results[0], shown, "{returned}");
        }
    }

    #[test]
    fn asking_for_the_same_guess_again_never_shortens_a_name() {
        let long_name = letters(UNSEEN_LONG_NAME);
        let knows_one = Practice::with(vec![long_name.clone()]);
        let picker = Program::parse(PICKER).unwrap();
        let asks_often = changed(
            "        letter = pick",
            "        for turn in range(30):\n            guess(last)\n        letter = pick",
        );
        let mut voice = Rc::into_inner(voice_that_knows(&knows_one.counts, 3.0)).unwrap();
        voice.make_name = Program::parse(&asks_often).unwrap();
        voice.picker = picker;
        assert_eq!(voice.say(0.1, &mut Random::from_seed(1)), Ok(long_name));
    }

    #[test]
    fn a_mistake_names_its_line_and_the_case() {
        for (code, line, message) in [
            (
                "def make_name()".to_owned(),
                1,
                "There should be a “:” at the end of the “def” line, but here is the end of the \
                 line.",
            ),
            (
                changed("last = [last[1], last[2], letter]", "last.append(letter)"),
                5,
                "“guess” takes a list of exactly three letters, but this one has 4. When a new \
                 letter joins, the oldest has to leave. This happened in case 1.",
            ),
            (
                changed("[0, 0, 0]", "[]"),
                5,
                "“guess” takes a list of exactly three letters, but this one has 0. Where the name \
                 has no letter yet, the end mark, 0, takes the place. This happened in case 1.",
            ),
            (
                changed("pick(guess(last), roll())", "guess(last)"),
                5,
                "“guess” takes three letters, each a whole number from 0 to 26, but this list \
                 holds a list. This happened in case 1.",
            ),
            (
                changed("guess(last)", "guess(letter)")
                    .replace("    name = []", "    name = []\n    letter = 0"),
                6,
                "“guess” takes a list of the last three letters, but it is given 0. This happened \
                 in case 1.",
            ),
            (
                changed("pick(guess(last), roll())", "pick(roll(), guess(last))"),
                5,
                "",
            ),
            (
                changed("roll()", "roll"),
                5,
                "“roll” is a function. To use it, put brackets after it, like “roll()”. This \
                 happened in case 1.",
            ),
            (
                changed("pick(guess(last), roll())", "pick(guess(last))"),
                5,
                "“pick” takes 2 values, but it is given 1 value. This happened in case 1.",
            ),
        ] {
            let report = rehearse(&code);
            assert_eq!(report.line, Some(line), "{code}{}", report.message);
            let expected = format!("Line {line}: {message}");
            if message.is_empty() {
                assert!(
                    report.message.contains(
                        "“pick” takes the 27 chances from guess and then a \
                                             roll, but it is given 0."
                    ) && report.message.contains(" and a list."),
                    "{}",
                    report.message
                );
            } else {
                assert_eq!(report.message, expected, "{code}");
            }
            assert!(!report.is_solved, "{code}");
        }
    }

    #[test]
    fn a_picker_that_runs_out_of_chances_still_gives_a_letter() {
        let stingy = PICKER.replace("roll < total", "roll < total - 0.6");
        let report = rehearse_with(&stingy, LOOP);
        assert_eq!(report.results[..2], ["made ada", "made emma"]);
        let broken = "def pick(chances, roll):\n    return chances[27]";
        assert_eq!(
            rehearse_with(broken, LOOP).message,
            "Line 5: Your Picker stopped on a mistake of its own. Line 2: This list has 27 places, \
             numbered 0 to 26, so it has no place 27. This happened in case 1."
        );
    }

    #[test]
    fn a_machine_that_a_test_could_misjudge_is_refused() {
        for (sound, broken, problem) in [
            ("[\"ada\"]", "[\"banana\"]", "doesn’t say “banana” as often"),
            (
                "\"mia\", \"mae\"",
                "\"lbana\", \"mbani\"",
                "doesn’t say “lbana” as often as each of the others",
            ),
            (
                "\"ada\"",
                "\"abcdefghijklmnopqrstu\"",
                "has too many letters",
            ),
            ("\"ada\"", "\"Ada\"", "must contain only the letters a to z"),
            (
                "[[\"ada\"], [\"emma\"], [\"mia\", \"mae\", \"ann\", \"anna\"]]",
                "[]",
                "at least one practice machine",
            ),
            (
                "return [letter]",
                "return )",
                "the starter code has a mistake. Line 4:",
            ),
            ("starter =", "begins =", "unknown field `begins`"),
        ] {
            assert!(FIRST_WORDS.contains(sound), "{sound}");
            let text = FIRST_WORDS.replacen(sound, broken, 1);
            let message = Level::parse("3-12.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }

    fn voice_that_knows(counts: &[ContextCounts], sharpness: f64) -> Rc<Voice> {
        let mut dials = vec![0.0; CONTEXT_LETTERS * SYMBOLS * counts.len() + counts.len()];
        let mut scores = vec![0.0; counts.len() * SYMBOLS + SYMBOLS];
        for (neuron, counted) in counts.iter().enumerate() {
            for (place, letter) in counted.context.iter().enumerate() {
                let clue = place * SYMBOLS + usize::from(*letter);
                dials[clue * counts.len() + neuron] = 1.0;
            }
            dials[CONTEXT_LETTERS * SYMBOLS * counts.len() + neuron] = -2.0;
            for (next, chance) in chances_counted_in(counted).iter().enumerate() {
                scores[neuron * SYMBOLS + next] = sharpness * (chance + 1e-6).ln();
            }
        }
        let model = LetterModel::with_two_layers(&dials, &scores);
        let [make_name, picker] = [LOOP, PICKER].map(|code| Program::parse(code).unwrap());
        Rc::new(Voice::new(make_name, picker, model))
    }

    fn speak(voice: &Rc<Voice>, temperature: f64, seed: u64, occasion: Occasion) -> Speech {
        let mut speech = Speech::begin(Rc::clone(voice), temperature, seed, occasion);
        while !speech.is_over() {
            speech.advance();
        }
        assert_eq!(speech.trouble(), None);
        speech
    }

    #[test]
    fn temperature_changes_the_names_and_the_seed_brings_them_back() {
        let voice = voice_that_knows(counts_after_three_letters(), 1.0);
        let sample = |temperature, seed| {
            let speech = speak(&voice, temperature, seed, Occasion::Sample);
            assert_eq!(speech.names_said(), NAMES_IN_A_SAMPLE);
            speech.said().to_vec()
        };
        assert_eq!(sample(1.0, 7), sample(1.0, 7));
        assert_ne!(sample(1.0, 7), sample(1.0, 8));
        let different_names =
            |temperature| -> usize { (0..20).map(|seed| sample(temperature, seed).len()).sum() };
        let [cold, usual] = [0.1, 1.0].map(different_names);
        assert!(cold + 40 < usual, "{cold} {usual}");
        assert_ne!(sample(1.0, 7), sample(1.5, 7));
    }

    #[test]
    fn a_name_is_new_only_if_babbage_never_trained_on_it() {
        let voice = voice_that_knows(counts_after_three_letters(), 1.0);
        let speeches = (0..20).map(|seed| speak(&voice, 1.0, seed, Occasion::Sample));
        let said: Vec<Said> = speeches.flat_map(|speech| speech.said().to_vec()).collect();
        for said in &said {
            assert_eq!(
                said.is_new,
                !is_in_training(&letters(&said.name)),
                "{said:?}"
            );
        }
        for is_new in [true, false] {
            assert!(said.iter().any(|said| said.is_new == is_new));
        }
        let held_out = &names_in_the_game().held_out[0];
        assert!(!is_in_training(held_out));
    }

    #[test]
    fn the_finale_says_different_names_with_a_new_one_among_them() {
        let voice = voice_that_knows(counts_after_three_letters(), 1.0);
        for (temperature, seed) in [(0.1, 1), (0.1, 2), (0.5, 3), (1.0, 4), (2.0, 5)] {
            let speech = speak(&voice, temperature, seed, Occasion::Finale);
            let said = speech.said();
            assert_eq!(said.len(), NAMES_IN_THE_FINALE);
            assert!(said.iter().any(|said| said.is_new), "{said:?}");
            for (place, first) in said.iter().enumerate() {
                assert!(said[place + 1..].iter().all(|it| it.name != first.name));
            }
        }
    }

    #[test]
    fn babbage_rolls_again_instead_of_saying_a_rude_word() {
        let knows_rude_words = Practice::with([few_names(), &rude_words()].concat());
        let voice = voice_that_knows(&knows_rude_words.counts, 1.0);
        for temperature in [0.3, 0.7, 1.0, 1.5, 2.0] {
            let mut random = Random::from_seed(1);
            let made: Vec<Name> = (0..300)
                .map(|_| voice.say(temperature, &mut random).unwrap())
                .collect();
            assert!(made.iter().any(is_rude), "{temperature}");
            let mut names_said = 0;
            for seed in 0.. {
                let speech = speak(&voice, temperature, seed, Occasion::Sample);
                assert_eq!(speech.names_said(), NAMES_IN_A_SAMPLE);
                for said in speech.said() {
                    let name = letters(&said.name);
                    assert!(!is_rude(&name), "{said:?}");
                    assert_eq!(said.is_new, !is_in_training(&name), "{said:?}");
                }
                names_said += speech.names_said();
                if names_said >= 2000 {
                    break;
                }
            }
            for seed in 0..20 {
                let speech = speak(&voice, temperature, seed, Occasion::Finale);
                let said = speech.said();
                assert_eq!(said.len(), NAMES_IN_THE_FINALE);
                assert!(said.iter().any(|said| said.is_new), "{said:?}");
                assert!(said.iter().all(|said| !is_rude(&letters(&said.name))));
            }
        }
    }

    #[test]
    fn a_machine_that_never_ends_a_name_is_ended_and_one_with_nothing_new_gives_up() {
        let endless = Practice::with(vec![letters("aaaaaaaaaaaaaaaaaaaa")]);
        let voice = voice_that_knows(&endless.counts, 1.0);
        for said in speak(&voice, 0.1, 1, Occasion::Sample).said() {
            assert!(said.name.len() <= LONGEST_NAME, "{said:?}");
        }
        let knows_one = Practice::with(vec![letters("emma")]);
        let voice = voice_that_knows(&knows_one.counts, 3.0);
        let speech = speak(&voice, 0.1, 1, Occasion::Finale);
        assert_eq!(speech.tries, MOST_TRIES);
        assert_eq!(speech.said()[0].name, "emma");
    }
}
