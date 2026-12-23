use crate::board::{DIAL_LIMIT, NUDGE, PartKind, squared_error};
use crate::value::Value;

const POINTS_PER_UNIT: i32 = 10;

#[derive(Clone, Debug)]
pub struct Curve {
    answers: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Spot {
    pub setting: f64,
    pub curve: Curve,
}

impl Curve {
    pub fn read(answers: Vec<f64>) -> Result<Self, String> {
        if answers.is_empty() || !answers.iter().all(|answer| answer.is_finite()) {
            return Err("the curve needs ordinary numbers for its answers".to_owned());
        }
        let curve = Self { answers };
        if curve.bottom().abs() > DIAL_LIMIT {
            return Err("the bottom of the curve is out of the dial’s reach".to_owned());
        }
        Ok(curve)
    }

    pub fn with_bottom(&self, bottom: f64) -> Self {
        let shift = bottom - self.bottom();
        Self {
            answers: self.answers.iter().map(|answer| answer + shift).collect(),
        }
    }

    pub fn bottom(&self) -> f64 {
        self.answers.iter().sum::<f64>() / self.answers.len() as f64
    }

    pub fn error_at(&self, setting: f64) -> f64 {
        let errors = self
            .answers
            .iter()
            .map(|answer| squared_error(setting, *answer));
        errors.sum::<f64>() / self.answers.len() as f64
    }

    pub fn errors_around_nudge(&self, setting: f64) -> [Value; 2] {
        [setting, setting + NUDGE].map(|setting| Value::Number(self.error_at(setting)))
    }

    pub fn slope_at(&self, setting: f64) -> f64 {
        PartKind::Nudge
            .output(&self.errors_around_nudge(setting), &[])
            .numbers()[0]
    }

    pub fn points(&self) -> Vec<(f64, f64)> {
        let end = DIAL_LIMIT as i32 * POINTS_PER_UNIT;
        (-end..=end)
            .map(|step| {
                let setting = f64::from(step) / f64::from(POINTS_PER_UNIT);
                (setting, self.error_at(setting))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_covers_every_setting_and_is_lowest_at_its_bottom() {
        let curve = Curve::read(vec![2.0, 3.0, 4.0, 7.0]).unwrap();
        for bottom in [4.0, -2.5] {
            let curve = curve.with_bottom(bottom);
            let points = curve.points();
            assert_eq!(points[0].0, -DIAL_LIMIT);
            assert_eq!(points[points.len() - 1].0, DIAL_LIMIT);
            let lowest = points.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            assert_eq!(*lowest, (bottom, 3.5));
        }
    }

    #[test]
    fn the_slope_changes_sign_at_the_bottom() {
        let curve = Curve::read(vec![2.0, 3.0, 4.0, 7.0]).unwrap();
        for (setting, slope) in [(2.0, -3.9), (4.0, 0.1), (7.0, 6.1)] {
            assert!((curve.slope_at(setting) - slope).abs() < 1e-9);
        }
    }
}
