use serde::{Deserialize, Serialize};

/// Deterministic SplitMix64 PRNG (zero modulo bias on powers of two, fast, reproducible).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    #[inline]
    pub fn gen_range(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        if bound <= 1 {
            return 0;
        }
        // Lemire's fast unbiased range reduction in u128.
        ((u128::from(self.next_u64()) * bound as u128) >> 64) as usize
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }

    /// Derive a deterministic independent sub-stream from `(seed, domain, index)`.
    pub fn derive(seed: u64, domain: u64, index: u64) -> Self {
        let mut r = Self::new(
            seed ^ domain.wrapping_mul(0xD1B5_4A32_D192_ED03)
                ^ index.wrapping_mul(0x94D0_49BB_1331_11EB),
        );
        let mixed = r.next_u64();
        Self::new(mixed)
    }
}
