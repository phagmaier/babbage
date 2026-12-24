use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::code_trial::CodeReport;
use crate::names::{SYMBOLS, pair_counts, symbol_name};
use crate::number_text::{number_text, whole_number_text};
use crate::player_code::{CodeValue, Mistake, Program, check_length};
use crate::value::Value;

pub const UNTRIED: &str = "picks –";
const ROLLS: usize = 100;
pub const PICK: &str = "pick";
const LARGEST_GAP: f64 = 2.0;
const ROUNDING: f64 = 1e-9;
const MOST_STEPS_IN_ALL: usize = 50_000_000;
pub const LONGEST_ADVANCE: Duration = Duration::from_millis(8);
const WHAT_A_LETTER_IS: &str =
    "A letter is a whole number here: 0 for the end mark, 1 for a, and so on up to 26 for z.";
pub const PICKER_FROM_THE_GAME: &str = "\
def pick(chances, roll):
    total = 0
    for letter in range(len(chances)):
        total = total + chances[letter]
        if roll < total:
            return letter
";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PickingEntry {
    starter: String,
    shown_after: Vec<Value>,
    #[serde(default)]
    gives_counts: bool,
}

impl PickingEntry {
    pub fn read(self) -> Result<Picking, String> {
        if let Err(mistake) = Program::parse(&self.starter) {
            return Err(format!("the starter code has a mistake. {mistake}"));
        }
        let mut letters = Vec::new();
        for value in &self.shown_after {
            let Value::Letter(letter) = value else {
                return Err("shown_after takes letters, such as [\"q\", \".\"]".to_owned());
            };
            let letter = *letter as usize;
            if letters.contains(&letter) {
                return Err(format!("{} is in shown_after twice", symbol_name(letter)));
            }
            letters.push(letter);
        }
        if letters.is_empty() {
            return Err("shown_after needs at least one letter".to_owned());
        }
        let shown = letters.len();
        let others = (0..SYMBOLS).filter(|letter| !letters[..shown].contains(letter));
        let others: Vec<usize> = others.collect();
        letters.extend(others);
        Ok(Picking {
            starter: self.starter,
            given: if self.gives_counts {
                Given::Counts
            } else {
                Given::Chances
            },
            letters,
            shown,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Given {
    Chances,
    Counts,
}

impl Given {
    fn one(self) -> &'static str {
        match self {
            Self::Chances => "chance",
            Self::Counts => "count",
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Self::Chances => "Chance",
            Self::Counts => "Count",
        }
    }

    fn after(self, letter: usize) -> Vec<f64> {
        match self {
            Self::Chances => chances_after(letter),
            Self::Counts => pair_counts()[letter].next.to_vec(),
        }
    }
}

#[derive(Debug)]
pub struct Picking {
    pub starter: String,
    given: Given,
    letters: Vec<usize>,
    shown: usize,
}

impl Picking {
    pub fn visible_cases(&self) -> usize {
        self.shown
    }

    pub fn teaches_the_picker(&self) -> bool {
        self.given == Given::Chances
    }

    pub fn heading(&self, case: usize, has_picks: bool) -> String {
        let place = place_after(self.letters[case]);
        if has_picks {
            format!("{} and picks {place}", self.given.heading())
        } else {
            format!("Place by place: {}s {place}", self.given.one())
        }
    }

    pub fn case_text(&self, case: usize) -> String {
        format!(
            "{}s {}\n{}",
            self.given.one(),
            place_after(self.letters[case]),
            self.list(case).text()
        )
    }

    pub fn list(&self, case: usize) -> Value {
        Value::List(self.given.after(self.letters[case]))
    }
}

fn place_after(letter: usize) -> String {
    format!("after {}", symbol_name(letter))
}

fn chances_after(letter: usize) -> Vec<f64> {
    let counts = &pair_counts()[letter].next;
    let total: f64 = counts.iter().sum();
    counts.iter().map(|count| count / total).collect()
}

fn roll_at(turn: usize) -> f64 {
    (turn as f64 + 0.5) / ROLLS as f64
}

fn roll_text(turn: usize) -> String {
    format!("{:.3}", roll_at(turn))
}

#[derive(Clone, Copy)]
struct Moment {
    case: usize,
    turn: usize,
}

enum Trouble {
    Mistake {
        mistake: Mistake,
        during: Option<Moment>,
    },
    NotALetter {
        returned: CodeValue,
        during: Moment,
    },
    NoLetter {
        case: usize,
    },
    TooSlow,
}

struct TriedCase {
    letter: usize,
    given: Given,
    list: Vec<f64>,
    chances: Vec<f64>,
    picks: Vec<Option<usize>>,
}

pub struct Trial {
    code: String,
    program: Option<Program>,
    given: Given,
    letters: Vec<usize>,
    shown: usize,
    cases: Vec<TriedCase>,
    steps: usize,
    trouble: Option<Trouble>,
}

impl Trial {
    pub fn begin(picking: &Picking, code: &str) -> Self {
        let parsed = check_length(code).and_then(|()| Program::parse(code));
        let (program, trouble) = match parsed {
            Ok(program) => (Some(program), None),
            Err(mistake) => {
                let during = None;
                (None, Some(Trouble::Mistake { mistake, during }))
            }
        };
        Self {
            code: code.to_owned(),
            program,
            given: picking.given,
            letters: picking.letters.clone(),
            shown: picking.shown,
            cases: Vec::new(),
            steps: 0,
            trouble,
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn advance(&mut self) {
        let started = Instant::now();
        while !self.is_over() && started.elapsed() < LONGEST_ADVANCE {
            self.pick_once();
        }
    }

    pub fn is_over(&self) -> bool {
        self.trouble.is_some() || self.tried().len() == self.letters.len()
    }

    fn tried(&self) -> &[TriedCase] {
        let is_unfinished = self.cases.last().is_some_and(|it| it.picks.len() < ROLLS);
        &self.cases[..self.cases.len() - usize::from(is_unfinished)]
    }

    fn pick_once(&mut self) {
        let Some(program) = &self.program else {
            return;
        };
        if self.tried().len() == self.cases.len() {
            let letter = self.letters[self.cases.len()];
            self.cases.push(TriedCase {
                letter,
                given: self.given,
                list: self.given.after(letter),
                chances: chances_after(letter),
                picks: Vec::new(),
            });
        }
        let case = self.cases.len() - 1;
        let current = &mut self.cases[case];
        let during = Moment {
            case,
            turn: current.picks.len(),
        };
        let list = current.list.iter().copied().map(CodeValue::Number);
        let inputs = [
            CodeValue::List(list.collect()),
            CodeValue::Number(roll_at(during.turn)),
        ];
        self.trouble = match program.call_and_count(PICK, &inputs) {
            Err(mistake) => Some(Trouble::Mistake {
                mistake,
                during: Some(during),
            }),
            Ok(answer) => {
                self.steps += answer.steps;
                match letter_in(&answer.value) {
                    Some(pick) => {
                        current.picks.push(pick);
                        let is_finished = current.picks.len() == ROLLS;
                        if is_finished && current.picks.contains(&None) {
                            Some(Trouble::NoLetter { case })
                        } else {
                            (self.steps > MOST_STEPS_IN_ALL).then_some(Trouble::TooSlow)
                        }
                    }
                    None => Some(Trouble::NotALetter {
                        returned: answer.value,
                        during,
                    }),
                }
            }
        };
    }

    pub fn report(&self) -> CodeReport {
        let tried = self.tried();
        let gap = |case: usize| tried[case].worst().1;
        let is_missed = |case: &usize| {
            let lacks_letters =
                matches!(self.trouble, Some(Trouble::NoLetter { case: it }) if it == *case);
            !lacks_letters && gap(*case) > LARGEST_GAP
        };
        let missed: Vec<usize> = (0..tried.len()).filter(is_missed).collect();
        let shown = missed.iter().copied().filter(|case| *case < self.shown);
        let clearest = shown
            .max_by(|first, second| gap(*first).total_cmp(&gap(*second)))
            .or(missed.first().copied());
        let tallies: Vec<Value> = tried.iter().map(TriedCase::tally).collect();
        let results = tallies
            .iter()
            .map(|tally| format!("picks {}", tally.text()));
        let mut report = CodeReport {
            is_solved: false,
            message: String::new(),
            line: None,
            case_to_show: clearest,
            missed,
            results: results.collect(),
            tallies,
        };
        match (clearest, &self.trouble) {
            (Some(case), _) => report.message = self.what_went_wrong(case),
            (None, Some(trouble)) => self.explain_trouble(trouble, &mut report),
            (None, None) => {
                report.is_solved = true;
                report.message = format!(
                    "All {} cases pass, including {} you hadn’t seen. Every letter comes up about \
                     as often as its {} says.",
                    tried.len(),
                    tried.len() - self.shown,
                    match self.given {
                        Given::Chances => "chance",
                        Given::Counts => "share of the counts",
                    },
                );
            }
        }
        report
    }

    fn explain_trouble(&self, trouble: &Trouble, report: &mut CodeReport) {
        let failed_case = match trouble {
            Trouble::Mistake { mistake, during } => {
                report.line = mistake.line;
                report.message = mistake.to_string();
                if let Some(Moment { case, turn }) = during {
                    report.message += &format!(
                        " This happened in case {}, with the roll {}.",
                        case + 1,
                        roll_text(*turn)
                    );
                }
                during.map(|during| during.case)
            }
            Trouble::NotALetter { returned, during } => {
                let Moment { case, turn } = *during;
                report.message = format!(
                    "Case {}: with the roll {}, pick returned {}. {}",
                    case + 1,
                    roll_text(turn),
                    returned_text(returned),
                    self.cases[case].why_not_a_letter(returned)
                );
                Some(case)
            }
            Trouble::NoLetter { case } => {
                report.message = format!("Case {}: {}", case + 1, self.cases[*case].what_is_lost());
                Some(*case)
            }
            Trouble::TooSlow => {
                let picked: usize = self.cases.iter().map(|case| case.picks.len()).sum();
                let [most, picked_text, all, each] = [
                    MOST_STEPS_IN_ALL,
                    picked,
                    self.letters.len() * ROLLS,
                    self.steps / picked.max(1),
                ]
                .map(|count| whole_number_text(count as f64));
                report.message = format!(
                    "Your code was stopped after {most} steps in all, with {picked_text} of {all} \
                     letters picked. Each pick takes about {each} steps, but going through the 27 \
                     {}s once takes only a few hundred.",
                    self.given.one()
                );
                None
            }
        };
        report.case_to_show = failed_case;
        report.missed = failed_case.into_iter().collect();
    }

    fn what_went_wrong(&self, case: usize) -> String {
        let tried = self.tried();
        let shown = &tried[case];
        let in_every_case =
            |holds: fn(&TriedCase) -> bool| self.trouble.is_none() && tried.iter().all(holds);
        let ignores_chances =
            self.trouble.is_none() && tried.iter().all(|it| it.picks == tried[0].picks);
        let meaning = match shown.only_pick() {
            Some(pick) if ignores_chances => format!(
                "{} came up for every roll in every case. The letter has to depend on the roll and \
                 on the {}s.",
                symbol_name(pick),
                self.given.one()
            ),
            Some(pick) if in_every_case(TriedCase::takes_the_first_counted) => format!(
                "{} came up for all {ROLLS} rolls. It is the first letter with any counts {}. A \
                 roll is always below 1, so even a single count is above it. Compare the roll with \
                 shares of all the counts instead.",
                symbol_name(pick),
                place_after(shown.letter)
            ),
            Some(pick) if in_every_case(TriedCase::takes_the_likeliest) => format!(
                "{} came up for all {ROLLS} rolls. It is the likeliest letter {}, but {}, so it \
                 should come up {}. If Babbage always takes the likeliest letter, it makes the same \
                 name every time.",
                symbol_name(pick),
                place_after(shown.letter),
                match self.given {
                    Given::Chances =>
                        format!("its chance is only {}", number_text(shown.chances[pick])),
                    Given::Counts => format!(
                        "it has only {} of the {} counts",
                        whole_number_text(shown.list[pick]),
                        whole_number_text(shown.total())
                    ),
                },
                about(shown.chances[pick])
            ),
            _ if ignores_chances => format!(
                "{} Every case got the same letters for the same rolls, so the {}s made no \
                 difference.",
                shown.miscount(),
                self.given.one()
            ),
            _ => shown.explanation(),
        };
        format!("Case {}: {meaning}", case + 1)
    }
}

impl TriedCase {
    fn times(&self, letter: usize) -> usize {
        let picks = self.picks.iter();
        picks.filter(|pick| **pick == Some(letter)).count()
    }

    fn tally(&self) -> Value {
        Value::List((0..SYMBOLS).map(|it| self.times(it) as f64).collect())
    }

    fn worst(&self) -> (usize, f64) {
        let gaps = self.chances.iter().enumerate().map(|(letter, chance)| {
            let gap = (self.times(letter) as f64 - chance * ROLLS as f64).abs();
            (letter, gap)
        });
        gaps.fold(
            (0, 0.0),
            |worst, it| if it.1 > worst.1 { it } else { worst },
        )
    }

    fn only_pick(&self) -> Option<usize> {
        let first = *self.picks.first()?;
        first.filter(|_| self.picks.iter().all(|pick| *pick == first))
    }

    fn takes_the_likeliest(&self) -> bool {
        let is_beaten = |pick: usize| self.chances.iter().any(|it| *it > self.chances[pick]);
        self.only_pick().is_some_and(|pick| !is_beaten(pick))
    }

    fn total(&self) -> f64 {
        self.list.iter().sum()
    }

    fn takes_the_first_counted(&self) -> bool {
        self.given == Given::Counts
            && self.only_pick() == self.list.iter().position(|count| *count > 0.0)
    }

    fn standing(&self, letter: usize) -> String {
        let place = place_after(self.letter);
        match self.given {
            Given::Chances => format!(
                "its chance {place} is {}",
                number_text(self.chances[letter])
            ),
            Given::Counts => format!(
                "it has {} of the {} counts {place}",
                match self.list[letter] {
                    0.0 => "none".to_owned(),
                    count => whole_number_text(count),
                },
                whole_number_text(self.total())
            ),
        }
    }

    fn miscount(&self) -> String {
        let (letter, _) = self.worst();
        let chance = self.chances[letter];
        let came_up = match self.times(letter) {
            0 => "never came up".to_owned(),
            1 => "came up once".to_owned(),
            times => format!("came up {times} times"),
        };
        format!(
            "{} {came_up} in {ROLLS} rolls, but {}, so it should {}.",
            symbol_name(letter),
            self.standing(letter),
            match chance {
                0.0 => "never come up".to_owned(),
                _ => format!("come up {}", about(chance)),
            }
        )
    }

    fn explanation(&self) -> String {
        let miscount = self.miscount();
        if let Some(letter) = self.only_pick() {
            if self.list[letter] > 0.0 && self.fits_another_total() {
                format!("{miscount} {}", self.why_another_total_fails())
            } else {
                format!("{miscount} The roll made no difference.")
            }
        } else if self.is_one_too_far() {
            format!(
                "{miscount} Every pick is one letter too far along. Check that a letter’s own {} \
                 is in the total before the roll is compared with it.",
                self.given.one()
            )
        } else if self.compares_one_at_a_time() {
            format!("{miscount} {}", self.why_one_at_a_time_fails())
        } else if self.fits_another_total() {
            format!("{miscount} {}", self.why_another_total_fails())
        } else {
            miscount
        }
    }

    fn what_is_lost(&self) -> String {
        let lost = self.picks.iter().filter(|pick| pick.is_none()).count();
        if lost == ROLLS {
            return "pick never returned a letter. Whatever the roll is, the code has to reach a \
                    return with a letter’s number after it."
                .to_owned();
        }
        let first = self.picks.iter().position(Option::is_none);
        let start = format!(
            "with the roll {}, pick returned nothing.",
            roll_text(first.unwrap_or_default())
        );
        if self.compares_one_at_a_time() {
            format!("{start} {}", self.why_one_at_a_time_fails())
        } else if self.fits_another_total() {
            format!("{start} {}", self.why_another_total_fails())
        } else {
            format!(
                "{start} That happened for {lost} of the {ROLLS} rolls, but every roll has to end \
                 in a letter."
            )
        }
    }

    fn compares_one_at_a_time(&self) -> bool {
        let mut leftovers = Vec::new();
        for (turn, pick) in self.picks.iter().enumerate() {
            let roll = roll_at(turn);
            match self.chances.iter().position(|chance| roll < *chance) {
                Some(letter) if *pick != Some(letter) => return false,
                Some(_) => {}
                None => leftovers.push(*pick),
            }
        }
        !leftovers.is_empty() && leftovers.iter().all(|pick| *pick == leftovers[0])
    }

    fn why_one_at_a_time_fails(&self) -> String {
        let largest = self.chances.iter().copied().fold(0.0, f64::max);
        format!(
            "The largest chance here is {}, so a roll above that is bigger than every single \
             chance. Add the chances up as you go, and compare the roll with the total so far.",
            number_text(largest)
        )
    }

    fn fits_another_total(&self) -> bool {
        if self.given == Given::Chances {
            return false;
        }
        let first_drop = self.picks.windows(2).position(|pair| pair[1] < pair[0]);
        let (walked, left_over) = self
            .picks
            .split_at(first_drop.map_or(self.picks.len(), |turn| turn + 1));
        if left_over.iter().any(|pick| *pick != left_over[0]) {
            return false;
        }
        let (mut lowest, mut highest) = (0.0_f64, f64::INFINITY);
        for turn in 0..self.picks.len() {
            let pick = walked.get(turn).copied().flatten();
            let (start, end) = match pick.filter(|letter| self.list[*letter] > 0.0) {
                Some(letter) => {
                    let before: f64 = self.list[..letter].iter().sum();
                    (before, before + self.list[letter])
                }
                None => (self.total(), f64::INFINITY),
            };
            lowest = lowest.max(start / roll_at(turn));
            highest = highest.min(end / roll_at(turn));
        }
        lowest <= highest * (1.0 + ROUNDING)
    }

    fn why_another_total_fails(&self) -> String {
        format!(
            "That fits counts divided by a number other than their total. The counts {} add up to \
             {}, and every list has a total of its own.",
            place_after(self.letter),
            whole_number_text(self.total())
        )
    }

    fn is_one_too_far(&self) -> bool {
        let mut numbered = self.picks.iter().enumerate();
        numbered.all(|(turn, pick)| *pick == Some(self.right_letter(roll_at(turn)) + 1))
    }

    fn right_letter(&self, roll: f64) -> usize {
        let mut total = 0.0;
        let reaches = |chance: &f64| {
            total += chance;
            roll < total
        };
        let found = self.chances.iter().position(reaches);
        found.unwrap_or(SYMBOLS - 1)
    }

    fn why_not_a_letter(&self, returned: &CodeValue) -> String {
        match returned {
            CodeValue::Number(number) if self.list.contains(number) => format!(
                "That is a letter’s {}, not the letter. {WHAT_A_LETTER_IS}",
                self.given.one()
            ),
            CodeValue::Number(number) if self.chances.contains(number) => {
                format!("That is a letter’s chance, not the letter. {WHAT_A_LETTER_IS}")
            }
            _ => WHAT_A_LETTER_IS.to_owned(),
        }
    }
}

fn about(chance: f64) -> String {
    match (chance * ROLLS as f64).round() {
        0.0 => "less than once".to_owned(),
        1.0 => "about once".to_owned(),
        times => format!("about {times} times"),
    }
}

pub fn letter_in(returned: &CodeValue) -> Option<Option<usize>> {
    match returned {
        CodeValue::Nothing => Some(None),
        CodeValue::Number(number) => (0..SYMBOLS)
            .find(|letter| *letter as f64 == *number)
            .map(Some),
        _ => None,
    }
}

pub fn returned_text(returned: &CodeValue) -> String {
    match returned {
        CodeValue::Nothing => "nothing".to_owned(),
        CodeValue::Truth(true) => "True".to_owned(),
        CodeValue::Truth(false) => "False".to_owned(),
        CodeValue::Number(number) => number_text(*number),
        CodeValue::Text(_) => "text".to_owned(),
        CodeValue::List(_) => "a list".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;

    const ROLL_THE_DICE: &str = include_str!("../../../game/levels/3-03.toml");
    const COUNTS_AND_A_ROLL: &str = include_str!("../../../game/levels/skip-3-02-and-3-03.toml");
    const WALK_OVER_COUNTS: &str = "\
def pick(counts, roll):
    total = 0
    for letter in range(len(counts)):
        total = total + counts[letter] / sum(counts)
        if roll < total:
            return letter
";
    const WALK: &str = PICKER_FROM_THE_GAME;

    fn lesson() -> Picking {
        let level = Level::parse("3-03.toml", ROLL_THE_DICE).unwrap();
        level.picking.unwrap()
    }

    fn challenge() -> Picking {
        let level = Level::parse("skip-3-02-and-3-03.toml", COUNTS_AND_A_ROLL).unwrap();
        level.picking.unwrap()
    }

    fn try_out(code: &str) -> CodeReport {
        try_in(&lesson(), code)
    }

    fn try_in(picking: &Picking, code: &str) -> CodeReport {
        let mut trial = Trial::begin(picking, code);
        while !trial.is_over() {
            trial.advance();
        }
        trial.report()
    }

    fn pick_with(body: &str) -> String {
        format!("def pick(chances, roll):\n{body}\n")
    }

    #[test]
    fn a_right_picker_passes_whatever_order_it_uses() {
        let backward = WALK.replace("range(len(chances))", "range(26, -1, -1)");
        let from_the_middle = WALK.replace(
            "for letter in range(len(chances)):",
            "for step in range(27):\n        letter = (step * 7 + 13) % 27",
        );
        let likeliest_first = pick_with(
            "    left = range(27)
    while len(left) > 1:
        best = left[0]
        for letter in left:
            if chances[letter] > chances[best]:
                best = letter
        if roll < chances[best]:
            return best
        roll -= chances[best]
        others = []
        for letter in left:
            if letter != best:
                others.append(letter)
        left = others
    return left[0]",
        );
        let from_a_bag = pick_with(
            "    bag = []
    for letter, chance in enumerate(chances):
        bag += [letter] * int(chance * 1000)
    return bag[int(roll * len(bag))]",
        );
        let up_to_the_total = WALK.replace("roll < total", "roll <= total");
        for code in [
            WALK,
            &backward,
            &from_the_middle,
            &likeliest_first,
            &from_a_bag,
            &up_to_the_total,
        ] {
            let report = try_out(code);
            assert!(report.is_solved, "{code}{}", report.message);
            assert_eq!(report.missed, []);
            assert_eq!(report.tallies.len(), SYMBOLS);
            assert_eq!(
                report.message,
                "All 27 cases pass, including 24 you hadn’t seen. Every letter comes up about as \
                 often as its chance says."
            );
        }
    }

    #[test]
    fn every_wrong_way_of_picking_is_told_apart() {
        let singly = "    for letter in range(27):
        if roll < chances[letter]:
            return letter";
        let likeliest = "    best = 0
    for letter in range(27):
        if chances[letter] > chances[best]:
            best = letter
    return best";
        let too_late = "    total = 0
    for letter in range(27):
        if roll < total:
            return letter
        total += chances[letter]
    return 26";
        for (body, case, message) in [
            (
                likeliest,
                1,
                "Case 2: “a” came up for all 100 rolls. It is the likeliest letter after the end \
                 mark, but its chance is only 0.11, so it should come up about 11 times. If \
                 Babbage always takes the likeliest letter, it makes the same name every time.",
            ),
            (
                "    return int(roll * 27)",
                0,
                "Case 1: “u” came up 3 times in 100 rolls, but its chance after “q” is 0.97, so \
                 it should come up about 97 times. Every case got the same letters for the same \
                 rolls, so the chances made no difference.",
            ),
            (
                "    return 5",
                0,
                "Case 1: “e” came up for every roll in every case. The letter has to depend on \
                 the roll and on the chances.",
            ),
            (
                "    roll < 1",
                0,
                "Case 1: pick never returned a letter. Whatever the roll is, the code has to reach \
                 a return with a letter’s number after it.",
            ),
            (
                singly,
                0,
                "Case 1: with the roll 0.975, pick returned nothing. The largest chance here is \
                 0.97, so a roll above that is bigger than every single chance. Add the chances \
                 up as you go, and compare the roll with the total so far.",
            ),
            (
                &format!("{singly}\n    return 0"),
                1,
                "Case 2: the end mark came up 89 times in 100 rolls, but its chance after the end \
                 mark is 0, so it should never come up. The largest chance here is 0.11, so a \
                 roll above that is bigger than every single chance. Add the chances up as you \
                 go, and compare the roll with the total so far.",
            ),
            (
                too_late,
                0,
                "Case 1: “v” came up 97 times in 100 rolls, but its chance after “q” is 0, so it \
                 should never come up. Every pick is one letter too far along. Check that a \
                 letter’s own chance is in the total before the roll is compared with it.",
            ),
            (
                "    if roll < 0.95:\n        return 21\n    return",
                0,
                "Case 1: with the roll 0.955, pick returned nothing. That happened for 5 of the \
                 100 rolls, but every roll has to end in a letter.",
            ),
        ] {
            let report = try_out(&pick_with(body));
            assert_eq!(report.message, message, "{body}");
            assert_eq!(report.case_to_show, Some(case), "{body}");
            assert!(report.missed.contains(&case), "{body}");
            assert!(!report.is_solved, "{body}");
            assert_eq!(report.line, None, "{body}");
        }
    }

    #[test]
    fn the_challenge_takes_counts_that_are_shared_out_and_then_picked_from() {
        let scaled_roll = WALK_OVER_COUNTS
            .replace(" / sum(counts)", "")
            .replace("roll < total", "roll * sum(counts) < total");
        let from_a_bag = "\
def pick(counts, roll):
    bag = []
    for letter, count in enumerate(counts):
        bag += [letter] * count
    return bag[int(roll * len(bag))]
";
        for code in [WALK_OVER_COUNTS, &scaled_roll, from_a_bag] {
            let report = try_in(&challenge(), code);
            assert!(report.is_solved, "{code}{}", report.message);
            assert_eq!(
                report.message,
                "All 27 cases pass, including 24 you hadn’t seen. Every letter comes up about as \
                 often as its share of the counts says."
            );
        }
    }

    #[test]
    fn every_wrong_way_of_picking_from_counts_is_told_apart() {
        let divided_by = |total: &str| WALK_OVER_COUNTS.replace("sum(counts)", total);
        let starter = challenge().starter;
        let first_counted = "Case 1: the end mark came up for all 100 rolls. It is the first \
            letter with any counts after “q”. A roll is always below 1, so even a single count is \
            above it. Compare the roll with shares of all the counts instead.";
        let singly = "\
def pick(counts, roll):
    for letter in range(27):
        if roll < counts[letter] / sum(counts):
            return letter
";
        let too_late = "\
def pick(counts, roll):
    total = 0
    for letter in range(27):
        if roll * sum(counts) < total:
            return letter
        total += counts[letter]
    return 26
";
        let likeliest = "\
def pick(counts, roll):
    best = 0
    for letter in range(27):
        if counts[letter] > counts[best]:
            best = letter
    return best
";
        for (code, message) in [
            (starter.as_str(), first_counted),
            (WALK, first_counted),
            (
                &divided_by("27"),
                "Case 2: “a” came up 100 times in 100 rolls, but it has 727 of the 6,857 counts \
                 after the end mark, so it should come up about 11 times. That fits counts divided \
                 by a number other than their total. The counts after the end mark add up to \
                 6,857, and every list has a total of its own.",
            ),
            (
                &divided_by("1000"),
                "Case 1: with the roll 0.065, pick returned nothing. That fits counts divided by a \
                 number other than their total. The counts after “q” add up to 59, and every list \
                 has a total of its own.",
            ),
            (
                &format!("{}    return 0\n", divided_by("6857")),
                "Case 1: the end mark came up 99 times in 100 rolls, but it has 1 of the 59 counts \
                 after “q”, so it should come up about 2 times. That fits counts divided by a \
                 number other than their total. The counts after “q” add up to 59, and every list \
                 has a total of its own.",
            ),
            (
                singly,
                "Case 1: with the roll 0.975, pick returned nothing. The largest chance here is \
                 0.97, so a roll above that is bigger than every single chance. Add the chances \
                 up as you go, and compare the roll with the total so far.",
            ),
            (
                too_late,
                "Case 1: “v” came up 97 times in 100 rolls, but it has none of the 59 counts after \
                 “q”, so it should never come up. Every pick is one letter too far along. Check \
                 that a letter’s own count is in the total before the roll is compared with it.",
            ),
            (
                likeliest,
                "Case 2: “a” came up for all 100 rolls. It is the likeliest letter after the end \
                 mark, but it has only 727 of the 6,857 counts, so it should come up about 11 \
                 times. If Babbage always takes the likeliest letter, it makes the same name \
                 every time.",
            ),
            (
                "def pick(counts, roll):\n    for letter in range(27):\n        if counts[letter] / \
                 sum(counts) > 0.5:\n            return letter\n    return 0",
                "Case 2: the end mark came up 100 times in 100 rolls, but it has none of the 6,857 \
                 counts after the end mark, so it should never come up. The roll made no \
                 difference.",
            ),
            (
                "def pick(counts, roll):\n    return int(roll * 27)",
                "Case 1: “u” came up 3 times in 100 rolls, but it has 57 of the 59 counts after \
                 “q”, so it should come up about 97 times. Every case got the same letters for \
                 the same rolls, so the counts made no difference.",
            ),
            (
                "def pick(counts, roll):\n    return 5",
                "Case 1: “e” came up for every roll in every case. The letter has to depend on \
                 the roll and on the counts.",
            ),
            (
                "def pick(counts, roll):\n    return counts[21]",
                "Case 1: with the roll 0.005, pick returned 57. That is a letter’s count, not the \
                 letter. A letter is a whole number here: 0 for the end mark, 1 for a, and so on \
                 up to 26 for z.",
            ),
            (
                "def pick(counts, roll):\n    return counts[21] / sum(counts)",
                "Case 1: with the roll 0.005, pick returned 0.97. That is a letter’s chance, not \
                 the letter. A letter is a whole number here: 0 for the end mark, 1 for a, and so \
                 on up to 26 for z.",
            ),
        ] {
            let report = try_in(&challenge(), code);
            assert_eq!(report.message, message, "{code}");
            assert!(!report.is_solved, "{code}");
        }
    }

    #[test]
    fn the_code_a_level_starts_with_ignores_the_roll() {
        let report = try_out(&lesson().starter);
        assert_eq!(
            report.message,
            "Case 2: the end mark came up 100 times in 100 rolls, but its chance after the end \
             mark is 0, so it should never come up. The roll made no difference."
        );
    }

    #[test]
    fn anything_but_a_letter_is_explained() {
        for (returned, message) in [
            (
                "chances[21]",
                "returned 0.97. That is a letter’s chance, not the letter. A letter is",
            ),
            (
                "roll * 27",
                "returned 0.14. A letter is a whole number here",
            ),
            ("27", "returned 27. A letter is"),
            ("0 - 1", "returned −1. A letter is"),
            ("'u'", "returned text. A letter is"),
            ("(1, 2)", "returned a list. A letter is"),
            ("roll < 1", "returned True. A letter is"),
        ] {
            let report = try_out(&pick_with(&format!("    return {returned}")));
            let start = format!("Case 1: with the roll 0.005, pick {message}");
            assert!(report.message.starts_with(&start), "{}", report.message);
            assert_eq!((report.case_to_show, report.missed), (Some(0), vec![0]));
        }
    }

    #[test]
    fn a_mistake_gives_its_line_and_when_it_happened() {
        for (code, line, message) in [
            (
                "def pick(chances, roll)\n    return 0",
                Some(1),
                "Line 1: There should be a “:” at the end of the “def” line, but here is the end \
                 of the line.",
            ),
            (
                "def choose(chances, roll):\n    return 0",
                None,
                "There is no function called “pick”. Start one with “def pick”. This happened in \
                 case 1, with the roll 0.005.",
            ),
            (
                &pick_with("    if roll > 0.5:\n        return letter\n    return 0"),
                Some(3),
                "This happened in case 1, with the roll 0.505.",
            ),
            (
                &pick_with("    while True:\n        roll = roll"),
                Some(2),
                "and was still going, so the code was stopped. Check that something ends it. This \
                 happened in case 1, with the roll 0.005.",
            ),
        ] {
            let report = try_out(code);
            assert!(report.message.ends_with(message), "{}", report.message);
            assert_eq!(report.line, line, "{code}");
            assert_eq!(report.tallies, []);
        }
    }

    #[test]
    fn many_slow_picks_are_stopped_and_never_hold_up_the_game() {
        let slow = pick_with(&format!(
            "    for round in range(90000):\n        pass\n{}",
            WALK.split_once('\n').unwrap().1
        ));
        let mut trial = Trial::begin(&lesson(), &slow);
        let mut longest = Duration::ZERO;
        while !trial.is_over() {
            let started = Instant::now();
            trial.advance();
            longest = longest.max(started.elapsed());
        }
        assert!(longest < Duration::from_millis(200), "{longest:?}");
        let report = trial.report();
        assert!(!report.is_solved);
        assert!(
            report
                .message
                .starts_with("Your code was stopped after 50,000,000 steps in all, with "),
            "{}",
            report.message
        );
        assert_eq!((report.case_to_show, report.missed), (None, vec![]));
    }

    #[test]
    fn code_that_is_far_too_long_is_not_run() {
        let report = try_out(&"#".repeat(20_001));
        assert_eq!(
            report.message,
            "The code has 20,001 characters, and the most is 20,000."
        );
    }

    #[test]
    fn a_malformed_lesson_is_explained() {
        for (sound, broken, problem) in [
            (
                "return 0",
                "return )",
                "the starter code has a mistake. Line 5:",
            ),
            ("[\"q\", \".\", \"a\"]", "[]", "needs at least one letter"),
            ("\".\", \"a\"]", "\"q\"]", "“q” is in shown_after twice"),
            ("\".\", \"a\"]", "3]", "shown_after takes letters"),
            ("starter =", "begins =", "unknown field `begins`"),
            ("title", "cases = []\ntitle", "unknown field `cases`"),
            (
                "[picking]",
                "[training_loop]\nclue = 2\nanswer = 10\nfirst_setting = 0\nstep_size = 0.1\nrounds = 6\nerror_limit = 1\n[picking]",
                "only have one of training_loop, picking, and speaking",
            ),
        ] {
            assert!(ROLL_THE_DICE.contains(sound), "{sound}");
            let text = ROLL_THE_DICE.replacen(sound, broken, 1);
            let message = Level::parse("3-03.toml", &text).unwrap_err().to_string();
            assert!(message.contains(problem), "{message}");
        }
    }
}
