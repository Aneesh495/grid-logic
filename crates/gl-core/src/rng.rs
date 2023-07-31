//! Deterministic pseudorandom number generation and reproducible seed derivation.

/// Deterministic 256-bit state PRNG (`Xoroshiro256**`) seeded via `SplitMix64`.
#[derive(Debug, Clone)]
pub struct DeterministicRng {
    state: [u64; 4],
    initial_seed: u64,
}

impl DeterministicRng {
    /// Initializes a deterministic PRNG from a 64-bit seed.
    pub fn from_seed(seed: u64) -> Self {
        let mut sm = seed;
        let mut s = [0u64; 4];
        for slot in &mut s {
            sm = sm.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = sm;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            *slot = z ^ (z >> 31);
        }
        if s == [0; 4] {
            s[0] = 0x123456789abcdef0;
        }
        Self {
            state: s,
            initial_seed: seed,
        }
    }

    /// Returns the original seed used to construct this generator.
    pub const fn initial_seed(&self) -> u64 {
        self.initial_seed
    }

    /// Derives an independent child generator for a named sub-workload or index.
    pub fn fork(&self, salt: u64) -> Self {
        let mixed = self.initial_seed ^ salt.wrapping_mul(0x9e3779b97f4a7c15);
        Self::from_seed(mixed)
    }

    /// Generates the next uniform `u64`.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = (self.state[1].wrapping_mul(5))
            .rotate_left(7)
            .wrapping_mul(9);
        let t = self.state[1] << 17;

        self.state[2] ^= self.state[0];
        self.state[3] ^= self.state[1];
        self.state[1] ^= self.state[2];
        self.state[0] ^= self.state[3];
        self.state[2] ^= t;
        self.state[3] = self.state[3].rotate_left(45);

        result
    }

    /// Generates a uniform integer in `0..upper` using unbiased rejection sampling.
    pub fn gen_range(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            return 0;
        }
        let u = upper as u64;
        let threshold = u64::MAX - (u64::MAX % u);
        loop {
            let v = self.next_u64();
            if v < threshold {
                return (v % u) as usize;
            }
        }
    }

    /// Performs an in-place Fisher-Yates shuffle.
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        if slice.len() <= 1 {
            return;
        }
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }

    /// Chooses one element uniformly at random from a non-empty slice.
    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> Option<&'a T> {
        if slice.is_empty() {
            None
        } else {
            let idx = self.gen_range(slice.len());
            Some(&slice[idx])
        }
    }
}
