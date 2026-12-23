use crate::value::Value;

const ROWS: usize = 24;
const HALFWAY: f64 = 0.5;
const SAME_TOTAL: f64 = 1e-9;

pub type Mix = [f64; 3];

#[derive(Debug)]
pub struct MixMap {
    pub corners: [String; 3],
    pub kinds: [String; 2],
    total: f64,
}

impl MixMap {
    pub fn read(
        corners: [String; 3],
        kinds: [String; 2],
        cases: &[Vec<Value>],
        answers: &[f64],
    ) -> Result<Self, String> {
        let mixes: Option<Vec<Mix>> = cases.iter().map(|case| mix_in(case)).collect();
        let mixes = mixes.ok_or("a map needs one input with a list of 3")?;
        let total = mixes.first().map_or(0.0, |mix| mix.iter().sum());
        let is_on_map = |mix: &Mix| {
            let is_whole = (mix.iter().sum::<f64>() - total).abs() <= SAME_TOTAL;
            is_whole && mix.iter().all(|share| *share >= 0.0)
        };
        if total <= 0.0 || !mixes.iter().all(is_on_map) {
            return Err(
                "a map needs clues that are never below 0 and always add up to the same total"
                    .to_owned(),
            );
        }
        if !answers.iter().all(|answer| [0.0, 1.0].contains(answer)) {
            return Err("a map needs answers that are 0 or 1".to_owned());
        }
        Ok(Self {
            corners,
            kinds,
            total,
        })
    }

    pub fn share_of(&self, case: &[Value]) -> Option<Mix> {
        Some(mix_in(case)?.map(|amount| amount / self.total))
    }

    pub fn case_at(&self, share: Mix) -> Vec<Value> {
        vec![Value::List(
            share.map(|amount| amount * self.total).to_vec(),
        )]
    }
}

fn mix_in(case: &[Value]) -> Option<Mix> {
    match case {
        [Value::List(amounts)] => amounts.as_slice().try_into().ok(),
        _ => None,
    }
}

pub fn is_first_kind(guess: f64) -> bool {
    guess < HALFWAY
}

pub fn spots() -> Vec<Mix> {
    let spot = |row: usize, place: usize| {
        [row - place, ROWS - row, place].map(|amount| amount as f64 / ROWS as f64)
    };
    (0..=ROWS)
        .flat_map(|row| (0..=row).map(move |place| spot(row, place)))
        .collect()
}

pub fn triangles() -> Vec<[usize; 3]> {
    let index = |row: usize, place: usize| row * (row + 1) / 2 + place;
    let below = |row: usize, place: usize| [index(row + 1, place), index(row + 1, place + 1)];
    (0..ROWS)
        .flat_map(|row| {
            let upright = (0..=row).map(move |place| {
                let [left, right] = below(row, place);
                [index(row, place), left, right]
            });
            let hanging = (0..row).map(move |place| {
                let [_, tip] = below(row, place);
                [index(row, place), tip, index(row, place + 1)]
            });
            upright.chain(hanging)
        })
        .collect()
}

pub fn dividing_line(guesses: &[f64]) -> Vec<[Mix; 2]> {
    let spots = spots();
    if guesses.len() != spots.len() || !guesses.iter().all(|guess| guess.is_finite()) {
        return Vec::new();
    }
    let crossing = |from: usize, to: usize| {
        let (start, end) = (guesses[from], guesses[to]);
        (is_first_kind(start) != is_first_kind(end)).then(|| {
            let along = (HALFWAY - start) / (end - start);
            [0, 1, 2].map(|corner| {
                spots[from][corner] + along * (spots[to][corner] - spots[from][corner])
            })
        })
    };
    triangles()
        .into_iter()
        .filter_map(|[a, b, c]| {
            let mut crossings = [(a, b), (b, c), (c, a)]
                .into_iter()
                .filter_map(|(from, to)| crossing(from, to));
            Some([crossings.next()?, crossings.next()?])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guesses(guess: impl Fn(Mix) -> f64) -> Vec<f64> {
        spots().into_iter().map(guess).collect()
    }

    #[test]
    fn small_triangles_cover_the_whole_map_once() {
        let spots = spots();
        let area = |[a, b, c]: [usize; 3]| {
            let [a, b, c] = [a, b, c].map(|spot| spots[spot]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs()
        };
        let areas: Vec<f64> = triangles().into_iter().map(area).collect();
        let each = 1.0 / (ROWS * ROWS) as f64;
        assert_eq!(areas.len(), ROWS * ROWS);
        assert!(areas.iter().all(|area| (area - each).abs() < 1e-12));
    }

    #[test]
    fn the_line_runs_where_the_guess_is_halfway() {
        let by_sugar = guesses(|[_, sugar, _]| 2.0 * sugar + 0.1);
        let line = dividing_line(&by_sugar);
        assert!(!line.is_empty());
        for [_, sugar, _] in line.into_iter().flatten() {
            assert!((sugar - 0.2).abs() < 1e-12, "{sugar}");
        }
    }

    #[test]
    fn there_is_no_line_when_every_guess_is_on_one_side_or_unusable() {
        assert!(dividing_line(&guesses(|_| 0.9)).is_empty());
        assert!(dividing_line(&guesses(|[milk, ..]| milk / 0.0)).is_empty());
        assert!(dividing_line(&[]).is_empty());
    }
}
