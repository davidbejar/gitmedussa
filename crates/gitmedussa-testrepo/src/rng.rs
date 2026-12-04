//! A small deterministic random number generator.
//!
//! The algorithm is PCG-XSH-RR 64/32 (a 64-bit linear congruential state with an xorshift and a
//! rotation as output function), described by Melissa O'Neill in "PCG: A Family of Simple Fast
//! Space-Efficient Statistically Good Algorithms for Random Number Generation" (2014) and at
//! <https://www.pcg-random.org/>. Integer arithmetic only, so the sequence is the same on every
//! platform.

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

/// PCG32. `seed` picks the starting point, `stream` picks one of 2^63 independent sequences.
pub struct Pcg32 {
    state: u64,
    increment: u64,
}

impl Pcg32 {
    /// The published seeding routine (`pcg32_srandom`).
    pub fn new(seed: u64, stream: u64) -> Pcg32 {
        let mut g = Pcg32 {
            state: 0,
            increment: (stream << 1) | 1,
        };
        g.next_u32();
        g.state = g.state.wrapping_add(seed);
        g.next_u32();
        g
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.increment);
        let mixed = (((old >> 18) ^ old) >> 27) as u32;
        mixed.rotate_right((old >> 59) as u32)
    }

    /// Uniform in `0..bound` without modulo bias (the bounded method of the PCG paper).
    pub fn below(&mut self, bound: u32) -> u32 {
        assert!(bound > 0, "bound must be positive");
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let r = self.next_u32();
            if r >= threshold {
                return r % bound;
            }
        }
    }

    /// Uniform in `0..len`, for indexing a slice.
    pub fn index(&mut self, len: usize) -> usize {
        self.below(len as u32) as usize
    }

    /// True with probability `p` in a thousand.
    pub fn permille(&mut self, p: u32) -> bool {
        self.below(1000) < p
    }

    /// True once in `n` draws on average.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    /// A uniformly chosen element.
    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::Pcg32;

    #[test]
    fn matches_the_reference_sequence() {
        // pcg32_srandom(42, 54): the demo program of the PCG reference code prints these.
        let mut g = Pcg32::new(42, 54);
        let got: Vec<u32> = (0..6).map(|_| g.next_u32()).collect();
        assert_eq!(
            got,
            [
                0xa15c_02b7,
                0x7b47_f409,
                0xba1d_3330,
                0x83d2_f293,
                0xbfa4_784b,
                0xcbed_606e
            ]
        );
    }

    #[test]
    fn below_stays_in_range() {
        let mut g = Pcg32::new(1, 1);
        for bound in [1, 2, 3, 7, 1000] {
            for _ in 0..200 {
                assert!(g.below(bound) < bound);
            }
        }
    }
}
