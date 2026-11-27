//! dewdrop-core: the sim. Authoritative, deterministic per seed, never
//! draws. Layers per `docs/architecture.md`: the public view is
//! `session::UiModel`; the omniscient probe is `session::probe`.

pub mod engine;
pub mod session;

pub use session::*;
