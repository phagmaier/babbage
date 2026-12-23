const LARGEST_WRITTEN_OUT: f64 = 9999.995;
const SMALLEST_WRITTEN_OUT: f64 = 0.005;

pub fn number_text(value: f64) -> String {
    if !value.is_finite() {
        return "too big".to_owned();
    }
    let size = value.abs();
    let written_out = value == 0.0 || (SMALLEST_WRITTEN_OUT..LARGEST_WRITTEN_OUT).contains(&size);
    let text = if written_out {
        format!("{size:.2}")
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
            (0.001, "1e−3"),
            (f64::INFINITY, "too big"),
            (f64::NAN, "too big"),
        ];
        for (value, text) in examples {
            assert_eq!(number_text(value), text);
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
