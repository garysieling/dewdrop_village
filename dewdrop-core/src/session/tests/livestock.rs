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
fn chopping_a_tree_yields_wood_and_it_quietly_returns() {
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
    // the tree is GONE - no stump, no "still regrowing" nag
    assert!(!g.map.structures.iter().any(|s| s.x == t.0 && s.y == t.1),
        "the tree should be gone until it respawns");
    let wood = g.player.bag.iter().find(|s| s.0 == ItemKind::Wood).map(|s| s.1);
    g.command(Command::Interact);
    assert_eq!(
        g.player.bag.iter().find(|s| s.0 == ItemKind::Wood).map(|s| s.1),
        wood,
        "a bare tile yields nothing"
    );
    // a few midnights later it silently grows back
    for _ in 0..(ranch::REGROW_DAYS + 1) {
        run(&mut g, DAY_FRAMES);
    }
    assert!(g.map.structures.iter().any(|s| s.x == t.0 && s.y == t.1),
        "the tree should have respawned by now");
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

// ---- Mary's duck pen (issue #44) ----

/// Walk through the west gate onto Mary's Farm.
fn to_marys_farm(g: &mut Game) {
    g.player.x = 2.5;
    g.player.y = 18.5;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    g.update();
    assert_eq!(g.loc, "marys_farm");
}

/// Stand south of the duck pen (27,19,4,3) facing up into it.
fn face_duck_pen(g: &mut Game) {
    g.player.x = 29.5;
    g.player.y = 22.5;
    g.player.facing = Dir::Up;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
}

#[test]
fn a_rich_player_can_adopt_a_duck() {
    let mut g = Game::new_seeded(1);
    to_marys_farm(&mut g);
    g.gold = 2000;
    face_duck_pen(&mut g);
    let before = g.critters.len();
    g.command(Command::Interact);
    assert_eq!(g.gold, 500, "1500g adoption price");
    assert!(g.flags.contains("mary_duck"));
    assert_eq!(g.critters.len(), before + 1);
    let duck = g.critters.last().unwrap();
    assert_eq!(duck.kind, 5, "a duck, not a hen");
    assert!(!duck.grown(), "it starts as a duckling");
    assert!(g.event_log.iter().any(|l| l.contains("duckling")));
}

#[test]
fn the_duck_adoption_refuses_when_poor() {
    let mut g = Game::new_seeded(1);
    to_marys_farm(&mut g);
    g.gold = 1000;
    face_duck_pen(&mut g);
    let before = g.critters.len();
    g.command(Command::Interact);
    assert_eq!(g.gold, 1000);
    assert!(!g.flags.contains("mary_duck"));
    assert_eq!(g.critters.len(), before);
    assert!(g.event_log.iter().any(|l| l.contains("1500g")));
}

#[test]
fn the_duck_adoption_is_once() {
    let mut g = Game::new_seeded(1);
    to_marys_farm(&mut g);
    g.gold = 5000;
    face_duck_pen(&mut g);
    g.command(Command::Interact);
    let n = g.critters.len();
    g.gold = 5000;
    g.command(Command::Interact);
    assert_eq!(g.critters.len(), n, "no second duck");
    assert!(g.event_log.iter().any(|l| l.contains("already settled")));
}

#[test]
fn marys_shed_does_not_run_the_coop_upgrade() {
    let mut g = Game::new_seeded(1);
    to_marys_farm(&mut g);
    g.gold = 5000;
    g.player.bag = vec![(ItemKind::Wood, 999)];
    g.player.held = 0;
    // the wood shed (Coop sprite) at (34,4,6,4): stand south facing up
    g.player.x = 36.5;
    g.player.y = 8.5;
    g.player.facing = Dir::Up;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    g.command(Command::Interact);
    assert!(!g.coop_upgraded, "Mary's shed is not Bia's coop");
}

#[test]
fn a_grown_duck_lays_an_egg_on_marys_farm() {
    let mut g = Game::new_seeded(1);
    to_marys_farm(&mut g);
    g.gold = 2000;
    face_duck_pen(&mut g);
    g.command(Command::Interact);
    let duck = g.critters.last_mut().unwrap();
    duck.age_days = 3;
    duck.mood = 100;
    run(&mut g, DAY_FRAMES);
    // the duck may wander over the player overnight - a drop on their
    // head gets collected straight into the bag
    let is_egg = |i: &ItemKind| {
        matches!(i, ItemKind::Egg | ItemKind::EggSilver
            | ItemKind::EggGold | ItemKind::EggPurple)
    };
    assert!(
        g.ground_items.iter().any(|d| d.loc == "marys_farm" && is_egg(&d.item))
            || g.player.bag.iter().any(|(i, _)| is_egg(i)),
        "the duck laid on Mary's Farm: {:?} / bag {:?}",
        g.ground_items.iter().map(|d| (d.loc, d.item)).collect::<Vec<_>>(),
        g.player.bag
    );
}
