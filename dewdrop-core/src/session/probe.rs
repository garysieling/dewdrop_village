//! The omniscient view: the hidden truth, for tests and harnesses only.
//! Nothing in `model.rs`, the client or the wasm page may read the probe -
//! that's layering rule 3 (`docs/architecture.md`).

use super::Game;

/// Everything the probe can see. Grows as secrets land (who secretly
/// likes whom, quest states, hidden timers).
#[derive(Debug)]
pub struct ProbeView {
    pub day: u64,
    pub frame: u64,
    pub player: (f32, f32),
    pub rng_state: u64,
    pub n_structures: usize,
}

impl Game {
    /// The truth, for tests. Not for clients.
    pub fn probe(&self) -> ProbeView {
        ProbeView {
            day: self.day,
            frame: self.frame,
            player: (self.player.x, self.player.y),
            rng_state: self.rng.next_u64_state(),
            n_structures: self.map.structures.len(),
        }
    }
}
