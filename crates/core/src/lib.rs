pub mod letter_model;
pub mod names;
pub mod random;

pub fn guess(input: f64, dial: f64) -> f64 {
    input * dial
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guess_multiplies_input_by_dial() {
        assert_eq!(guess(3.0, 4.0), 12.0);
        assert_eq!(guess(-2.0, 0.5), -1.0);
    }
}
