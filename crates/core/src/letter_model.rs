use crate::names::{ContextCounts, END_MARK, Name, SYMBOLS};
use crate::random::Random;

pub const LONGEST_NAME: usize = 20;

#[derive(Clone)]
struct Layer {
    outputs: usize,
    weights: Vec<f64>,
    biases: Vec<f64>,
}

impl Layer {
    fn with_dials(dials: &[f64], outputs: usize) -> Self {
        let (weights, biases) = dials.split_at(dials.len() - outputs);
        Self {
            outputs,
            weights: weights.to_vec(),
            biases: biases.to_vec(),
        }
    }

    fn inputs(&self) -> usize {
        self.weights.len() / self.outputs
    }

    fn random(inputs: usize, outputs: usize, spread: f64, random: &mut Random) -> Self {
        let mut dials = |count| {
            (0..count)
                .map(|_| random.between(-spread, spread))
                .collect()
        };
        Self {
            outputs,
            weights: dials(inputs * outputs),
            biases: dials(outputs),
        }
    }

    fn weights_from(&self, input: usize) -> &[f64] {
        &self.weights[input * self.outputs..][..self.outputs]
    }

    fn weights_from_mut(&mut self, input: usize) -> &mut [f64] {
        &mut self.weights[input * self.outputs..][..self.outputs]
    }

    fn dials_mut(&mut self) -> impl Iterator<Item = &mut f64> {
        self.weights.iter_mut().chain(&mut self.biases)
    }

    fn dials(&self) -> impl Iterator<Item = &f64> {
        self.weights.iter().chain(&self.biases)
    }
}

#[derive(Clone)]
pub struct LetterModel {
    context_length: usize,
    hidden: Option<Layer>,
    output: Layer,
}

#[derive(Clone)]
pub struct Signals {
    hidden: Vec<f64>,
    chances: [f64; SYMBOLS],
}

impl LetterModel {
    pub fn with_one_layer(dials: &[f64]) -> Self {
        let output = Layer::with_dials(dials, SYMBOLS);
        Self {
            context_length: output.inputs() / SYMBOLS,
            hidden: None,
            output,
        }
    }

    pub fn with_two_layers(hidden: &[f64], output: &[f64]) -> Self {
        let output = Layer::with_dials(output, SYMBOLS);
        let hidden = Layer::with_dials(hidden, output.inputs());
        Self {
            context_length: hidden.inputs() / SYMBOLS,
            hidden: Some(hidden),
            output,
        }
    }

    pub fn without_hidden_layer(context_length: usize, spread: f64, random: &mut Random) -> Self {
        Self {
            context_length,
            hidden: None,
            output: Layer::random(context_length * SYMBOLS, SYMBOLS, spread, random),
        }
    }

    pub fn with_hidden_layer(
        context_length: usize,
        hidden_neurons: usize,
        spread: f64,
        random: &mut Random,
    ) -> Self {
        Self {
            context_length,
            hidden: Some(Layer::random(
                context_length * SYMBOLS,
                hidden_neurons,
                spread,
                random,
            )),
            output: Layer::random(hidden_neurons, SYMBOLS, spread, random),
        }
    }

    pub fn dial_count(&self) -> usize {
        self.dials().count()
    }

    pub fn chances(&self, context: &[u8]) -> [f64; SYMBOLS] {
        let mut signals = self.quiet_signals();
        self.guess(context, &mut signals);
        signals.chances
    }

    pub fn chances_at(&self, context: &[u8], temperature: f64) -> [f64; SYMBOLS] {
        let chances = self.chances(context);
        let mut scores = chances.map(|chance| chance.ln() / temperature);
        softmax(&mut scores);
        scores
    }

    pub fn error(&self, examples: &[ContextCounts]) -> f64 {
        let mut signals = self.quiet_signals();
        let mut surprise = 0.0;
        for example in examples {
            self.guess(&example.context, &mut signals);
            surprise += total_surprise(&example.next, &signals.chances);
        }
        surprise / letter_count(examples)
    }

    pub fn train_step(&mut self, examples: &[ContextCounts], step_size: f64) -> f64 {
        let (error, blame) = self.error_and_blame(examples);
        for (dial, blame) in self.dials_mut().zip(blame.dials()) {
            *dial -= step_size * blame;
        }
        error
    }

    pub fn invent_name(&self, random: &mut Random) -> Name {
        let mut context = vec![END_MARK; self.context_length];
        let mut name = Name::new();
        while name.len() < LONGEST_NAME {
            let symbol = random.pick(&self.chances(&context)) as u8;
            if symbol == END_MARK {
                break;
            }
            name.push(symbol);
            context.rotate_left(1);
            context[self.context_length - 1] = symbol;
        }
        name
    }

    pub fn guess_every(&self, examples: &[ContextCounts], guesses: &mut Vec<Signals>) {
        guesses.resize_with(examples.len(), || self.quiet_signals());
        for (example, signals) in examples.iter().zip(guesses) {
            self.guess(&example.context, signals);
        }
    }

    pub fn blame_from(&self, examples: &[ContextCounts], guesses: &[Signals]) -> Self {
        let letters = letter_count(examples);
        let mut blame = self.without_blame();
        for (example, signals) in examples.iter().zip(guesses) {
            self.add_blame(example, signals, letters, &mut blame);
        }
        blame
    }

    fn error_and_blame(&self, examples: &[ContextCounts]) -> (f64, Self) {
        let letters = letter_count(examples);
        let mut signals = self.quiet_signals();
        let mut blame = self.without_blame();
        let mut surprise = 0.0;
        for example in examples {
            self.guess(&example.context, &mut signals);
            surprise += total_surprise(&example.next, &signals.chances);
            self.add_blame(example, &signals, letters, &mut blame);
        }
        (surprise / letters, blame)
    }

    fn without_blame(&self) -> Self {
        let mut blame = self.clone();
        blame.dials_mut().for_each(|dial| *dial = 0.0);
        blame
    }

    fn add_blame(
        &self,
        example: &ContextCounts,
        signals: &Signals,
        letters: f64,
        blame: &mut Self,
    ) {
        let seen: f64 = example.next.iter().sum();
        let mut score_blame = [0.0; SYMBOLS];
        for ((blame, chance), count) in score_blame
            .iter_mut()
            .zip(signals.chances)
            .zip(example.next)
        {
            *blame = (seen * chance - count) / letters;
        }
        add_scaled(&mut blame.output.biases, &score_blame, 1.0);

        let Some(blame_hidden_layer) = &mut blame.hidden else {
            for input in lit_inputs(&example.context) {
                add_scaled(blame.output.weights_from_mut(input), &score_blame, 1.0);
            }
            return;
        };
        let mut hidden_blame = vec![0.0; signals.hidden.len()];
        for (neuron, &value) in signals.hidden.iter().enumerate() {
            if value > 0.0 {
                add_scaled(blame.output.weights_from_mut(neuron), &score_blame, value);
                hidden_blame[neuron] = dot(self.output.weights_from(neuron), &score_blame);
            }
        }
        add_scaled(&mut blame_hidden_layer.biases, &hidden_blame, 1.0);
        for input in lit_inputs(&example.context) {
            add_scaled(
                blame_hidden_layer.weights_from_mut(input),
                &hidden_blame,
                1.0,
            );
        }
    }

    fn guess(&self, context: &[u8], signals: &mut Signals) {
        let scores = &mut signals.chances;
        scores.copy_from_slice(&self.output.biases);
        match &self.hidden {
            None => {
                for input in lit_inputs(context) {
                    add_scaled(scores, self.output.weights_from(input), 1.0);
                }
            }
            Some(layer) => {
                signals.hidden.copy_from_slice(&layer.biases);
                for input in lit_inputs(context) {
                    add_scaled(&mut signals.hidden, layer.weights_from(input), 1.0);
                }
                for (neuron, value) in signals.hidden.iter_mut().enumerate() {
                    *value = value.max(0.0);
                    if *value > 0.0 {
                        add_scaled(scores, self.output.weights_from(neuron), *value);
                    }
                }
            }
        }
        softmax(scores);
    }

    fn quiet_signals(&self) -> Signals {
        let hidden_neurons = self.hidden.as_ref().map_or(0, |layer| layer.outputs);
        Signals {
            hidden: vec![0.0; hidden_neurons],
            chances: [0.0; SYMBOLS],
        }
    }

    pub fn dials(&self) -> impl Iterator<Item = &f64> {
        self.hidden
            .iter()
            .flat_map(Layer::dials)
            .chain(self.output.dials())
    }

    pub fn dials_mut(&mut self) -> impl Iterator<Item = &mut f64> {
        self.hidden
            .iter_mut()
            .flat_map(Layer::dials_mut)
            .chain(self.output.dials_mut())
    }
}

pub fn error_of(guesses: &[Signals], examples: &[ContextCounts]) -> f64 {
    let surprises = examples
        .iter()
        .zip(guesses)
        .map(|(example, signals)| total_surprise(&example.next, &signals.chances));
    surprises.sum::<f64>() / letter_count(examples)
}

pub fn count_table(examples: &[ContextCounts]) -> Vec<[f64; SYMBOLS]> {
    examples.iter().map(chances_counted_in).collect()
}

pub fn count_table_error(examples: &[ContextCounts]) -> f64 {
    let surprises = examples
        .iter()
        .map(|example| total_surprise(&example.next, &chances_counted_in(example)));
    surprises.sum::<f64>() / letter_count(examples)
}

pub fn chances_counted_in(example: &ContextCounts) -> [f64; SYMBOLS] {
    let seen: f64 = example.next.iter().sum();
    example.next.map(|count| count / seen)
}

pub fn scores_counted_in(example: &ContextCounts) -> [f64; SYMBOLS] {
    example.next.map(|count| (count + 1.0).ln())
}

fn lit_inputs(context: &[u8]) -> impl Iterator<Item = usize> {
    context
        .iter()
        .enumerate()
        .map(|(position, symbol)| position * SYMBOLS + usize::from(*symbol))
}

pub fn letter_count(examples: &[ContextCounts]) -> f64 {
    examples.iter().flat_map(|example| example.next).sum()
}

fn total_surprise(counts: &[f64; SYMBOLS], chances: &[f64; SYMBOLS]) -> f64 {
    counts
        .iter()
        .zip(chances)
        .filter(|(count, _)| **count > 0.0)
        .map(|(count, chance)| -count * chance.ln())
        .sum()
}

pub fn softmax(scores: &mut [f64]) {
    let highest = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut sum = 0.0;
    for score in scores.iter_mut() {
        *score = (*score - highest).exp();
        sum += *score;
    }
    for score in scores.iter_mut() {
        *score /= sum;
    }
}

fn add_scaled(target: &mut [f64], source: &[f64], scale: f64) {
    for (target, source) in target.iter_mut().zip(source) {
        *target += scale * source;
    }
}

fn dot(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .zip(right)
        .map(|(left, right)| left * right)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::{count_contexts, parse_names};

    const NUDGE: f64 = 1e-5;

    fn assert_blame_matches_nudges(mut model: LetterModel) {
        let names = parse_names("ada\nalan\ngrace\nada\n").unwrap();
        let examples = count_contexts(&names, model.context_length);
        let (_, blame) = model.error_and_blame(&examples);
        let blame: Vec<f64> = blame.dials().copied().collect();
        assert!(blame.iter().filter(|blame| blame.abs() > 1e-4).count() > 100);

        for (index, blame) in blame.iter().enumerate() {
            let mut error_after = |nudge: f64| {
                *model.dials_mut().nth(index).unwrap() += nudge;
                let error = model.error(&examples);
                *model.dials_mut().nth(index).unwrap() -= nudge;
                error
            };
            let measured = (error_after(NUDGE) - error_after(-NUDGE)) / (2.0 * NUDGE);
            assert!(
                (measured - blame).abs() < 1e-8,
                "dial {index}: nudging gives {measured}, blame is {blame}"
            );
        }
    }

    #[test]
    fn one_letter_blame_matches_nudges() {
        let mut random = Random::from_seed(5);
        assert_blame_matches_nudges(LetterModel::without_hidden_layer(1, 0.5, &mut random));
    }

    #[test]
    fn hidden_layer_blame_matches_nudges() {
        let mut random = Random::from_seed(5);
        assert_blame_matches_nudges(LetterModel::with_hidden_layer(3, 8, 0.5, &mut random));
    }

    #[test]
    fn temperature_does_the_same_as_dividing_every_score() {
        let mut random = Random::from_seed(5);
        let model = LetterModel::with_hidden_layer(3, 8, 2.0, &mut random);
        for temperature in [0.1, 0.5, 1.0, 2.0] {
            let mut cooled = model.clone();
            for dial in cooled.output.dials_mut() {
                *dial /= temperature;
            }
            let expected = cooled.chances(&[0, 3, 1]);
            let chances = model.chances_at(&[0, 3, 1], temperature);
            assert!((chances.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            for (chance, expected) in chances.iter().zip(expected) {
                assert!((chance - expected).abs() < 1e-9, "{temperature}");
            }
        }
    }

    #[test]
    fn one_letter_model_learns_the_count_table() {
        let names = parse_names("ab\naab\nb\nabb\n").unwrap();
        let examples = count_contexts(&names, 1);
        let mut model = LetterModel::without_hidden_layer(1, 0.1, &mut Random::from_seed(5));
        for _ in 0..20_000 {
            model.train_step(&examples, 1.0);
        }
        for (example, counted) in examples.iter().zip(count_table(&examples)) {
            for (learned, counted) in model.chances(&example.context).iter().zip(counted) {
                assert!((learned - counted).abs() < 0.001);
            }
        }
    }
}
