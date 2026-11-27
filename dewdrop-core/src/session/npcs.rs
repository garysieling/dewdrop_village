//! Villagers: the designer's cast placed on the map. Each amble drifts
//! around an authored anchor, and `Command::Talk` trades a sheet-grounded
//! line for friendship - +20 points once a day (canon's cadence), 100
//! points a star. Stars are the design's progression: 3 enters their
//! room, 5 starts dating (flowers from Haveir), 10 marries
//! (`design/INDEX.md`, `design/npcs.md` for the sheets).

use super::map::Ground;
use super::Dir;

/// Friendship points per star. The meter runs 0-10 stars.
pub const PTS_PER_STAR: u32 = 100;
/// A daily chat is worth this much (canon's +20).
pub const TALK_PTS: u32 = 20;
/// The meter tops out at the design's marriage threshold.
pub const MAX_PTS: u32 = PTS_PER_STAR * 10;
/// How close the player must stand to talk, in tiles.
pub const TALK_REACH: f32 = 1.8;
/// Villager stroll speed, tiles/sec - slower than the player's 4.5.
pub const AMBLE_SPEED: f32 = 2.0;
/// Odds an idle villager picks a stroll target each frame (~1 per 4s).
pub const AMBLE_ODDS: f32 = 1.0 / 240.0;
/// How far from their anchor a stroll may wander, tiles.
pub const AMBLE_RANGE: i32 = 3;

/// A villager on the map.
pub struct Npc {
    pub id: u8,
    pub name: &'static str,
    /// Feet position, tile coords.
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    /// The spot the amble drifts around (their "place" on the farm).
    pub ax: f32,
    pub ay: f32,
    pub target: Option<(f32, f32)>,
    pub moving: bool,
    /// Friendship points earned; `stars()` derives the meter.
    pub friendship: u32,
    /// The last day a talk gave points - the once-a-day rule.
    pub talk_pts_day: u64,
    /// Lines said so far; picks round-robin so repeats are deterministic.
    pub said: u32,
    /// Things they say, grounded in their character sheet.
    pub lines: &'static [&'static str],
    /// RD strip name in `assets/rd/<strip>-walk.png`, or "" for a
    /// procedural palette figure.
    pub strip: &'static str,
    /// Palette index into the client's NPC_LOOKS table.
    pub palette: u8,
}

impl Npc {
    /// The design's star meter, 0-10.
    pub fn stars(&self) -> u32 {
        (self.friendship / PTS_PER_STAR).min(MAX_PTS / PTS_PER_STAR)
    }
}

/// The starter cast on the Map 1 farm. Anchors are authored, not seeded,
/// so tests and art can rely on them; more villagers land when the
/// village map exists.
pub fn cast() -> Vec<Npc> {
    let npc = |id, name, x, y, strip, palette, lines| Npc {
        id,
        name,
        x: x as f32,
        y: y as f32,
        facing: Dir::Down,
        ax: x as f32,
        ay: y as f32,
        target: None,
        moving: false,
        friendship: 0,
        talk_pts_day: 0,
        said: 0,
        lines,
        strip,
        palette,
    };
    vec![
        // Mary, the farmer neighbor - wanders by the coop end of the farm
        npc(0, "Mary", 9.0, 20.0, "", 0, &[
            "Mornin'! The chickens are in rare form today.",
            "Don't mind the mud - that's just honest work.",
            "If my hens like you, you're alright by me.",
        ]),
        // Marigold, the rebel twin - loiters on the meadow-gate path
        npc(1, "Marigold", 42.0, 10.0, "marigold", 1, &[
            "You're the new farmer? Cool. Don't expect me to be ladylike.",
            "I heard something weird lives past the Meadows. I'm gonna fight it.",
            "Mom hates my swords. I'm keeping them anyway.",
        ]),
        // Cleo, the artist twin - paints by the well and the crop plots
        npc(2, "Cleo", 36.0, 26.0, "cleo", 2, &[
            "Oh! Hi! Sorry, I have paint literally everywhere.",
            "The light on your field is SO good today. I had to paint it.",
            "Marigold says hi. Probably. If she likes you.",
        ]),
        // Lena - strolls the door path; the design says she's easy stars
        npc(3, "Lena", 24.0, 15.0, "", 3, &[
            "Hi!! I made you something - well, I will. Someday.",
            "You seem nice. The village is going to love you.",
            "Don't be a stranger, okay?",
        ]),
    ]
}

/// One frame of village life: stroll to a target or pick a new one near
/// the anchor. Shares the player's slide-walk so walls behave the same.
pub fn step(game: &mut super::Game) {
    for i in 0..game.npcs.len() {
        // already strolling: step toward the target, drop it when stuck
        if let Some((tx, ty)) = game.npcs[i].target {
            let (x, y) = (game.npcs[i].x, game.npcs[i].y);
            let (dx, dy) = (tx - x, ty - y);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.15 {
                game.npcs[i].target = None;
                game.npcs[i].moving = false;
                continue;
            }
            let (ux, uy) = (dx / dist, dy / dist);
            game.npcs[i].facing = facing_of(ux, uy);
            let step = AMBLE_SPEED / super::FPS as f32;
            let mut moved = false;
            if !game.map.blocked_point(x + ux * step, y) {
                game.npcs[i].x += ux * step;
                moved = true;
            }
            if !game.map.blocked_point(game.npcs[i].x, y + uy * step) {
                game.npcs[i].y += uy * step;
                moved = true;
            }
            game.npcs[i].moving = true;
            if !moved {
                game.npcs[i].target = None;
            }
            continue;
        }
        game.npcs[i].moving = false;
        // idle: maybe pick a new stroll near the anchor
        if game.rng.chance(AMBLE_ODDS) {
            let (ax, ay) = (game.npcs[i].ax, game.npcs[i].ay);
            let tx = ax + game.rng.gen_range(-AMBLE_RANGE, AMBLE_RANGE + 1) as f32;
            let ty = ay + game.rng.gen_range(-AMBLE_RANGE, AMBLE_RANGE + 1) as f32;
            // villagers keep off walls and the crop plots
            if !game.map.blocked_point(tx, ty)
                && game.map.ground(tx.floor() as i32, ty.floor() as i32) != Ground::Soil
            {
                game.npcs[i].target = Some((tx, ty));
            }
        }
    }
}

/// The coarse 4-way facing for a unit direction.
pub fn facing_of(ux: f32, uy: f32) -> Dir {
    if ux.abs() > uy.abs() {
        if ux > 0.0 { Dir::Right } else { Dir::Left }
    } else if uy > 0.0 {
        Dir::Down
    } else {
        Dir::Up
    }
}
