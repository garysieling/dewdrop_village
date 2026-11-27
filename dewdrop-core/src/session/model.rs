//! The public view: `UiModel` is everything a client (window, recorder,
//! wasm page, bot) may know about a frame. Serializable-friendly plain
//! data - no `Game` internals, no probe truth.

use super::map::{Exit, Ground, StructKind};
use super::Dir;

#[derive(Debug, Clone)]
pub struct StructView {
    pub kind: StructKind,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone)]
pub struct PlayerView {
    /// Feet position, tile coords
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    pub moving: bool,
}

/// One frame, as a player is allowed to see it.
#[derive(Debug, Clone)]
pub struct UiModel {
    pub seed: u64,
    pub day: u64,
    pub tick_of_day: u64,
    pub day_frames: u64,
    pub map_w: i32,
    pub map_h: i32,
    /// row-major grounds[y * map_w + x]
    pub grounds: Vec<Ground>,
    pub structures: Vec<StructView>,
    pub exits: Vec<Exit>,
    pub player: PlayerView,
    pub paused: bool,
}
