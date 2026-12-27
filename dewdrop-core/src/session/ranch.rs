//! Ranching and foraging: the coop's chickens grow from chicks into
//! egg-layers (answers-farming-chickens.jpg), the held `Interact` pets
//! them or chops the nearest tree/rock/bush for building goods, and
//! Bia's coop upgrade trades 1,000 gold + 400 wood for better eggs.
//!
//! Eggs and other finds land as `GroundItem`s the player walks over to
//! pick up - the same path future forage (meadow mushrooms) will use.

use super::map::StructKind;
use super::npcs::{is_livestock, ItemKind, LAY_MOOD, MOOD_DECAY, PET_MOOD};
use super::Game;

/// An item lying in the world, waiting to be picked up. `loc` pins it
/// to the world it was found in - a farm egg can't be grabbed from the
/// village at the same tile coords.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundItem {
    pub x: f32,
    pub y: f32,
    pub item: ItemKind,
    pub loc: &'static str,
}

/// Bia's coop upgrade (answers-farming-chickens.jpg).
pub const COOP_UPGRADE_GOLD: u32 = 1000;
pub const COOP_UPGRADE_WOOD: u16 = 400;
/// Tiles a chopped/broken structure needs to regrow.
pub const REGROW_DAYS: u64 = 3;
/// How close the player must stand to pick a ground item up, tiles.
pub const PICKUP_REACH: f32 = 0.8;
/// How close a chicken must be to be petted, tiles.
pub const PET_REACH: f32 = 1.6;

/// Egg quality odds (answers-money-shops.jpg bands): regular ~20g,
/// silver-star ~50g, gold ~75g, purple-star ~125g. Upgraded coops roll
/// the better tiers more often.
fn egg_tier(rng: &mut crate::engine::Rng, upgraded: bool) -> ItemKind {
    let roll = rng.gen_range(0, 100);
    let (silver, gold, purple) = if upgraded {
        (30, 17, 8)
    } else {
        (25, 10, 5)
    };
    if roll < purple {
        ItemKind::EggPurple
    } else if roll < purple + gold {
        ItemKind::EggGold
    } else if roll < purple + gold + silver {
        ItemKind::EggSilver
    } else {
        ItemKind::Egg
    }
}

/// What a faced gatherable structure yields.
fn gather_yield(kind: StructKind) -> Option<(ItemKind, u16)> {
    match kind {
        StructKind::Tree => Some((ItemKind::Wood, 3)),
        StructKind::Rock => Some((ItemKind::Rock, 2)),
        StructKind::Bush => Some((ItemKind::Branch, 2)),
        _ => None,
    }
}

/// The faced tile inside this structure's footprint, if any.
fn faced_kind(game: &Game, t: (i32, i32)) -> Option<StructKind> {
    game.map
        .structures
        .iter()
        .find(|s| {
            t.0 >= s.x && t.0 < s.x + s.w && t.1 >= s.y && t.1 < s.y + s.h
        })
        .map(|s| s.kind)
}

/// `Interact` on a gatherable or the coop - returns true when the faced
/// tile was one of ours.
pub fn interact_structure(game: &mut Game, t: (i32, i32)) -> bool {
    let Some(kind) = faced_kind(game, t) else {
        return false;
    };
    if let Some((item, count)) = gather_yield(kind) {
        return gather(game, t, kind, item, count);
    }
    if kind == StructKind::Coop {
        coop_upgrade(game);
        return true;
    }
    false
}

/// Chop/mine/pick the faced structure once per `REGROW_DAYS`.
fn gather(game: &mut Game, t: (i32, i32), kind: StructKind, item: ItemKind, count: u16) -> bool {
    if game.map.regrow.get(&t).map(|&day| day > game.day).unwrap_or(false) {
        game.event_log.push(format!(
            "day {} - that {} is still regrowing",
            game.day,
            match kind {
                StructKind::Tree => "tree",
                StructKind::Rock => "rock",
                _ => "bush",
            }
        ));
        return true;
    }
    if game.player.energy < super::farm::WORK_COST {
        game.event_log
            .push(format!("day {} - too tired to work", game.day));
        return true;
    }
    game.player.energy -= super::farm::WORK_COST;
    game.map.regrow.insert(t, game.day + REGROW_DAYS);
    super::shops::merge_stack(&mut game.player.bag, item, count);
    game.event_log.push(format!(
        "day {} - gathered {} {}",
        game.day,
        count,
        item.name()
    ));
    true
}

/// Bia's coop upgrade: 1,000 gold + 400 wood, once. Upgraded hens roll
/// better egg tiers (the pages don't say more - #29 can revisit).
fn coop_upgrade(game: &mut Game) {
    if game.coop_upgraded {
        game.event_log
            .push(format!("day {} - Bia: the coop's already upgraded!", game.day));
        return;
    }
    if game.gold < COOP_UPGRADE_GOLD {
        game.event_log.push(format!(
            "day {} - Bia: a bigger coop runs {}g - you're short.",
            game.day, COOP_UPGRADE_GOLD
        ));
        return;
    }
    let wood = game
        .player
        .bag
        .iter()
        .find(|s| s.0 == ItemKind::Wood)
        .map(|s| s.1)
        .unwrap_or(0);
    if wood < COOP_UPGRADE_WOOD {
        game.event_log.push(format!(
            "day {} - Bia: and {} wood - chop some trees first.",
            game.day, COOP_UPGRADE_WOOD
        ));
        return;
    }
    game.gold -= COOP_UPGRADE_GOLD;
    // consume the wood
    let held = game.player.held;
    if let Some(pos) = game.player.bag.iter().position(|s| s.0 == ItemKind::Wood) {
        game.player.bag[pos].1 -= COOP_UPGRADE_WOOD;
        if game.player.bag[pos].1 == 0 {
            game.player.bag.remove(pos);
            if held >= game.player.bag.len() {
                game.player.held = game.player.bag.len().saturating_sub(1);
            }
        }
    }
    game.coop_upgraded = true;
    game.event_log.push(format!(
        "day {} - Bia upgraded the chicken coop (-{}g, -{} wood)! \
         The hens will lay finer eggs.",
        game.day, COOP_UPGRADE_GOLD, COOP_UPGRADE_WOOD
    ));
}

/// `Interact` with no tile action: pet the nearest chicken/duck in
/// reach. Returns true when something was petted.
pub fn try_pet(game: &mut Game) -> bool {
    let (px, py) = (game.player.x, game.player.y);
    let mut best: Option<usize> = None;
    let mut best_d = PET_REACH * PET_REACH;
    for (i, c) in game.critters.iter().enumerate() {
        if !is_livestock(c.kind) {
            continue;
        }
        let d = (c.x - px).hypot(c.y - py);
        if d * d <= best_d {
            best_d = d * d;
            best = Some(i);
        }
    }
    let Some(i) = best else { return false };
    let c = &mut game.critters[i];
    if c.petted_day == game.day {
        game.event_log.push(format!(
            "day {} - the {} already got its ear rubbed today",
            game.day,
            if c.kind == 0 { "chicken" } else { "duck" }
        ));
        return true;
    }
    c.petted_day = game.day;
    c.mood = c.mood.saturating_add(PET_MOOD).min(100);
    let name = if c.grown() {
        if c.kind == 0 { "hen" } else { "duck" }
    } else {
        "chick"
    };
    game.event_log.push(format!(
        "day {} - petted the {} (it's cheerful)",
        game.day, name
    ));
    true
}

/// One world's livestock at midnight: age a day, moods sag, and happy
/// adults leave an egg where they stand.
fn age_livestock(
    critters: &mut [super::npcs::Critter],
    rng: &mut crate::engine::Rng,
    upgraded: bool,
    loc: &'static str,
    drops: &mut Vec<GroundItem>,
) {
    for c in critters.iter_mut() {
        if !is_livestock(c.kind) {
            continue;
        }
        c.age_days = c.age_days.saturating_add(1);
        c.mood = c.mood.saturating_sub(MOOD_DECAY);
        if c.grown() && c.mood >= LAY_MOOD {
            drops.push(GroundItem {
                x: c.x,
                y: c.y,
                item: egg_tier(rng, upgraded),
                loc,
            });
        }
    }
}

/// Midnight ranch work across every world - parked worlds' coops keep
/// laying while the player is away.
pub fn day_roll(game: &mut Game) {
    let upgraded = game.coop_upgraded;
    age_livestock(
        &mut game.critters,
        &mut game.rng,
        upgraded,
        game.loc,
        &mut game.ground_items,
    );
    // worlds are keyed by name - the loc tag matches the key
    for (name, (_, _, critters)) in game.worlds.iter_mut() {
        age_livestock(critters, &mut game.rng, upgraded, *name, &mut game.ground_items);
    }
}

/// Walk-over pickup: ground items within reach fly into the bag.
pub fn collect_drops(game: &mut Game) {
    let (px, py) = (game.player.x, game.player.y);
    let mut got: Vec<GroundItem> = Vec::new();
    game.ground_items.retain(|it| {
        if it.loc != game.loc {
            return true; // belongs to another world
        }
        let d = (it.x - px).hypot(it.y - py);
        if d <= PICKUP_REACH {
            got.push(*it);
            false
        } else {
            true
        }
    });
    for it in got {
        super::shops::merge_stack(&mut game.player.bag, it.item, 1);
        game.event_log.push(format!(
            "day {} - picked up {}",
            game.day,
            it.item.name()
        ));
    }
}
