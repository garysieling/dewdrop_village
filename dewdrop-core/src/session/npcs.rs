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
/// Canon's gift cadence: two per villager per week.
pub const GIFTS_PER_WEEK: u8 = 2;

/// Gift categories - the sheets' likes/dislikes translated into
/// giveable things (design/npcs.md). A held item is one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Flower,
    Art,
    Food,
    Weapon,
    Book,
    Doll,
    Tea,
    Fish,
    Soda,
    Trash,
}

impl ItemKind {
    pub fn name(&self) -> &'static str {
        match self {
            ItemKind::Flower => "a flower",
            ItemKind::Art => "a sketch",
            ItemKind::Food => "a snack",
            ItemKind::Weapon => "a little sword",
            ItemKind::Book => "a book",
            ItemKind::Doll => "a doll",
            ItemKind::Tea => "some tea",
            ItemKind::Fish => "a fish",
            ItemKind::Soda => "a soda",
            ItemKind::Trash => "a scrap of trash",
        }
    }
}

/// How a gift lands, with canon point values (+80/-40 scale, our meter
/// is 100 pts a star).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    Loved,
    Liked,
    Neutral,
    Disliked,
    Hated,
}

impl Reaction {
    pub fn points(&self) -> i32 {
        match self {
            Reaction::Loved => 80,
            Reaction::Liked => 45,
            Reaction::Neutral => 20,
            Reaction::Disliked => -20,
            Reaction::Hated => -40,
        }
    }
}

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
    /// The week `gifts_used` counts (day-1)/7 - the 2/week rule.
    pub gifts_week: u64,
    /// Gifts accepted this week.
    pub gifts_used: u8,
    /// Sheet flag: "can marry" (Mary is famously unmarriageable).
    pub marriageable: bool,
    /// Flower-asked at 5+ stars - the design's dating trigger.
    pub dating: bool,
    /// At 3 stars they invite you into their room (enforced when
    /// interiors exist).
    pub room_ok: bool,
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

    /// How a gift lands, by this villager's character-sheet tastes.
    pub fn reaction(&self, item: ItemKind) -> Reaction {
        let t = taste(self.id);
        if t.loves.contains(&item) {
            Reaction::Loved
        } else if t.hates.contains(&item) {
            Reaction::Hated
        } else if t.dislikes.contains(&item) {
            Reaction::Disliked
        } else if t.likes.contains(&item) {
            Reaction::Liked
        } else {
            Reaction::Neutral
        }
    }
}

/// A villager's tastes, translated from their character sheet's
/// likes/dislikes (design/npcs.md) into gift categories. `love_line` and
/// `hate_line` are the flavor they answer with; middling reactions get
/// generic lines.
pub struct Taste {
    pub loves: &'static [ItemKind],
    pub likes: &'static [ItemKind],
    pub dislikes: &'static [ItemKind],
    pub hates: &'static [ItemKind],
    pub love_line: &'static str,
    pub hate_line: &'static str,
}

pub fn taste(id: u8) -> Taste {
    let t = |loves: &'static [ItemKind], likes: &'static [ItemKind],
             dislikes: &'static [ItemKind], hates: &'static [ItemKind],
             love_line, hate_line| Taste {
        loves, likes, dislikes, hates, love_line, hate_line,
    };
    match id {
        // Mary: likes animals/friends/nature; dislikes trash, dead things,
        // weeds, upsetting her animals
        0 => t(
            &[ItemKind::Flower],
            &[ItemKind::Food],
            &[ItemKind::Weapon],
            &[ItemKind::Trash],
            "For me? That's real sweet - the hens will hear about this.",
            "A piece of junk? Mary doesn't keep trash, dear.",
        ),
        // Marigold: monster things, food, swords; hates ladylike + fish
        1 => t(
            &[ItemKind::Weapon],
            &[ItemKind::Food],
            &[ItemKind::Doll, ItemKind::Fish],
            &[],
            "Whoa - is that a real blade? Okay, you're officially cool.",
            "...What am I supposed to do with this?",
        ),
        // Cleo: art, drawing, nature, fancy talk; dislikes dead nature +
        // fish
        2 => t(
            &[ItemKind::Art],
            &[ItemKind::Flower, ItemKind::Book],
            &[ItemKind::Fish, ItemKind::Trash],
            &[],
            "You drew this?! The lines are amazing - I'm keeping it forever.",
            "Oh... um. It's very, uh, you. Thanks anyway?",
        ),
        // Lena: flowers, handmade art, talking; dislikes soda, trash,
        // daffodils, being lonely
        3 => t(
            &[ItemKind::Flower],
            &[ItemKind::Art],
            &[ItemKind::Soda],
            &[ItemKind::Trash],
            "A flower! You remembered - this is going on my desk!",
            "That's... a weird gift, honestly. I still like you though.",
        ),
        _ => t(&[], &[], &[], &[], "Thanks!", "Oh."),
    }
}

/// The starter cast on the Map 1 farm. Anchors are authored, not seeded,
/// so tests and art can rely on them; more villagers land when the
/// village map exists.
pub fn cast() -> Vec<Npc> {
    let npc = |id, name, x, y, strip, palette, marriageable, lines| Npc {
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
        gifts_week: 0,
        gifts_used: 0,
        marriageable,
        dating: false,
        room_ok: false,
        said: 0,
        lines,
        strip,
        palette,
    };
    vec![
        // Mary, the farmer neighbor - wanders by the coop end of the farm;
        // "u can't marry Mary!"
        npc(0, "Mary", 9.0, 20.0, "", 0, false, &[
            "Mornin'! The chickens are in rare form today.",
            "Don't mind the mud - that's just honest work.",
            "If my hens like you, you're alright by me.",
        ]),
        // Marigold, the rebel twin - loiters on the meadow-gate path
        npc(1, "Marigold", 42.0, 10.0, "marigold", 1, true, &[
            "You're the new farmer? Cool. Don't expect me to be ladylike.",
            "I heard something weird lives past the Meadows. I'm gonna fight it.",
            "Mom hates my swords. I'm keeping them anyway.",
        ]),
        // Cleo, the artist twin - paints by the well and the crop plots
        npc(2, "Cleo", 36.0, 26.0, "cleo", 2, true, &[
            "Oh! Hi! Sorry, I have paint literally everywhere.",
            "The light on your field is SO good today. I had to paint it.",
            "Marigold says hi. Probably. If she likes you.",
        ]),
        // Lena - strolls the door path; the design says she's easy stars
        npc(3, "Lena", 24.0, 15.0, "", 3, true, &[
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

/// Offer the held item to the nearest villager in talk reach. Canon's
/// cadence: two gifts a week each; the reaction follows their character
/// sheet, scoring canon points (+80 loved .. -40 hated). The item is only
/// consumed when the gift lands.
pub fn give(game: &mut super::Game) {
    let (px, py) = (game.player.x, game.player.y);
    let Some(i) = game
        .npcs
        .iter()
        .enumerate()
        .map(|(i, n)| (i, (n.x - px).hypot(n.y - py)))
        .filter(|(_, d)| *d <= TALK_REACH)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(i, _)| i)
    else {
        return;
    };
    let Some(&(item, _)) = game.player.bag.get(game.player.held) else {
        game.event_log.push(format!("day {} - your bag is empty", game.day));
        return;
    };
    let week = (game.day - 1) / 7;
    let n = &mut game.npcs[i];
    if n.gifts_week != week {
        n.gifts_week = week;
        n.gifts_used = 0;
    }
    if n.gifts_used >= GIFTS_PER_WEEK {
        let name = n.name;
        game.talk_log.push(format!(
            "day {} - {}: I can't take another gift this week!",
            game.day, name
        ));
        return;
    }
    n.gifts_used += 1;
    let reaction = n.reaction(item);
    let t = taste(n.id);
    let line = match reaction {
        Reaction::Loved => t.love_line,
        Reaction::Hated => t.hate_line,
        Reaction::Liked => "Oh, nice - I like this!",
        Reaction::Disliked => "Hm. Not really my thing, sorry.",
        Reaction::Neutral => "Oh, thanks.",
    };
    let pts = reaction.points();
    n.friendship = (n.friendship as i64 + pts as i64).clamp(0, MAX_PTS as i64) as u32;
    n.facing = facing_of(px - n.x, py - n.y);
    game.player.facing = facing_of(n.x - px, n.y - py);
    let name = n.name;
    game.talk_log
        .push(format!("day {} - {}: {}", game.day, name, line));
    // consume one of the held item
    let held = game.player.held;
    let slot = &mut game.player.bag[held];
    slot.1 -= 1;
    if slot.1 == 0 {
        game.player.bag.remove(held);
        if game.player.held >= game.player.bag.len() {
            game.player.held = game.player.bag.len().saturating_sub(1);
        }
    }
    super::events::after_gift(game, i, item);
}

/// Cycle which bag slot the player is holding (skips empties).
pub fn cycle_item(game: &mut super::Game) {
    if game.player.bag.is_empty() {
        game.player.held = 0;
        return;
    }
    game.player.held = (game.player.held + 1) % game.player.bag.len();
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
