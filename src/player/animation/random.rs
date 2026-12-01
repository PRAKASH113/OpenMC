//! A tiny random number generator for animation choices: which idle action,
//! whether to bend a knee in flight.
//!
//! Xorshift: small, fast, and plenty for picking poses. It's plain state
//! carried in the animation's own state, seeded once from the clock, so
//! a test seeding it by hand replays exactly.

/// Generator state. `0` means not seeded yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Random(u32);

impl Random {
    /// A generator seeded from `seed`.
    ///
    /// Xorshift's first outputs from a small seed are small too, so the seed
    /// is scrambled (a multiply by the golden-ratio constant) and the first
    /// few outputs thrown away. Zero would get it stuck, so it's kept off it.
    pub(super) fn seeded(seed: u32) -> Self {
        let scrambled = Self(seed.wrapping_mul(0x9e37_79b9).max(1));
        (0..4).fold(scrambled, |random, _| random.next().1)
    }

    /// Whether this still needs a seed.
    pub(super) fn needs_seed(self) -> bool {
        self.0 == 0
    }

    /// A number from `0` up to (not including) `1`, and the generator moved
    /// on past it.
    pub(super) fn next(self) -> (f32, Self) {
        let mut x = self.0.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let value = (x >> 8) as f32 / (1u32 << 24) as f32;
        (value, Self(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_range_and_vary() {
        let mut random = Random::seeded(12345);
        let mut seen = Vec::new();
        for _ in 0..1000 {
            let (value, next) = random.next();
            assert!((0.0..1.0).contains(&value));
            seen.push(value);
            random = next;
        }
        let mean = seen.iter().sum::<f32>() / seen.len() as f32;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
    }

    #[test]
    fn small_seeds_still_start_anywhere_in_the_range() {
        let firsts: Vec<f32> = (1..=200)
            .map(|seed| Random::seeded(seed).next().0)
            .collect();
        let low = firsts.iter().filter(|&&value| value < 0.5).count();
        assert!((60..140).contains(&low), "{low} of 200 below a half");
    }

    #[test]
    fn a_zero_seed_still_works() {
        let random = Random::seeded(0);
        assert!(!random.needs_seed());
        let (_, next) = random.next();
        assert_ne!(next, random);
    }
}
