pub struct Random {
    state: u64,
}

impl Random {
    pub fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn unit(&mut self) -> f64 {
        (self.next_bits() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            let chosen = (self.unit() * (last + 1) as f64) as usize;
            items.swap(last, chosen);
        }
    }

    pub fn pick(&mut self, chances: &[f64]) -> usize {
        let mut remaining = self.unit() * chances.iter().sum::<f64>();
        for (index, chance) in chances.iter().enumerate() {
            remaining -= chance;
            if remaining < 0.0 {
                return index;
            }
        }
        chances
            .iter()
            .rposition(|chance| *chance > 0.0)
            .unwrap_or(0)
    }

    fn next_bits(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut bits = self.state;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        bits ^ (bits >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_repeats_the_published_splitmix64_sequence() {
        let mut random = Random::from_seed(1234567);
        assert_eq!(random.next_bits(), 6457827717110365317);
        assert_eq!(random.next_bits(), 3203168211198807973);
    }

    #[test]
    fn pick_follows_the_chances() {
        let mut random = Random::from_seed(1);
        let mut picks = [0; 3];
        for _ in 0..10_000 {
            picks[random.pick(&[0.2, 0.0, 0.8])] += 1;
        }
        assert_eq!(picks[1], 0);
        assert!((picks[0] as f64 / 10_000.0 - 0.2).abs() < 0.02);
    }
}
