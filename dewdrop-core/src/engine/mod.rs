//! Engine plumbing shared by the sim: deterministic collections, the
//! seeded RNG, and the pixel buffer the client rasterizes into.

pub mod buffer;
pub mod det;
pub mod rng;

pub use buffer::Buffer;
pub use rng::Rng;
