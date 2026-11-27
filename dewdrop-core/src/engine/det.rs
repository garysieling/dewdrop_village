//! Deterministic hash collections for the sim. std's `HashMap`/`HashSet`
//! are randomly seeded per process - iteration order would differ between
//! two runs of the same world seed, breaking replay determinism. These use
//! a fixed-seed FNV hasher instead: `HashMap::default()` is always the same.
//!
//! In `session/` and `engine/` code, spell it `det::HashMap`, never
//! `std::collections::HashMap`.

use std::hash::{BuildHasherDefault, Hasher};

/// Fixed-seed FNV-1a: cheap, deterministic across processes and platforms.
#[derive(Default)]
pub struct DetHasher(u64);

impl Hasher for DetHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 { 0xcbf2_9ce4_8422_2325 } else { self.0 };
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.0 = h;
    }
}

pub type BuildDet = BuildHasherDefault<DetHasher>;
pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildDet>;
pub type HashSet<T> = std::collections::HashSet<T, BuildDet>;
