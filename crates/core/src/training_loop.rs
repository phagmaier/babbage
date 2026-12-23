use serde::{Deserialize, Serialize};

use crate::board::PartKind;
use crate::number_text::number_text;
use crate::value::Value;

const SHOWN_ERROR_STEPS_PER_UNIT: f64 = 100.0;
const SOUND_ORDER: [LoopStep; 4] = LoopStep::ALL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopStep {
    Guess,
    Blame,
    Turn,
    Clear,
}

impl LoopStep {
    pub const ALL: [Self; 4] = [Self::Guess, Self::Blame, Self::Turn, Self::Clear];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|step| step.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Guess => "guess",
            Self::Blame => "blame",
            Self::Turn => "turn",
            Self::Clear => "clear",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Guess => "Guess",
            Self::Blame => "Blame",
            Self::Turn => "Turn",
            Self::Clear => "Clear",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Guess => "Multiply clue and dial",
            Self::Blame => "Add blame to the dial",
            Self::Turn => "Step against the blame",
            Self::Clear => "Set the blame to 0",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepOrder {
    steps: Vec<String>,
}

impl StepOrder {
    pub fn of(steps: &[LoopStep]) -> Self {
        let names = steps.iter().map(|step| step.name().to_owned());
        Self {
            steps: names.collect(),
        }
    }

    pub fn restore(&self) -> Option<Vec<LoopStep>> {
        let mut steps = Vec::new();
        for name in &self.steps {
            let step = LoopStep::from_name(name).filter(|step| !steps.contains(step))?;
            steps.push(step);
        }
        Some(steps)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainingLoop {
    clue: f64,
    answer: f64,
    first_setting: f64,
    step_size: f64,
    rounds: usize,
    error_limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StepResult {
    Guess {
        guess: f64,
    },
    Blame {
        left_over: f64,
        new: f64,
        guess: f64,
        guess_now: f64,
    },
    NoGuess,
    Turn {
        blame: f64,
        setting: f64,
    },
    Clear,
}

impl StepResult {
    pub fn text(self) -> String {
        match self {
            Self::Guess { guess } => format!("guess {}", number_text(guess)),
            Self::Blame { left_over, new, .. } => {
                format!("blame {}", number_text(left_over + new))
            }
            Self::NoGuess => "no guess yet".to_owned(),
            Self::Turn { setting, .. } => format!("dial {}", number_text(setting)),
            Self::Clear => "blame 0".to_owned(),
        }
    }

    pub fn note(self) -> String {
        match self {
            Self::Blame { left_over, new, .. } if left_over != 0.0 => {
                let sign = if new < 0.0 { "−" } else { "+" };
                format!(
                    "{} {sign} {}",
                    number_text(left_over),
                    number_text(new.abs())
                )
            }
            Self::Blame {
                guess, guess_now, ..
            } if guess != guess_now => "from old guess".to_owned(),
            _ => String::new(),
        }
    }

    pub fn is_blame(self) -> bool {
        matches!(self, Self::Blame { .. } | Self::Clear)
    }
}

#[derive(Debug, PartialEq)]
pub struct Round {
    pub results: Vec<StepResult>,
    pub error: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct LoopRun {
    pub first_error: f64,
    pub rounds: Vec<Round>,
    pub is_solved: bool,
    pub message: String,
}

impl LoopRun {
    pub fn share_of_worst(&self, error: f64) -> f64 {
        let errors = self.rounds.iter().filter_map(|round| round.error);
        let worst = errors.fold(self.first_error, f64::max);
        let share = error / worst;
        if share.is_finite() { share } else { 1.0 }
    }
}

struct Learner<'a> {
    lesson: &'a TrainingLoop,
    setting: f64,
    blame: f64,
    guess: Option<f64>,
}

impl Learner<'_> {
    fn take(&mut self, step: LoopStep) -> StepResult {
        let guess_now = self.lesson.guess_at(self.setting);
        match step {
            LoopStep::Guess => {
                self.guess = Some(guess_now);
                StepResult::Guess { guess: guess_now }
            }
            LoopStep::Blame => {
                let Some(guess) = self.guess else {
                    return StepResult::NoGuess;
                };
                let left_over = self.blame;
                let new = self.lesson.blame_from(guess, self.setting);
                self.blame = result_of(PartKind::SplitBackward, 0, &[left_over, new], &[]);
                StepResult::Blame {
                    left_over,
                    new,
                    guess,
                    guess_now,
                }
            }
            LoopStep::Turn => {
                let step_size = [self.lesson.step_size];
                let now = [self.setting, self.blame];
                self.setting = result_of(PartKind::Step, 0, &now, &step_size);
                StepResult::Turn {
                    blame: self.blame,
                    setting: self.setting,
                }
            }
            LoopStep::Clear => {
                self.blame = 0.0;
                StepResult::Clear
            }
        }
    }

    fn go_around(&mut self, steps: &[LoopStep]) -> Round {
        let mut results = Vec::new();
        for step in steps {
            let result = self.take(*step);
            results.push(result);
            if result == StepResult::NoGuess {
                return Round {
                    results,
                    error: None,
                };
            }
        }
        Round {
            results,
            error: Some(self.lesson.error_at(self.setting)),
        }
    }
}

fn result_of(part: PartKind, output: usize, inputs: &[f64], dials: &[f64]) -> f64 {
    let inputs: Vec<Value> = inputs.iter().copied().map(Value::Number).collect();
    part.outputs(&inputs, dials)[output].numbers()[0]
}

pub fn error_text(error: f64) -> String {
    number_text((error * SHOWN_ERROR_STEPS_PER_UNIT).round() / SHOWN_ERROR_STEPS_PER_UNIT)
}

impl TrainingLoop {
    pub fn check(&self) -> Result<(), String> {
        let numbers = [self.clue, self.answer, self.first_setting];
        if !numbers.iter().all(|number| number.is_finite()) {
            return Err("the training_loop needs ordinary numbers".to_owned());
        }
        let has_room = [self.step_size, self.error_limit]
            .iter()
            .all(|number| number.is_finite() && *number > 0.0);
        if !has_room {
            return Err("the step_size and error_limit need to be above 0".to_owned());
        }
        if self.error_at(self.first_setting) < self.error_limit {
            return Err("the error starts below the error_limit".to_owned());
        }
        if !self.run(&SOUND_ORDER).is_solved {
            return Err(format!(
                "a sound training_loop doesn’t get below the error_limit in {} rounds",
                self.rounds
            ));
        }
        Ok(())
    }

    pub fn setup(&self) -> String {
        format!(
            "Here guess = clue × dial. The clue is {} and the answer is {}. Every run starts with \
             the dial at {} and uses a step size of {}.",
            number_text(self.clue),
            number_text(self.answer),
            number_text(self.first_setting),
            number_text(self.step_size)
        )
    }

    pub fn rounds(&self) -> usize {
        self.rounds
    }

    pub fn run(&self, steps: &[LoopStep]) -> LoopRun {
        let mut learner = Learner {
            lesson: self,
            setting: self.first_setting,
            blame: 0.0,
            guess: None,
        };
        let mut rounds: Vec<Round> = Vec::new();
        while rounds.len() < self.rounds && rounds.iter().all(|round| round.error.is_some()) {
            rounds.push(learner.go_around(steps));
        }
        let last_error = rounds.last().and_then(|round| round.error);
        let is_solved = last_error.is_some_and(|error| error < self.error_limit);
        let first_error = self.error_at(self.first_setting);
        let message = if is_solved {
            format!(
                "The error fell from {} to {} in {} rounds. Babbage turned its dial to {} by itself.",
                error_text(first_error),
                error_text(last_error.unwrap_or_default()),
                self.rounds,
                number_text(learner.setting)
            )
        } else {
            self.what_went_wrong(steps, &rounds)
        };
        LoopRun {
            first_error,
            rounds,
            is_solved,
            message,
        }
    }

    fn what_went_wrong(&self, steps: &[LoopStep], rounds: &[Round]) -> String {
        let has = |step| steps.contains(&step);
        let results = || {
            let numbered = rounds.iter().enumerate();
            numbered.flat_map(|(round, it)| it.results.iter().map(move |step| (round + 1, *step)))
        };
        let nothing_changed = format!(
            "the dial stays at {} and the error stays at {}.",
            number_text(self.first_setting),
            error_text(self.error_at(self.first_setting))
        );
        if steps.is_empty() {
            return "There are no steps in the loop yet.".to_owned();
        }
        if results().any(|(_, result)| result == StepResult::NoGuess) {
            return if has(LoopStep::Guess) {
                "Round 1 stopped at Blame, because Babbage hadn’t made a guess yet. Without a \
                 guess, there is no error to send blame back from."
            } else {
                "Round 1 stopped at Blame, because nothing in the loop makes a guess. Without a \
                 guess, there is no error to send blame back from."
            }
            .to_owned();
        }
        if !has(LoopStep::Turn) {
            return format!("Nothing in the loop turns the dial, so {nothing_changed}");
        }
        if !has(LoopStep::Blame) {
            return format!(
                "Nothing in the loop works out blame. Turn has none to use, so {nothing_changed}"
            );
        }
        let turns_with_blame =
            results().any(|(_, it)| matches!(it, StepResult::Turn { blame, .. } if blame != 0.0));
        if !turns_with_blame {
            return format!(
                "Clear sets the blame back to 0 before Turn gets to use it. Turn always finds 0, so {nothing_changed}"
            );
        }
        let last_error = rounds.last().and_then(|round| round.error);
        let too_high = format!(
            "After {} rounds the error is {}, but it has to be below {}.",
            rounds.len(),
            error_text(last_error.unwrap_or(f64::INFINITY)),
            number_text(self.error_limit)
        );
        let reason = results().find_map(|(round, result)| match result {
            StepResult::Blame { left_over, new, .. } if left_over != 0.0 => Some(format!(
                "In round {round} the new blame was {}, but {} from round {} was still there, so \
                 the dial’s blame became {}. Old blame keeps piling up, and it pushes the dial far \
                 past its best setting.",
                number_text(new),
                number_text(left_over),
                round - 1,
                number_text(left_over + new)
            )),
            _ => None,
        });
        let reason = reason.or_else(|| {
            results().find_map(|(round, result)| match result {
                StepResult::Blame {
                    guess, guess_now, ..
                } if guess != guess_now => Some(format!(
                    "In round {round} Blame worked from the guess {}, but Turn had moved the dial \
                     since then, and the guess would now be {}. Blame from an old guess keeps \
                     pushing the dial after it has passed its best setting.",
                    number_text(guess),
                    number_text(guess_now)
                )),
                _ => None,
            })
        });
        match reason {
            Some(reason) => format!("{too_high} {reason}"),
            None => too_high,
        }
    }

    fn guess_at(&self, setting: f64) -> f64 {
        result_of(PartKind::Multiply, 0, &[self.clue, setting], &[])
    }

    fn error_at(&self, setting: f64) -> f64 {
        let guess = self.guess_at(setting);
        result_of(PartKind::Error, 0, &[guess, self.answer], &[])
    }

    fn blame_from(&self, guess: f64, setting: f64) -> f64 {
        let for_guess = result_of(PartKind::ErrorBackward, 0, &[guess, self.answer], &[]);
        let backward = PartKind::MultiplyBackward;
        result_of(backward, 1, &[self.clue, setting, for_guess], &[])
    }
}

#[cfg(test)]
mod tests {
    use super::LoopStep::{Blame, Clear, Guess, Turn};
    use super::*;
    use crate::level::Level;

    const THE_LOOP: &str = include_str!("../../../game/levels/2-08.toml");
    const TINY_NUDGE: f64 = 1e-4;

    fn lesson() -> TrainingLoop {
        let level = Level::parse("2-08.toml", THE_LOOP).unwrap();
        level.training_loop.unwrap()
    }

    fn every_order() -> Vec<Vec<LoopStep>> {
        let mut orders = vec![Vec::new()];
        let mut index = 0;
        while index < orders.len() {
            for step in LoopStep::ALL {
                if !orders[index].contains(&step) {
                    let longer = [orders[index].as_slice(), &[step]].concat();
                    orders.push(longer);
                }
            }
            index += 1;
        }
        orders
    }

    fn errors(run: &LoopRun) -> Vec<String> {
        let errors = run.rounds.iter().filter_map(|round| round.error);
        errors.map(error_text).collect()
    }

    #[test]
    fn exactly_the_orders_with_fresh_guesses_and_fresh_blame_pass() {
        let orders = every_order();
        assert_eq!(orders.len(), 65);
        let lesson = lesson();
        let passing: Vec<_> = orders
            .into_iter()
            .filter(|order| lesson.run(order).is_solved)
            .collect();
        assert_eq!(
            passing,
            [
                [Guess, Blame, Turn, Clear],
                [Guess, Clear, Blame, Turn],
                [Turn, Guess, Clear, Blame],
                [Turn, Clear, Guess, Blame],
                [Clear, Guess, Blame, Turn],
            ]
        );
    }

    #[test]
    fn a_working_loop_brings_the_error_down_round_by_round() {
        let run = lesson().run(&[Guess, Blame, Turn, Clear]);
        assert_eq!(run.first_error, 100.0);
        assert_eq!(errors(&run), ["4", "0.16", "0.01", "0", "0", "0"]);
        let first_round = run.rounds[0].results.iter();
        let texts: Vec<String> = first_round.map(|result| result.text()).collect();
        assert_eq!(texts, ["guess 0", "blame −40", "dial 4", "blame 0"]);
        assert_eq!(
            run.message,
            "The error fell from 100 to 0 in 6 rounds. Babbage turned its dial to 5 by itself."
        );
    }

    #[test]
    fn blame_matches_nudges_of_the_dial() {
        let lesson = lesson();
        for setting in [-3.0, 0.0, 4.8, 5.0, 9.5] {
            let blame = lesson.blame_from(lesson.guess_at(setting), setting);
            let change =
                lesson.error_at(setting + TINY_NUDGE) - lesson.error_at(setting - TINY_NUDGE);
            let slope = change / (2.0 * TINY_NUDGE);
            assert!((blame - slope).abs() < 1e-6, "{blame} is not {slope}");
        }
    }

    #[test]
    fn without_clear_the_blame_piles_up_from_earlier_rounds() {
        let run = lesson().run(&[Guess, Blame, Turn]);
        let blames: Vec<_> = run.rounds.iter().map(|round| round.results[1]).collect();
        assert_eq!(
            (blames[0].text(), blames[0].note()),
            ("blame −40".to_owned(), String::new())
        );
        assert_eq!(
            (blames[1].text(), blames[1].note()),
            ("blame −48".to_owned(), "−40 − 8".to_owned())
        );
        assert_eq!(blames[2].note(), "−48 + 30.4");
        assert_eq!(
            errors(&run),
            ["4", "57.76", "123.65", "32.99", "17.87", "117"]
        );
        assert_eq!(
            run.message,
            "After 6 rounds the error is 117, but it has to be below 1. In round 2 the new \
             blame was −8, but −40 from round 1 was still there, so the dial’s blame became −48. \
             Old blame keeps piling up, and it pushes the dial far past its best setting."
        );
    }

    #[test]
    fn every_other_wrong_order_says_what_went_wrong() {
        let lesson = lesson();
        let stays = "so the dial stays at 0 and the error stays at 100.";
        for order in every_order() {
            let run = lesson.run(&order);
            let has = |step| order.contains(&step);
            let place = |step| order.iter().position(|taken| *taken == step);
            let expected = if run.is_solved {
                "by itself"
            } else if order.is_empty() {
                "There are no steps in the loop yet."
            } else if has(Blame) && !has(Guess) {
                "nothing in the loop makes a guess"
            } else if has(Blame) && place(Blame) < place(Guess) {
                "hadn’t made a guess yet"
            } else if !has(Turn) {
                "Nothing in the loop turns the dial"
            } else if !has(Blame) {
                "Nothing in the loop works out blame"
            } else if !has(Clear) {
                "Old blame keeps piling up"
            } else if order == [Guess, Turn, Clear, Blame] {
                "In round 2 Blame worked from the guess 0, but Turn had moved the dial since \
                 then, and the guess would now be 8."
            } else {
                "Clear sets the blame back to 0 before Turn gets to use it"
            };
            assert!(run.message.contains(expected), "{order:?}: {}", run.message);
            let never_moved = run
                .rounds
                .iter()
                .all(|round| round.error == Some(run.first_error));
            if never_moved {
                assert!(
                    order.is_empty() || run.message.contains(stays),
                    "{order:?}: {}",
                    run.message
                );
            }
        }
    }

    #[test]
    fn blame_without_a_guess_stops_the_first_round() {
        let run = lesson().run(&[Clear, Blame, Guess, Turn]);
        assert_eq!(
            run.rounds,
            [Round {
                results: vec![StepResult::Clear, StepResult::NoGuess],
                error: None,
            }]
        );
        assert!(!run.is_solved);
    }

    #[test]
    fn bars_compare_every_error_with_the_worst_one() {
        let run = lesson().run(&[Guess, Blame, Turn, Clear]);
        assert_eq!(run.share_of_worst(run.first_error), 1.0);
        assert_eq!(run.share_of_worst(25.0), 0.25);
        assert_eq!(run.share_of_worst(f64::INFINITY), 1.0);
    }

    #[test]
    fn a_malformed_training_loop_is_explained() {
        for (sound, broken, problem) in [
            ("clue = 2", "clue = nan", "needs ordinary numbers"),
            ("step_size = 0.1", "step_size = 0", "need to be above 0"),
            (
                "error_limit = 1",
                "error_limit = 200",
                "starts below the error_limit",
            ),
            (
                "step_size = 0.1",
                "step_size = 0.3",
                "doesn’t get below the error_limit in 6 rounds",
            ),
            ("rounds = 6\n", "", "missing field `rounds`"),
            (
                "title",
                "cases = []\ntitle",
                "line 1: unknown field `cases`",
            ),
        ] {
            assert!(THE_LOOP.contains(sound), "{sound}");
            let text = THE_LOOP.replacen(sound, broken, 1);
            let message = Level::parse("2-08.toml", &text).unwrap_err().to_string();
            assert!(message.starts_with("The level file 2-08.toml"), "{message}");
            assert!(message.contains(problem), "{message}");
        }
    }
}
