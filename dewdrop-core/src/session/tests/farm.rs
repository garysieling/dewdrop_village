//! Farming: plant on the faced soil tile, grow nightly, harvest to gold.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Put the player south of soil tile (32,12) facing up at it.
fn facing_soil(g: &mut Game) {
    g.player.x = 34.0;
    g.player.y = 13.0;
    g.player.facing = Dir::Up; // faces tile (34, 12) - inside the first plot
}

#[test]
fn plant_grow_harvest() {
    let mut g = Game::new_seeded(1);
    facing_soil(&mut g);
    let g0 = g.gold;
    g.command(Command::Interact);
    assert_eq!(
        g.map.crops.get(&(34, 12)).map(|c| c.stage),
        Some(1),
        "a seedling is planted"
    );
    assert_eq!(g.event_log.len(), 1);
    // plant elsewhere too, grow: 2 midnights -> stage 3 (ripe)
    g.player.x = 33.0;
    g.command(Command::Interact);
    run(&mut g, DAY_FRAMES * 2);
    assert_eq!(g.map.crops.get(&(34, 12)).map(|c| c.stage), Some(3));
    // harvest the faced tile: crop gone, gold up, log grew
    g.player.x = 34.0;
    g.command(Command::Interact);
    assert!(!g.map.crops.contains_key(&(34, 12)));
    assert_eq!(g.gold, g0 + farm::CROP_PRICE);
    assert!(g.event_log.iter().any(|l| l.contains("harvested")));
    // the other crop is still ripening
    assert!(g.map.crops.contains_key(&(33, 12)));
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
fn day_roll_grows_crops() {
    let mut g = Game::new_seeded(1);
    facing_soil(&mut g);
    g.command(Command::Interact);
    run(&mut g, DAY_FRAMES);
    assert_eq!(
        g.map.crops.get(&(34, 12)).map(|c| c.stage),
        Some(2),
        "a midnight per stage"
    );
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
