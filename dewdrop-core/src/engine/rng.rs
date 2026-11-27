//! The sim's RNG: xorshift64*, seeded at world gen. No OS entropy - a
//! seed must replay the same sequence every run.

/// xorshift64star: one u64 of state, full period, deterministic.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // zero state is a fixed point - scramble it out
        Rng(seed | 0x9e37_79b9_7f4a_7c15)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// [0, n) - n == 0 returns 0
    pub fn gen_below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }

    /// [lo, hi)
    pub fn gen_range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.gen_below((hi - lo).max(0) as u64) as i32
    }

    /// [0.0, 1.0)
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// true with probability ~p
    pub fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }

    /// The raw state, for the probe's determinism checks (doesn't advance)
    pub fn next_u64_state(&self) -> u64 {
        self.0
    }
}
