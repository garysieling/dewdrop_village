//! Ranching and foraging: the coop's chickens grow from chicks into
//! egg-layers (answers-farming-chickens.jpg), the held `Interact` pets
//! them or chops the nearest tree/rock/bush for building goods, and
//! Bia's coop upgrade trades 1,000 gold + 400 wood for better eggs.
//!
//! Eggs and other finds land as `GroundItem`s the player walks over to
//! pick up - the same path future forage (meadow mushrooms) will use.

use super::map::StructKind;
use super::npcs::{is_livestock, is_pet, ItemKind, LAY_MOOD, MOOD_DECAY, PET_MOOD};
use super::{ChoiceKind, Game, PendingChoice};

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
/// Adopting a duck from Mary's pen (answers-farming-chickens.jpg).
pub const DUCK_ADOPT_GOLD: u32 = 1500;
/// One-time flag: the duck already lives at Mary's.
pub const DUCK_FLAG: &str = "mary_duck";
/// Tiles a chopped/broken structure needs to regrow.
pub const REGROW_DAYS: u64 = 3;
/// How close the player must stand to pick a ground item up, tiles.
pub const PICKUP_REACH: f32 = 0.8;
/// How close a chicken must be to be petted, tiles.
pub const PET_REACH: f32 = 1.6;
/// Frames of heart-fx a pet shows after being petted (~0.7s).
pub const PET_FX_FRAMES: u8 = 40;
/// The day the stray animal shows up on the farm (answers-pets-crops).
pub const STRAY_DAY: u64 = 11;
/// Pet care hearts cap out here.
pub const MAX_HEARTS: u8 = 5;
/// The names the stray adoption offers.
pub const STRAY_NAMES: [&str; 3] = ["Biscuit", "Clover", "Maple"];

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
    // Bia's coop upgrade is a farm thing - Mary's shed shares the Coop
    // sprite but must not sell upgrades
    if kind == StructKind::Coop && game.loc == "farm" {
        coop_upgrade(game);
        return true;
    }
    if kind == StructKind::DuckPen {
        duck_adopt(game);
        return true;
    }
    if kind == StructKind::PetBowl {
        pet_bowl(game);
        return true;
    }
    false
}

/// The pet bowl: fill food + water once a day for whichever pet the
/// picker chose (answers-pets-crops.jpg - dogs/cats/parrots/horses
/// all eat from it).
fn pet_bowl(game: &mut Game) {
    let Some(p) = game
        .critters
        .iter()
        .position(|c| is_pet(c.kind) && !c.stray)
    else {
        game.event_log.push(format!(
            "day {} - the pet bowl sits empty - no pet yet",
            game.day
        ));
        return;
    };
    let c = &mut game.critters[p];
    if c.fed_day == game.day {
        game.event_log.push(format!(
            "day {} - {}'s bowl is already full",
            game.day,
            c.label()
        ));
        return;
    }
    c.fed_day = game.day;
    c.mood = c.mood.saturating_add(PET_MOOD / 2).min(100);
    game.event_log.push(format!(
        "day {} - filled {}'s food and water bowls",
        game.day,
        c.label()
    ));
}

/// Work the faced gatherable once: the structure comes down and a
/// silent respawn timer starts - it reappears overnight, no nag.
fn gather(game: &mut Game, t: (i32, i32), kind: StructKind, item: ItemKind, count: u16) -> bool {
    if game.player.energy < super::farm::WORK_COST {
        game.event_log
            .push(format!("day {} - too tired to work", game.day));
        return true;
    }
    game.player.energy -= super::farm::WORK_COST;
    if let Some(p) = game
        .map
        .structures
        .iter()
        .position(|s| s.kind == kind && s.x == t.0 && s.y == t.1)
    {
        game.map.structures.remove(p);
    }
    game.map.regrow.insert(t, (game.day + REGROW_DAYS, kind));
    super::shops::merge_stack(&mut game.player.bag, item, count);
    game.event_log.push(format!(
        "day {} - gathered {} {}",
        game.day,
        count,
        item.name()
    ));
    true
}

/// Midnight: gatherables whose timer ran out quietly reappear.
fn respawn_gatherables(map: &mut super::map::Map, day: u64) {
    let ready: Vec<((i32, i32), StructKind)> = map
        .regrow
        .iter()
        .filter(|(_, &(d, _))| d <= day)
        .map(|(&t, &(_, k))| (t, k))
        .collect();
    for (t, kind) in ready {
        map.regrow.remove(&t);
        map.add(kind, t.0, t.1, 1, 1);
    }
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

/// Mary's duck pen: one duck for 1,500 gold, once (the page says ducks
/// can be adopted from Mary's Farm - it doesn't say how many, so one
/// keeps it simple; a second pen can revisit later).
fn duck_adopt(game: &mut Game) {
    if game.flags.contains(DUCK_FLAG) {
        game.event_log.push(format!(
            "day {} - Mary: your duck's already settled in!",
            game.day
        ));
        return;
    }
    if game.gold < DUCK_ADOPT_GOLD {
        game.event_log.push(format!(
            "day {} - Mary: a duck runs {}g - eggs and all. Save up!",
            game.day, DUCK_ADOPT_GOLD
        ));
        return;
    }
    game.gold -= DUCK_ADOPT_GOLD;
    game.flags.insert(DUCK_FLAG.to_string());
    // the duckling waits on the grass south of the pen (the pen only
    // exists on marys_farm, so the live critters are always the right
    // list here)
    let pen = game
        .map
        .structures
        .iter()
        .find(|s| s.kind == StructKind::DuckPen)
        .map(|s| (s.x + s.w / 2, s.y + s.h + 1))
        .unwrap_or((29, 23));
    let x = pen.0 as f32 + 0.5;
    let mut y = pen.1 as f32 + 0.5;
    if game.map.blocked_point(x, y) {
        y -= 1.0; // the row between pen and lake instead
    }
    let variant = game.rng.gen_range(0, 4) as u8;
    game.critters
        .push(super::npcs::Critter::chick(5, variant, x, y));
    game.event_log.push(format!(
        "day {} - Mary sold you a duckling (-{}g)! It'll grow up by the \
         lake and lay eggs when it's happy.",
        game.day, DUCK_ADOPT_GOLD
    ));
}

/// `Interact` with no tile action: pet the nearest critter in reach -
/// livestock or your own pet (a stray wants `try_stray` first).
/// Returns true when something was petted.
pub fn try_pet(game: &mut Game) -> bool {
    let (px, py) = (game.player.x, game.player.y);
    let mut best: Option<usize> = None;
    let mut best_d = PET_REACH * PET_REACH;
    for (i, c) in game.critters.iter().enumerate() {
        let ours = is_livestock(c.kind) || (is_pet(c.kind) && !c.stray);
        if !ours {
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
    let label = if is_pet(c.kind) {
        c.label().to_string()
    } else if c.grown() {
        match c.kind {
            0 => "hen".to_string(),
            5 => "duck".to_string(),
            _ => c.label().to_string(), // goat / cow / sheep
        }
    } else {
        "chick".to_string()
    };
    if c.petted_day == game.day {
        c.pet_fx = PET_FX_FRAMES / 3; // a small "already petted" wiggle
        game.event_log.push(format!(
            "day {} - the {} already got its ear rubbed today",
            game.day, label
        ));
        return true;
    }
    c.petted_day = game.day;
    c.pet_fx = PET_FX_FRAMES;
    c.mood = c.mood.saturating_add(PET_MOOD).min(100);
    game.event_log.push(format!(
        "day {} - petted the {} (it's cheerful)",
        game.day, label
    ));
    true
}

/// How close the horse pet must be to mount, tiles.
pub const RIDE_REACH: f32 = 2.5;
/// The pet kind that's rideable - the horse.
pub const HORSE_KIND: u8 = 4;

/// `Ride` (R): hop on the horse pet for a fast trail ride, or dismount.
/// The horse has to be the adopted pet (not a stray, not livestock).
pub fn ride(game: &mut Game) {
    if game.player.mounted {
        game.player.mounted = false;
        game.event_log.push(format!("day {} - slid off the horse", game.day));
        return;
    }
    let (px, py) = (game.player.x, game.player.y);
    let Some(i) = game
        .critters
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind == HORSE_KIND && !c.stray)
        .map(|(i, c)| (i, (c.x - px).hypot(c.y - py)))
        .filter(|(_, d)| *d <= RIDE_REACH)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(i, _)| i)
    else {
        game.event_log.push(format!(
            "day {} - no horse close enough to ride (R again to dismount)",
            game.day
        ));
        return;
    };
    game.player.mounted = true;
    let name = game.critters[i].label().to_string();
    game.event_log.push(format!(
        "day {} - hopped on {}! R again to slide off",
        game.day, name
    ));
}

/// `Interact` near the day-11 stray: offer to help it - the player
/// picks a name from `STRAY_NAMES` through the usual choice scene.
/// Returns true when a stray was in reach (handled or already pending).
pub fn try_stray(game: &mut Game) -> bool {
    if game.pending_choice.is_some() {
        return false; // a scene is already waiting on an answer
    }
    let (px, py) = (game.player.x, game.player.y);
    let near = game
        .critters
        .iter()
        .any(|c| c.stray && (c.x - px).hypot(c.y - py) <= PET_REACH);
    if !near {
        return false;
    }
    game.pending_choice = Some(PendingChoice {
        kind: ChoiceKind::PetName,
        beat: 0,
        npc: u8::MAX,
        prompt: "A friendly stray is watching you. What should we call it?"
            .to_string(),
        options: [STRAY_NAMES[0], STRAY_NAMES[1], STRAY_NAMES[2]],
    });
    game.event_log.push(format!(
        "day {} - answer with 1, 2 or 3 to name your new pet!",
        game.day
    ));
    true
}

/// `Command::Choice` on a `PetName` scene: the stray becomes a pet -
/// it starts following and keeps the picked name forever.
pub fn adopt_stray(game: &mut Game, name: &str) {
    // the stray may be parked in the farm world if the player travelled
    let mut found = false;
    for c in game
        .critters
        .iter_mut()
        .chain(game.worlds.values_mut().flat_map(|w| w.2.iter_mut()))
    {
        if c.stray {
            c.stray = false;
            c.name = name.to_string();
            c.hearts = 1;
            c.ax = c.x;
            c.ay = c.y;
            found = true;
            break;
        }
    }
    if found {
        game.event_log.push(format!(
            "day {} - {} joined the farm! Fill its bowl and pet it daily \
             to grow its hearts.",
            game.day, name
        ));
    }
}

/// Day 11: a stray dog/cat/parrot appears somewhere on the farm -
/// deterministic per seed through `game.rng`.
fn maybe_spawn_stray(game: &mut Game) {
    if game.day != STRAY_DAY || game.flags.contains("stray_day11") {
        return;
    }
    game.flags.insert("stray_day11".to_string());
    let kind = game.rng.gen_range(1, 4) as u8; // dog, cat or parrot
    let variant = game.rng.gen_range(0, 4) as u8;
    // find the farm map wherever it's parked, then a free grass tile
    let (map, critters) = if game.loc == "farm" {
        (&mut game.map, &mut game.critters)
    } else {
        let w = game.worlds.get_mut("farm").expect("farm world exists");
        (&mut w.0, &mut w.2)
    };
    let (w, h) = (map.w, map.h);
    let mut spot = (10.0, 20.0);
    for _ in 0..40 {
        let x = game.rng.gen_range(3, w - 3) as f32 + 0.5;
        let y = game.rng.gen_range(3, h - 3) as f32 + 0.5;
        if !map.blocked_point(x, y)
            && map.ground(x.floor() as i32, y.floor() as i32) != super::Ground::Soil
        {
            spot = (x, y);
            break;
        }
    }
    let species = match kind {
        1 => "parrot",
        2 => "dog",
        _ => "cat",
    };
    critters.push(super::npcs::Critter::stray(kind, variant, spot.0, spot.1));
    game.event_log.push(format!(
        "day {} - a stray {} is hanging around the farm - maybe it needs a home",
        game.day, species
    ));
}

/// Midnight pet care: a pet that was both fed and petted yesterday
/// gains a heart (cap `MAX_HEARTS`); one that got neither loses one.
fn care_pets(game: &mut Game) {
    let yday = game.day.saturating_sub(1);
    for c in game.critters.iter_mut() {
        if !(is_pet(c.kind) && !c.stray) {
            continue;
        }
        let fed = c.fed_day == yday;
        let petted = c.petted_day == yday;
        if fed && petted && c.hearts < MAX_HEARTS {
            c.hearts += 1;
            game.event_log.push(format!(
                "day {} - {} seems happy (+1 heart)",
                game.day,
                c.label()
            ));
        } else if !fed && !petted && c.hearts > 0 {
            c.hearts -= 1;
            game.event_log.push(format!(
                "day {} - {} seems a little neglected (-1 heart)",
                game.day,
                c.label()
            ));
        }
    }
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
        if c.grown() && c.mood >= LAY_MOOD && super::npcs::lays_eggs(c.kind) {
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
    // and every map's gathered tiles quietly come back
    respawn_gatherables(&mut game.map, game.day);
    for (_, (map, _, _)) in game.worlds.iter_mut() {
        respawn_gatherables(map, game.day);
    }
    care_pets(game);
    maybe_spawn_stray(game);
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
