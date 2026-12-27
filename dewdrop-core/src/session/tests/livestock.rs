//! Ranching: chicks grow up, happy adults lay eggs, petting cheers
//! them, the coop upgrade costs gold + wood, and chopping yields
//! building materials.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Stand just south of the first critter and interact (pet it).
fn pet_first_critter(g: &mut Game) {
    g.player.x = g.critters[0].x;
    g.player.y = g.critters[0].y + 1.0;
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
}

#[test]
fn the_coop_starts_with_two_chicks() {
    let g = Game::new_seeded(1);
    assert_eq!(g.critters.len(), 2, "the design's two chicks");
    assert!(g.critters.iter().all(|c| c.kind == 0 && !c.grown()));
}

#[test]
fn chicks_grow_into_adults() {
    let mut g = Game::new_seeded(1);
    for day in 1..=3 {
        run(&mut g, DAY_FRAMES);
        assert_eq!(g.critters[0].age_days, day);
    }
    assert!(g.critters.iter().all(|c| c.grown()), "three days to adult");
}

#[test]
fn a_happy_adult_lays_an_egg() {
    let mut g = Game::new_seeded(1);
    g.critters[0].age_days = 3;
    g.critters[0].mood = 100;
    run(&mut g, DAY_FRAMES);
    assert!(
        g.ground_items.iter().any(|d| matches!(
            d.item,
            ItemKind::Egg | ItemKind::EggSilver | ItemKind::EggGold | ItemKind::EggPurple
        )),
        "a laid egg waits on the ground: {:?}",
        g.ground_items.iter().map(|d| d.item).collect::<Vec<_>>()
    );
    // mood sagged overnight but stayed above the lay line
    assert!(g.critters[0].mood >= npcs::LAY_MOOD);
}

#[test]
fn an_unhappy_adult_refuses_to_lay() {
    let mut g = Game::new_seeded(1);
    g.critters[0].age_days = 3;
    g.critters[0].mood = 0;
    run(&mut g, DAY_FRAMES);
    assert!(g.ground_items.is_empty(), "a sad hen lays nothing");
}

#[test]
fn petting_cheers_a_critter_once_a_day() {
    let mut g = Game::new_seeded(1);
    g.critters[0].age_days = 3;
    g.critters[0].mood = 10;
    pet_first_critter(&mut g);
    assert_eq!(g.critters[0].mood, 35, "petted +25");
    assert_eq!(g.critters[0].petted_day, g.day);
    // again the same day: no second cheer
    pet_first_critter(&mut g);
    assert_eq!(g.critters[0].mood, 35);
    assert!(g.event_log.iter().any(|l| l.contains("ear rubbed")));
}

#[test]
fn eggs_fly_into_the_bag_when_walked_over() {
    let mut g = Game::new_seeded(1);
    g.ground_items.push(ranch::GroundItem {
        x: g.player.x,
        y: g.player.y,
        item: ItemKind::Egg,
        loc: "farm",
    });
    run(&mut g, 2);
    assert!(g.ground_items.is_empty());
    assert!(g.player.bag.contains(&(ItemKind::Egg, 1)),
        "the egg is in the satchel: {:?}", g.player.bag);
}

#[test]
fn chopping_a_tree_yields_wood_until_it_regrows() {
    let mut g = Game::new_seeded(1);
    // find a tree and stand below it facing up
    let t = g
        .map
        .structures
        .iter()
        .find(|s| s.kind == StructKind::Tree)
        .map(|s| (s.x, s.y))
        .expect("the farm has trees");
    g.player.x = t.0 as f32 + 0.5;
    g.player.y = (t.1 + 1) as f32 + 0.5;
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
    assert!(g.player.bag.contains(&(ItemKind::Wood, 3)),
        "three wood per chop: {:?}", g.player.bag);
    // same day: the stump is spent
    g.command(Command::Interact);
    assert!(g.event_log.iter().any(|l| l.contains("regrowing")));
    assert_eq!(
        g.player.bag.iter().find(|s| s.0 == ItemKind::Wood).map(|s| s.1),
        Some(3)
    );
}

#[test]
fn the_coop_upgrade_costs_gold_and_wood_once() {
    let mut g = Game::new_seeded(1);
    // Coop at (6,12,7,5): stand south of it facing up at tile (9,16)
    g.player.x = 9.5;
    g.player.y = 17.5;
    g.player.facing = Dir::Up;
    g.player.bag = vec![(ItemKind::Wood, 500)];
    g.player.held = 0;
    g.gold = 1500;
    g.command(Command::Interact);
    assert!(g.coop_upgraded);
    assert_eq!(g.gold, 500);
    assert_eq!(g.player.bag[0], (ItemKind::Wood, 100));
    // once only
    g.command(Command::Interact);
    assert_eq!(g.gold, 500, "no double charge");
    assert!(g.event_log.iter().any(|l| l.contains("already upgraded")));
}

#[test]
fn the_coop_upgrade_refuses_when_poor() {
    let mut g = Game::new_seeded(1);
    g.player.x = 9.5;
    g.player.y = 17.5;
    g.player.facing = Dir::Up;
    g.gold = 100;
    g.command(Command::Interact);
    assert!(!g.coop_upgraded);
    assert!(g.event_log.iter().any(|l| l.contains("you're short")));
}
