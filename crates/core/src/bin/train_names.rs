use babbage_core::letter_model::{LetterModel, count_table};
use babbage_core::names::{
    ContextCounts, Name, SYMBOLS, SplitNames, count_contexts, hold_out_tenth, parse_names, spell,
};
use babbage_core::random::Random;
use std::collections::HashSet;
use std::time::Instant;

const NAMES: &str = include_str!("../../../../data/names/names.txt");
const NAMES_TO_INVENT: usize = 20;
const REPORTS_PER_RUN: usize = 10;

struct Settings {
    seed: u64,
    training_names: usize,
    hidden_neurons: usize,
    starting_spread: f64,
    one_letter_steps: usize,
    one_letter_step_size: f64,
    three_letter_steps: usize,
    three_letter_step_size: f64,
}

impl Settings {
    fn chosen() -> Self {
        Self {
            seed: 1,
            training_names: usize::MAX,
            hidden_neurons: 128,
            starting_spread: 0.3,
            one_letter_steps: 100_000,
            one_letter_step_size: 5.0,
            three_letter_steps: 1_300,
            three_letter_step_size: 2.0,
        }
    }

    fn from_arguments(arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut settings = Self::chosen();
        for argument in arguments {
            let (name, value) = argument
                .split_once('=')
                .ok_or_else(|| format!("expected name=value, got \"{argument}\""))?;
            match name {
                "seed" => settings.seed = parse(name, value)?,
                "training-names" => settings.training_names = parse(name, value)?,
                "hidden" => settings.hidden_neurons = parse(name, value)?,
                "spread" => settings.starting_spread = parse(name, value)?,
                "one-letter-steps" => settings.one_letter_steps = parse(name, value)?,
                "one-letter-step-size" => settings.one_letter_step_size = parse(name, value)?,
                "steps" => settings.three_letter_steps = parse(name, value)?,
                "step-size" => settings.three_letter_step_size = parse(name, value)?,
                _ => return Err(format!("unknown setting \"{name}\"")),
            }
        }
        Ok(settings)
    }
}

fn parse<T: std::str::FromStr>(name: &str, value: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("\"{value}\" is not a usable value for {name}"))
}

fn main() -> Result<(), String> {
    let settings = Settings::from_arguments(std::env::args().skip(1))?;
    let mut random = Random::from_seed(settings.seed);
    let names = parse_names(NAMES)?;
    let known: HashSet<Name> = names.iter().cloned().collect();
    let mut split = hold_out_tenth(names, &mut random);
    split.training.truncate(settings.training_names);
    println!(
        "{} names for training, {} held out",
        split.training.len(),
        split.held_out.len()
    );

    println!("\nOne-letter model");
    let mut one_letter =
        LetterModel::without_hidden_layer(1, settings.starting_spread, &mut random);
    let examples = train(
        &mut one_letter,
        1,
        &split,
        settings.one_letter_steps,
        settings.one_letter_step_size,
    )?;
    compare_with_counts(&one_letter, &examples);
    invent_names(&one_letter, &known, &mut random);

    println!("\nThree-letter model");
    let mut three_letter = LetterModel::with_hidden_layer(
        3,
        settings.hidden_neurons,
        settings.starting_spread,
        &mut random,
    );
    train(
        &mut three_letter,
        3,
        &split,
        settings.three_letter_steps,
        settings.three_letter_step_size,
    )?;
    invent_names(&three_letter, &known, &mut random);
    Ok(())
}

fn train(
    model: &mut LetterModel,
    context_length: usize,
    split: &SplitNames,
    steps: usize,
    step_size: f64,
) -> Result<Vec<ContextCounts>, String> {
    let training = count_contexts(&split.training, context_length);
    let held_out = count_contexts(&split.held_out, context_length);
    println!(
        "{} dials, {} different contexts",
        model.dial_count(),
        training.len()
    );
    let mut seconds = 0.0;
    let report_every = steps.div_ceil(REPORTS_PER_RUN).max(1);
    for step in 1..=steps {
        let started = Instant::now();
        let error = model.train_step(&training, step_size);
        seconds += started.elapsed().as_secs_f64();
        if !error.is_finite() {
            return Err(format!(
                "the error grew without limit at step {step}; use a smaller step size"
            ));
        }
        if step % report_every == 0 || step == steps {
            println!(
                "step {step:>6}  {seconds:>6.1} s  training error {:.4}  held-out error {:.4}",
                model.error(&training),
                model.error(&held_out)
            );
        }
    }
    Ok(training)
}

fn compare_with_counts(model: &LetterModel, examples: &[ContextCounts]) {
    let mut largest_gap = 0.0_f64;
    let mut weighted_gap = 0.0;
    let mut letters = 0.0;
    let mut best_error = 0.0;
    for (example, counted) in examples.iter().zip(count_table(examples)) {
        let learned = model.chances(&example.context);
        let seen: f64 = example.next.iter().sum();
        letters += seen;
        for symbol in 0..SYMBOLS {
            let gap = (learned[symbol] - counted[symbol]).abs();
            largest_gap = largest_gap.max(gap);
            weighted_gap += seen * gap / SYMBOLS as f64;
            if counted[symbol] > 0.0 {
                best_error -= example.next[symbol] * counted[symbol].ln();
            }
        }
    }
    println!(
        "count table's training error {:.4}, largest gap in any chance {:.4}, average gap {:.5}",
        best_error / letters,
        largest_gap,
        weighted_gap / letters
    );
}

fn invent_names(model: &LetterModel, known: &HashSet<Name>, random: &mut Random) {
    let invented: Vec<String> = (0..NAMES_TO_INVENT)
        .map(|_| {
            let name = model.invent_name(random);
            let marker = if known.contains(&name) { " (real)" } else { "" };
            format!("{}{marker}", spell(&name))
        })
        .collect();
    println!("invented: {}", invented.join(", "));
}
