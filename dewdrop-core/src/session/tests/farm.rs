//! Farming: plant the held seed on faced soil, water daily or the
//! crop dies at midnight, harvest to the bag, ship overnight for gold.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Put the player south of soil tile (34,12) facing up at it, holding
/// parsnip seeds.
fn facing_soil(g: &mut Game) {
    g.player.bag = vec![(ItemKind::ParsnipSeed, 9)];
    g.player.held = 0;
    g.player.x = 34.0;
    g.player.y = 13.0;
    g.player.facing = Dir::Up; // faces tile (34, 12) - inside the first plot
}

/// Water every crop directly - for tests that aren't about watering.
fn water_all(g: &mut Game) {
    for c in g.map.crops.values_mut() {
        c.watered = true;
    }
}

#[test]
fn plant_water_grow_harvest() {
    let mut g = Game::new_seeded(1);
    facing_soil(&mut g);
    g.command(Command::Interact);
    let c = g.map.crops.get(&(34, 12)).expect("a seedling is planted");
    assert_eq!(c.stage, 1);
    assert_eq!(c.kind, CropKind::Parsnip);
    assert!(!c.watered);
    assert_eq!(g.player.bag[0], (ItemKind::ParsnipSeed, 8), "planting eats a seed");
    assert_eq!(g.event_log.len(), 1);
    // plant elsewhere too, then two watered midnights -> stage 3 (ripe)
    g.player.x = 33.0;
    g.command(Command::Interact);
    for _ in 0..2 {
        water_all(&mut g);
        run(&mut g, DAY_FRAMES);
    }
    assert_eq!(g.map.crops.get(&(34, 12)).map(|c| c.stage), Some(3));
    // harvest the faced tile: crop gone, a parsnip in the bag, no gold
    let gold0 = g.gold;
    facing_soil(&mut g);
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
    assert!(!g.map.crops.contains_key(&(34, 12)));
    assert!(g.player.bag.contains(&(ItemKind::Parsnip, 1)),
        "harvest goes to the bag: {:?}", g.player.bag);
    assert_eq!(g.gold, gold0, "harvest no longer pays gold directly");
    assert!(g.event_log.iter().any(|l| l.contains("harvested")));
    // the other crop is still on the plot
    assert!(g.map.crops.contains_key(&(33, 12)));
}

#[test]
fn unwatered_crop_dies_at_midnight() {
    let mut g = Game::new_seeded(1);
    facing_soil(&mut g);
    g.command(Command::Interact);
    assert!(g.map.crops.contains_key(&(34, 12)));
    run(&mut g, DAY_FRAMES);
    assert!(!g.map.crops.contains_key(&(34, 12)), "thirsty crop withered");
    assert!(g.event_log.iter().any(|l| l.contains("withered")));
}

#[test]
fn watered_crop_grows_and_dries() {
    let mut g = Game::new_seeded(1);
    facing_soil(&mut g);
    g.command(Command::Interact);
    // face the crop and water it through Interact: stand north of the
    // crop tile (34,12), facing down at it
    g.player.x = 34.0;
    g.player.y = 11.0;
    g.player.facing = Dir::Down; // faces (34,12)
    g.command(Command::Interact);
    assert!(g.map.crops.get(&(34, 12)).unwrap().watered, "the can reached it");
    // watering an already-watered crop is a no-op
    g.command(Command::Interact);
    assert!(g.event_log.iter().any(|l| l.contains("already watered")));
    run(&mut g, DAY_FRAMES);
    let c = g.map.crops.get(&(34, 12)).expect("watered crop lived");
    assert_eq!(c.stage, 2);
    assert!(!c.watered, "water resets for the next day");
}

#[test]
fn interact_hint_names_the_verb() {
    let mut g = Game::new_seeded(1);
    // faced soil + a held seed -> the plant verb
    g.player.bag = vec![(ItemKind::ParsnipSeed, 3)];
    g.player.held = 0;
    g.player.x = 34.0;
    g.player.y = 13.0;
    g.player.facing = Dir::Up;
    let h = g.interact_hint().expect("a hint over soil");
    assert!(h.contains("PLANT"), "hint: {h}");
    g.command(Command::Interact);
    // now it's a seedling -> water
    let h = g.interact_hint().expect("still a hint");
    assert!(h.contains("WATER"), "hint: {h}");
    // beside a villager -> talk, with the real key
    g.player.x = g.npcs[0].x + 1.0;
    g.player.y = g.npcs[0].y;
    let h = g.interact_hint().expect("a hint beside a villager");
    assert!(h.contains("TALK TO MARY"), "hint: {h}");
    // open grass, nothing held, no pet -> no hint
    g.player.x = 5.0;
    g.player.y = 30.0;
    g.player.facing = Dir::Down;
    g.player.bag.clear();
    assert!(g.interact_hint().is_none());
}

#[test]
fn interact_needs_a_held_seed() {
    let mut g = Game::new_seeded(1);
    g.player.bag = vec![(ItemKind::Flower, 2)]; // not a seed
    g.player.held = 0;
    // stand north of the plot facing down at empty soil (34,12)
    g.player.x = 34.0;
    g.player.y = 11.0;
    g.player.facing = Dir::Down;
    g.command(Command::Interact);
    assert!(g.map.crops.is_empty());
    assert!(g.event_log.iter().any(|l| l.contains("isn't a seed")));
}

#[test]
fn seed_box_stashes_and_returns_seeds() {
    let mut g = Game::new_seeded(1);
    // SeedBox at (30,9): stand south of it facing up. The Food slot
    // stays behind so the second interact is "empty-handed" (a held
    // seed would deposit instead of withdrawing).
    g.player.bag = vec![
        (ItemKind::ParsnipSeed, 5),
        (ItemKind::Food, 1),
        (ItemKind::FlowerSeed, 2),
    ];
    g.player.held = 0;
    g.player.x = 30.0;
    g.player.y = 10.0;
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
    assert!(!g.player.bag.iter().any(|s| s.0 == ItemKind::ParsnipSeed),
        "the held seed stack went into the box");
    assert_eq!(g.player.seed_box, vec![(ItemKind::ParsnipSeed, 5)]);
    // empty-handed (holding the snack): everything comes back
    g.command(Command::Interact);
    assert!(g.player.bag.contains(&(ItemKind::ParsnipSeed, 5)),
        "the stash came back: {:?}", g.player.bag);
    assert!(g.player.seed_box.is_empty());
}

#[test]
fn shipping_box_pays_out_overnight() {
    let mut g = Game::new_seeded(1);
    // ShipBox at (33,9): stand south of it facing up
    g.player.bag = vec![(ItemKind::Parsnip, 3), (ItemKind::Flower, 2)];
    g.player.held = 0; // 3 parsnips @12g = 36g
    g.player.x = 33.0;
    g.player.y = 10.0;
    g.player.facing = Dir::Up;
    let gold0 = g.gold;
    g.command(Command::Interact);
    assert_eq!(g.player.bag, vec![(ItemKind::Flower, 2)],
        "only the held stack shipped: {:?}", g.player.bag);
    assert_eq!(g.shipments, vec![(ItemKind::Parsnip, 3)]);
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.gold, gold0 + 36, "the box sold overnight");
    assert!(g.shipments.is_empty());
    assert!(g.event_log.iter().any(|l| l.contains("shipping box earned")));
}

#[test]
fn shipping_box_refuses_unsellable() {
    let mut g = Game::new_seeded(1);
    g.player.bag = vec![(ItemKind::Ring, 1)];
    g.player.held = 0;
    g.player.x = 33.0;
    g.player.y = 10.0;
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
    assert_eq!(g.player.bag.len(), 1, "the ring stays");
    assert!(g.event_log.iter().any(|l| l.contains("isn't sellable")));
}

#[test]
fn interact_ignores_non_soil() {
    let mut g = Game::new_seeded(1);
    g.player.x = 24.0;
    g.player.y = 11.0;
    g.player.facing = Dir::Down; // faces the door path - not soil
    g.command(Command::Interact);
    assert!(g.map.crops.is_empty());
    assert!(g.event_log.is_empty());
}

#[test]
fn faced_tile_uses_facing() {
    let mut g = Game::new_seeded(1);
    g.player.x = 10.0;
    g.player.y = 10.0;
    g.player.facing = Dir::Left;
    assert_eq!(g.faced_tile(), (9, 10));
    g.player.facing = Dir::Down;
    assert_eq!(g.faced_tile(), (10, 11));
}

#[test]
fn starter_bag_and_crop_view_carry_the_new_model() {
    let mut g = Game::new_seeded(1);
    // the farmer's gift: five parsnip seeds
    assert!(g.player.bag.contains(&(ItemKind::ParsnipSeed, 5)));
    facing_soil(&mut g);
    g.command(Command::Interact);
    let m = g.ui_model();
    let c = m
        .crops
        .iter()
        .find(|c| c.x == 34 && c.y == 12)
        .expect("the planted crop is in the view");
    assert_eq!(c.kind, CropKind::Parsnip);
    assert!(!c.watered);
    assert_eq!(c.stage, 1);
}

#[test]
fn starting_gold_is_the_designs_2000() {
    let g = Game::new_seeded(1);
    assert_eq!(g.gold, 2000);
    assert_eq!(g.ui_model().gold, 2000);
}

// ---- interiors & sleep (issue #54) ----

/// Walk through the farmhouse door into home:farm.
fn into_home(g: &mut Game) {
    g.player.x = 24.5;
    g.player.y = 9.5; // the door tile
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    run(g, 2);
    assert_eq!(g.loc, "home:farm");
}

#[test]
fn the_house_has_decor_but_no_rocks_or_bushes() {
    let mut g = Game::new_seeded(1);
    into_home(&mut g);
    let kinds: Vec<StructKind> = g.map.structures.iter().map(|s| s.kind).collect();
    assert!(kinds.contains(&StructKind::Decor), "decor missing: {kinds:?}");
    assert!(kinds.contains(&StructKind::Bed), "the bed is missing");
    assert!(!kinds.contains(&StructKind::Rock), "a rock in the house");
    assert!(!kinds.contains(&StructKind::Bush), "a bush in the house");
}

#[test]
fn sleeping_in_bed_skips_to_morning() {
    let mut g = Game::new_seeded(1);
    into_home(&mut g);
    // stand below the bed (x8-10, y4-5) facing up into it
    g.player.x = 9.5;
    g.player.y = 6.5;
    g.player.facing = Dir::Up;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    g.player.energy = 10;
    let day = g.day;
    g.command(Command::Interact);
    assert_eq!(g.day, day + 1, "sleep should skip a day");
    assert_eq!(g.player.energy, MAX_ENERGY, "sleep refills");
    assert!(g.tick_of_day < DAY_FRAMES / 2, "woke in the morning");
    assert!(g.event_log.iter().any(|l| l.contains("slept until morning")));
}

#[test]
fn the_bed_hint_names_the_verb() {
    let mut g = Game::new_seeded(1);
    into_home(&mut g);
    g.player.x = 9.5;
    g.player.y = 6.5;
    g.player.facing = Dir::Up;
    assert_eq!(
        g.interact_hint().as_deref(),
        Some("F - SLEEP UNTIL MORNING")
    );
}
