use crate::random::Random;
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

pub const SYMBOLS: usize = 27;
pub const END_MARK: u8 = 0;
pub const CONTEXT_LETTERS: usize = 3;
pub const NAMES: &str = include_str!("../../../data/names/names.txt");
const RUDE_WORDS: &str = include_str!("rude_words.txt");
const FEW_NAMES: usize = 500;
const SPLIT_SEED: u64 = 1;

pub type Name = Vec<u8>;

pub fn parse_names(text: &str) -> Result<Vec<Name>, String> {
    text.lines()
        .enumerate()
        .map(|(index, line)| {
            if line.is_empty() || !line.bytes().all(|byte| byte.is_ascii_lowercase()) {
                return Err(format!(
                    "line {}: \"{line}\" must contain only the letters a to z",
                    index + 1
                ));
            }
            Ok(line.bytes().map(|byte| byte - b'a' + 1).collect())
        })
        .collect()
}

pub fn spell(name: &[u8]) -> String {
    name.iter()
        .map(|symbol| match *symbol {
            END_MARK => '.',
            letter => char::from(b'a' + letter - 1),
        })
        .collect()
}

pub fn symbol_label(symbol: usize) -> String {
    match symbol {
        0 => "end".to_owned(),
        letter => spell(&[letter as u8]),
    }
}

pub fn symbol_name(symbol: usize) -> String {
    match symbol {
        0 => "the end mark".to_owned(),
        letter => format!("“{}”", symbol_label(letter)),
    }
}

pub fn symbol_spelled(text: &str) -> Option<usize> {
    (0..SYMBOLS).find(|symbol| spell(&[*symbol as u8]) == text)
}

pub struct SplitNames {
    pub training: Vec<Name>,
    pub held_out: Vec<Name>,
}

pub fn hold_out_tenth(mut names: Vec<Name>, random: &mut Random) -> SplitNames {
    random.shuffle(&mut names);
    let held_out = names.split_off(names.len() - names.len() / 10);
    SplitNames {
        training: names,
        held_out,
    }
}

pub fn names_in_the_game() -> &'static SplitNames {
    static SPLIT: LazyLock<SplitNames> = LazyLock::new(|| {
        let names = parse_names(NAMES).expect("the names in the game are lowercase letters");
        hold_out_tenth(names, &mut Random::from_seed(SPLIT_SEED))
    });
    &SPLIT
}

pub fn is_in_training(name: &Name) -> bool {
    static TRAINING: LazyLock<HashSet<&Name>> =
        LazyLock::new(|| names_in_the_game().training.iter().collect());
    TRAINING.contains(name)
}

pub fn is_rude(name: &Name) -> bool {
    static RUDE: LazyLock<HashSet<Name>> = LazyLock::new(|| rude_words().into_iter().collect());
    RUDE.contains(name)
}

pub fn rude_words() -> Vec<Name> {
    parse_names(RUDE_WORDS).expect("the rude words are lowercase letters")
}

pub fn pair_counts() -> &'static [ContextCounts] {
    static COUNTS: LazyLock<Vec<ContextCounts>> =
        LazyLock::new(|| count_contexts(&names_in_the_game().training, 1));
    &COUNTS
}

pub fn counts_after_three_letters() -> &'static [ContextCounts] {
    static COUNTS: LazyLock<Vec<ContextCounts>> =
        LazyLock::new(|| count_contexts(&names_in_the_game().training, CONTEXT_LETTERS));
    &COUNTS
}

pub fn few_names() -> &'static [Name] {
    &names_in_the_game().training[..FEW_NAMES]
}

pub fn counts_in_few_names() -> &'static [ContextCounts] {
    static COUNTS: LazyLock<Vec<ContextCounts>> =
        LazyLock::new(|| count_contexts(few_names(), CONTEXT_LETTERS));
    &COUNTS
}

pub fn counts_in_held_out_names() -> &'static [ContextCounts] {
    static COUNTS: LazyLock<Vec<ContextCounts>> =
        LazyLock::new(|| count_contexts(&names_in_the_game().held_out, CONTEXT_LETTERS));
    &COUNTS
}

pub fn counts_after<'a>(letters: &[f64], counts: &'a [ContextCounts]) -> Option<&'a ContextCounts> {
    let context: Vec<u8> = letters.iter().map(|letter| *letter as u8).collect();
    counts_after_context(&context, counts)
}

pub fn counts_after_context<'a>(
    context: &[u8],
    counts: &'a [ContextCounts],
) -> Option<&'a ContextCounts> {
    let place = counts.binary_search_by(|counted| counted.context.as_slice().cmp(context));
    place.ok().map(|place| &counts[place])
}

#[derive(Debug)]
pub struct ContextCounts {
    pub context: Vec<u8>,
    pub next: [f64; SYMBOLS],
}

pub fn count_contexts(names: &[Name], context_length: usize) -> Vec<ContextCounts> {
    let mut counts: BTreeMap<Vec<u8>, [f64; SYMBOLS]> = BTreeMap::new();
    for name in names {
        let mut context = vec![END_MARK; context_length];
        for &symbol in name.iter().chain([&END_MARK]) {
            counts.entry(context.clone()).or_insert([0.0; SYMBOLS])[usize::from(symbol)] += 1.0;
            context.rotate_left(1);
            context[context_length - 1] = symbol;
        }
    }
    counts
        .into_iter()
        .map(|(context, next)| ContextCounts { context, next })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusable_line_is_reported_with_its_number() {
        assert_eq!(
            parse_names("ada\nZoë\n").unwrap_err(),
            "line 2: \"Zoë\" must contain only the letters a to z"
        );
    }

    #[test]
    fn every_symbol_is_read_back_from_its_spelling() {
        for symbol in 0..SYMBOLS {
            assert_eq!(symbol_spelled(&spell(&[symbol as u8])), Some(symbol));
        }
        for text in ["", "A", "ab", "end", "2", "é"] {
            assert_eq!(symbol_spelled(text), None);
        }
        assert_eq!([0, 1, 26].map(symbol_label), ["end", "a", "z"]);
        assert_eq!([0, 26].map(symbol_name), ["the end mark", "“z”"]);
    }

    #[test]
    fn contexts_start_from_end_marks_and_finish_with_one() {
        let names = parse_names("ada\nad\n").unwrap();
        let seen: Vec<(String, String)> = count_contexts(&names, 2)
            .iter()
            .map(|counts| {
                let next = (0..SYMBOLS as u8)
                    .filter(|symbol| counts.next[usize::from(*symbol)] > 0.0)
                    .map(|symbol| {
                        format!("{}{}", spell(&[symbol]), counts.next[usize::from(symbol)])
                    })
                    .collect();
                (spell(&counts.context), next)
            })
            .collect();
        let expected = [("..", "a2"), (".a", "d2"), ("ad", ".1a1"), ("da", ".1")]
            .map(|(context, next)| (context.to_string(), next.to_string()));
        assert_eq!(seen, expected);
    }

    #[test]
    fn every_symbol_has_a_row_of_counts_and_level_3_2_quotes_them_correctly() {
        let rows = pair_counts();
        let contexts: Vec<Vec<u8>> = rows.iter().map(|row| row.context.clone()).collect();
        let symbols: Vec<Vec<u8>> = (0..SYMBOLS as u8).map(|symbol| vec![symbol]).collect();
        assert_eq!(contexts, symbols);
        let count = |after: &str, next: &str| {
            let [after, next] = [after, next].map(|text| symbol_spelled(text).unwrap());
            rows[after].next[next]
        };
        assert_eq!(names_in_the_game().training.len(), 6857);
        assert_eq!([count("a", "r"), count("b", "r")], [794.0, 173.0]);
        assert_eq!(
            ["u", "i", "."].map(|next| count("q", next)),
            [57.0, 1.0, 1.0]
        );
        assert_eq!(rows[17].next.iter().sum::<f64>(), 59.0);
    }

    #[test]
    fn three_letters_are_looked_up_in_the_names_that_3_9_trains_on() {
        let after = |text: &str| {
            let letters: Vec<f64> = text
                .chars()
                .map(|letter| symbol_spelled(&letter.to_string()).unwrap() as f64)
                .collect();
            counts_after(&letters, counts_after_three_letters()).map(|counts| counts.next)
        };
        assert_eq!(after("...").unwrap(), pair_counts()[0].next);
        assert_eq!(after("cqu").unwrap()[5], 7.0);
        assert!(after("zqx").is_none());
        let letters_in = |counts: &[ContextCounts]| -> f64 {
            counts.iter().flat_map(|counted| counted.next).sum()
        };
        assert_eq!(
            letters_in(counts_after_three_letters()),
            letters_in(pair_counts())
        );
    }

    #[test]
    fn the_held_out_names_share_no_name_with_anything_babbage_trains_on() {
        let split = names_in_the_game();
        assert_eq!((few_names().len(), split.held_out.len()), (500, 761));
        for name in few_names() {
            assert!(split.training.contains(name), "{}", spell(name));
        }
        for name in &split.held_out {
            assert!(!split.training.contains(name), "{}", spell(name));
        }
    }

    #[test]
    fn level_3_11_tells_the_truth_about_ade() {
        let with_ade = |names: &[Name]| -> Vec<String> {
            let spelled = names.iter().map(|name| spell(name));
            spelled.filter(|name| name.contains("ade")).collect()
        };
        assert_eq!(with_ade(few_names()), ["adele"]);
        let held_out = with_ade(&names_in_the_game().held_out);
        for quoted in ["kade", "braden", "tadeo"] {
            assert!(held_out.iter().any(|name| name == quoted), "{quoted}");
        }
    }

    #[test]
    fn no_real_name_counts_as_rude_even_with_a_rude_word_in_it() {
        let split = names_in_the_game();
        for name in split.training.iter().chain(&split.held_out) {
            assert!(!is_rude(name), "{}", spell(name));
        }
        let is_rude_when_spelled = |text| is_rude(&parse_names(text).unwrap()[0]);
        for name in ["cassie", "dick", "hassan", "titus"] {
            assert!(!is_rude_when_spelled(name), "{name}");
        }
        assert!(is_rude_when_spelled("ass"));
    }

    #[test]
    fn held_out_names_are_never_in_training() {
        let names =
            parse_names(&('a'..='z').map(|c| format!("{c}\n")).collect::<String>()).unwrap();
        let split = hold_out_tenth(names, &mut Random::from_seed(3));
        assert_eq!((split.training.len(), split.held_out.len()), (24, 2));
        assert!(
            split
                .held_out
                .iter()
                .all(|name| !split.training.contains(name))
        );
    }
}
