//! Pet care: the bowl fills once a day, fed+petted days grow hearts,
//! neglected days lose them, and the day-11 stray can be adopted and
//! named through the choice scene.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Give the player a dog pet (species 2) via the picker command.
fn give_pet(g: &mut Game) {
    let look = Look { pet: 2, pet_kind: 0, ..Look::default() };
    g.command(Command::Customize {
        name: "test".into(),
        look,
    });
}

/// Stand south of the pet bowl (18,9) facing up and interact.
fn fill_bowl(g: &mut Game) {
    g.player.x = 18.5;
    g.player.y = 10.5;
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
}

/// A clear grass tile with nothing farmable on it - petting needs a
/// faced tile that isn't soil, a structure, or a crop.
fn open_spot(g: &Game) -> (f32, f32) {
    for y in 3..g.map.h - 2 {
        for x in 3..g.map.w - 2 {
            if !matches!(g.map.ground(x, y), Ground::Grass | Ground::Path) {
                continue;
            }
            let in_struct = g.map.structures.iter().any(|s| {
                x >= s.x && x < s.x + s.w && y >= s.y && y < s.y + s.h
            });
            if in_struct || g.map.crops.contains_key(&(x, y)) {
                continue;
            }
            // stand one tile south of it, facing up at it
            let (px, py) = (x as f32 + 0.5, y as f32 + 1.5);
            if !g.map.blocked_point(px, py) {
                return (px, py);
            }
        }
    }
    panic!("no open spot on the farm");
}

/// Pet whatever follows the player: stand at an open spot facing a
/// plain grass tile, let the pet catch up, and interact.
fn pet_the_pet(g: &mut Game) {
    let (x, y) = open_spot(g);
    g.player.x = x;
    g.player.y = y;
    g.player.facing = Dir::Up;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    run(g, 1200); // the pet crosses the farm to its person
    g.command(Command::Interact);
}

fn pet_idx(g: &Game) -> usize {
    g.critters
        .iter()
        .position(|c| npcs::is_pet(c.kind) && !c.stray)
        .expect("the player has a pet")
}

#[test]
fn the_bowl_refuses_without_a_pet() {
    let mut g = Game::new_seeded(1);
    fill_bowl(&mut g);
    assert!(g.event_log.iter().any(|l| l.contains("no pet yet")));
}

#[test]
fn the_bowl_fills_once_per_day() {
    let mut g = Game::new_seeded(1);
    give_pet(&mut g);
    fill_bowl(&mut g);
    let i = pet_idx(&g);
    assert_eq!(g.critters[i].fed_day, g.day);
    // again the same day: no refill
    fill_bowl(&mut g);
    assert!(g.event_log.iter().any(|l| l.contains("already full")));
    // next day it can be filled again
    run(&mut g, DAY_FRAMES);
    fill_bowl(&mut g);
    assert_eq!(g.critters[i].fed_day, g.day);
}

#[test]
fn petting_shows_a_burst_of_hearts() {
    let mut g = Game::new_seeded(1);
    give_pet(&mut g);
    pet_the_pet(&mut g);
    let p = pet_idx(&g);
    assert!(g.critters[p].pet_fx > 0, "petting should start the heart-fx");
    // it ticks down and is gone after the flourish
    run(&mut g, ranch::PET_FX_FRAMES as u64 + 5);
    assert_eq!(g.critters[p].pet_fx, 0);
}

#[test]
fn a_fed_and_petted_day_grows_a_heart() {
    let mut g = Game::new_seeded(1);
    give_pet(&mut g);
    let before = g.critters[pet_idx(&g)].hearts;
    fill_bowl(&mut g);
    pet_the_pet(&mut g);
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.critters[pet_idx(&g)].hearts, before + 1);
    assert!(g.event_log.iter().any(|l| l.contains("+1 heart")));
}

#[test]
fn a_neglected_day_loses_a_heart() {
    let mut g = Game::new_seeded(1);
    give_pet(&mut g);
    // day 1: neither fed nor petted -> heart lost at midnight
    run(&mut g, DAY_FRAMES);
    let i = pet_idx(&g);
    assert_eq!(g.critters[i].hearts, 0, "started at 1, neglected to 0");
    // stays floored at 0
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.critters[i].hearts, 0);
}

#[test]
fn feeding_alone_does_not_add_a_heart() {
    let mut g = Game::new_seeded(1);
    give_pet(&mut g);
    fill_bowl(&mut g);
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.critters[pet_idx(&g)].hearts, 1, "fed but not petted: hold");
}

#[test]
fn a_stray_appears_on_day_11() {
    let mut g = Game::new_seeded(1);
    run(&mut g, DAY_FRAMES * 10);
    assert_eq!(g.day, 11);
    let stray = g
        .critters
        .iter()
        .find(|c| c.stray)
        .expect("the day-11 stray is on the farm");
    assert!((1..=3).contains(&stray.kind), "dog, cat or parrot");
    // one-shot: it doesn't respawn
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.critters.iter().filter(|c| c.stray).count(), 1);
}

/// Stand next to the stray and interact from each side until the faced
/// tile is workable (the stray wanders, so its tile may be anything).
fn stray_interact(g: &mut Game) {
    for _ in 0..8 {
        if g.pending_choice.is_some() {
            return;
        }
        let s = g.critters.iter().find(|c| c.stray).unwrap();
        let (sx, sy) = (s.x, s.y);
        // try standing south of it facing up first, then other sides
        for (dx, dy, f) in [
            (0.0, 1.2, Dir::Up),
            (0.0, -1.2, Dir::Down),
            (1.2, 0.0, Dir::Left),
            (-1.2, 0.0, Dir::Right),
        ] {
            g.player.x = sx + dx;
            g.player.y = sy + dy;
            g.player.facing = f;
            g.player.target = None;
            g.player.walk = (0.0, 0.0);
            g.command(Command::Interact);
            if g.pending_choice.is_some() {
                return;
            }
        }
    }
}

#[test]
fn the_stray_offers_a_name_choice_and_gets_adopted() {
    let mut g = Game::new_seeded(1);
    run(&mut g, DAY_FRAMES * 10);
    stray_interact(&mut g);
    let c = g.pending_choice.as_ref().expect("a naming scene opens");
    assert_eq!(c.kind, ChoiceKind::PetName);
    // pick the first offered name
    g.command(Command::Choice(0));
    assert!(g.pending_choice.is_none());
    assert!(
        g.critters
            .iter()
            .any(|c| !c.stray && c.kind != 0 && c.name == "Biscuit"),
        "the stray became a pet named Biscuit"
    );
    let pet = g
        .critters
        .iter()
        .find(|c| c.name == "Biscuit")
        .unwrap();
    assert_eq!(pet.hearts, 1);
    // adopted: it follows the player now
    run(&mut g, 600);
    let pet = g.critters.iter().find(|c| c.name == "Biscuit").unwrap();
    assert!(!pet.stray, "no longer a stray");
}

#[test]
fn an_adopted_pet_keeps_its_name_and_follows() {
    let mut g = Game::new_seeded(1);
    // drop a stray right next to the player, no need to wait for day 11
    let (px, py) = (g.player.x, g.player.y);
    g.critters
        .push(npcs::Critter::stray(2, 0, px + 1.0, py));
    stray_interact(&mut g);
    assert!(g.pending_choice.is_some());
    g.command(Command::Choice(1)); // "Clover"
    assert!(g.critters.iter().any(|c| c.name == "Clover" && !c.stray));
    // walk away: the pet catches up
    g.player.x += 6.0;
    run(&mut g, 1200);
    let pet = g
        .critters
        .iter()
        .find(|c| c.name == "Clover")
        .expect("the pet is still around");
    let d = (pet.x - g.player.x).hypot(pet.y - g.player.y);
    assert!(d < 8.0, "the pet followed its person (d={d})");
}

/// Give the player a horse pet (species 4) via the picker command.
fn give_horse(g: &mut Game) {
    let look = Look { pet: 4, pet_kind: 0, ..Look::default() };
    g.command(Command::Customize {
        name: "test".into(),
        look,
    });
}

#[test]
fn the_horse_pet_can_be_ridden_and_dismounted() {
    let mut g = Game::new_seeded(1);
    give_horse(&mut g);
    // the horse spawns at heel - already in ride reach
    g.command(Command::Ride);
    assert!(g.player.mounted, "mounted the horse");
    assert!(g.event_log.iter().any(|l| l.contains("hopped on")));
    // it snaps under the rider and shares facing
    run(&mut g, 30);
    let horse = g
        .critters
        .iter()
        .find(|c| c.kind == 4)
        .expect("the horse is still around");
    assert_eq!(horse.x, g.player.x);
    assert_eq!(horse.y, g.player.y);
    g.command(Command::Ride);
    assert!(!g.player.mounted, "slid off");
    assert!(g.event_log.iter().any(|l| l.contains("slid off")));
}

#[test]
fn riding_beats_even_a_sprint() {
    // sprint baseline: 60 frames at run speed, no pet needed. Walk
    // south - east is the farm's gate to the village.
    let mut g = Game::new_seeded(1);
    let y0 = g.player.y;
    g.command(Command::Run(true));
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 60);
    let run_dist = g.player.y - y0;
    // mounted: same walk, no run key needed
    let mut g2 = Game::new_seeded(1);
    let y1 = g2.player.y;
    give_horse(&mut g2);
    g2.command(Command::Ride);
    assert!(g2.player.mounted);
    g2.command(Command::Walk(0.0, 1.0));
    run(&mut g2, 60);
    let ride_dist = g2.player.y - y1;
    assert!(ride_dist > run_dist * 1.3, "ride {ride_dist} vs run {run_dist}");
}

#[test]
fn no_horse_no_ride() {
    let mut g = Game::new_seeded(1);
    give_pet(&mut g); // a dog, not a horse
    g.command(Command::Ride);
    assert!(!g.player.mounted);
    assert!(g.event_log.iter().any(|l| l.contains("no horse")));
}
