const LARGEST_WRITTEN_OUT: f64 = 9999.995;
const SMALLEST_IN_USUAL_DECIMALS: f64 = 0.005;
const SMALLEST_WRITTEN_OUT: f64 = 0.0001;
const USUAL_DECIMALS: usize = 2;
const MOST_DECIMALS: usize = 12;
const USUAL_ERROR_DECIMALS: usize = 4;
const MOST_ERROR_DECIMALS: usize = 12;

pub fn number_text(value: f64) -> String {
    number_with_decimals(value, usual_decimals(value))
}

pub fn numbers_told_apart(first: f64, second: f64) -> [String; 2] {
    let as_usual = [first, second].map(number_text);
    if as_usual[0] != as_usual[1] {
        return as_usual;
    }
    (usual_decimals(first)..=MOST_DECIMALS)
        .map(|decimals| [first, second].map(|value| number_with_decimals(value, decimals)))
        .find(|[first, second]| first != second)
        .unwrap_or(as_usual)
}

fn usual_decimals(value: f64) -> usize {
    let size = value.abs();
    if (SMALLEST_WRITTEN_OUT..SMALLEST_IN_USUAL_DECIMALS).contains(&size) {
        let first_digit = -size.log10().floor() as usize;
        first_digit + 1
    } else {
        USUAL_DECIMALS
    }
}

fn number_with_decimals(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return "too big".to_owned();
    }
    let size = value.abs();
    let written_out = value == 0.0 || (SMALLEST_WRITTEN_OUT..LARGEST_WRITTEN_OUT).contains(&size);
    let text = if written_out {
        format!("{size:.decimals$}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    } else {
        format!("{size:.1e}").replace(".0e", "e").replace('-', "−")
    };
    if value < 0.0 {
        format!("−{text}")
    } else {
        text
    }
}

pub fn told_apart(first: f64, second: f64) -> [String; 2] {
    let with_decimals = |decimals| [first, second].map(|error| error_text(error, decimals));
    (USUAL_ERROR_DECIMALS..=MOST_ERROR_DECIMALS)
        .map(with_decimals)
        .find(|[first, second]| first != second)
        .unwrap_or_else(|| with_decimals(USUAL_ERROR_DECIMALS))
}

pub fn score_text(score: f64) -> String {
    error_text(score, USUAL_ERROR_DECIMALS)
}

fn error_text(error: f64, decimals: usize) -> String {
    if !error.is_finite() || error >= LARGEST_WRITTEN_OUT {
        return number_text(error);
    }
    format!("{error:.decimals$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

pub fn whole_number_text(number: f64) -> String {
    let digits = format!("{:.0}", number.abs());
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

pub fn typed_number(text: &str) -> Option<f64> {
    let value: f64 = text.trim().replace('−', "-").parse().ok()?;
    value.is_finite().then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short_and_keep_their_sign() {
        let examples = [
            (10.0, "10"),
            (0.0, "0"),
            (-0.0, "0"),
            (-1.5, "−1.5"),
            (2.0 / 3.0, "0.67"),
            (100.0, "100"),
            (-9999.99, "−9999.99"),
            (9999.999, "1e4"),
            (1_234_567.0, "1.2e6"),
            (0.001, "0.001"),
            (-0.004_73, "−0.0047"),
            (0.000_12, "0.00012"),
            (0.000_042, "4.2e−5"),
            (f64::INFINITY, "too big"),
            (f64::NAN, "too big"),
        ];
        for (value, text) in examples {
            assert_eq!(number_text(value), text);
        }
    }

    #[test]
    fn numbers_that_would_read_the_same_get_more_decimals() {
        for (first, second, texts) in [
            (0.17, 2.5, ["0.17", "2.5"]),
            (0.0345, 0.0333, ["0.035", "0.033"]),
            (-0.0345, -0.0333, ["−0.035", "−0.033"]),
            (0.999_83, 1.0, ["0.9998", "1"]),
            (0.004_13, 0.004_14, ["0.00413", "0.00414"]),
            (2.0, 2.0, ["2", "2"]),
            (f64::INFINITY, f64::NAN, ["too big", "too big"]),
        ] {
            assert_eq!(numbers_told_apart(first, second), texts);
        }
    }

    #[test]
    fn close_errors_get_enough_decimals_to_tell_them_apart() {
        for (first, second, texts) in [
            (87.0917, 1.0, ["87.0917", "1"]),
            (0.260_97, 0.261_12, ["0.261", "0.2611"]),
            (0.260_970_1, 0.260_973_2, ["0.26097", "0.260973"]),
            (0.5, 0.5, ["0.5", "0.5"]),
            (71_725.8, 0.25, ["7.2e4", "0.25"]),
            (f64::INFINITY, 1.0, ["too big", "1"]),
        ] {
            assert_eq!(told_apart(first, second), texts);
        }
    }

    #[test]
    fn typed_numbers_may_use_either_minus_sign() {
        for text in ["-1.5", "−1.5", " -1.50 "] {
            assert_eq!(typed_number(text), Some(-1.5));
        }
        for text in ["", "−", "two", "inf", "nan"] {
            assert_eq!(typed_number(text), None);
        }
    }
}
