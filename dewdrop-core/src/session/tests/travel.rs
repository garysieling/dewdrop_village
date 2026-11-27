//! The village map: the south gate walks through to the village, the
//! farm (crops and all) waits unchanged on the way back, and the east
//! gate still holds the Meadows shut.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

#[test]
fn the_south_gate_opens_into_the_village() {
    let mut g = Game::new_seeded(1);
    assert_eq!(g.loc, "farm");
    g.command(Command::MoveTo(24.0, 33.5));
    run(&mut g, 900);
    assert_eq!(g.loc, "village", "never crossed: at {:?}", (g.player.x, g.player.y));
    // landed just inside the village's north path
    assert!(g.player.y < 4.0, "arrived at y={}", g.player.y);
    // the village cast is here - not the farm's four
    let names: Vec<&str> = g.npcs.iter().map(|n| n.name).collect();
    assert!(names.contains(&"Haveir") && names.contains(&"Vivian"),
        "village cast missing: {:?}", names);
    assert!(!names.contains(&"Mary"));
}

#[test]
fn walking_back_north_returns_to_the_farm() {
    let mut g = Game::new_seeded(1);
    // plant a crop first - it must survive the round trip
    g.player.x = 32.0;
    g.player.y = 11.5;
    g.player.facing = Dir::Down;
    g.command(Command::Interact);
    assert_eq!(g.map.crops.len(), 1);
    // to the village and back
    g.command(Command::MoveTo(24.0, 33.5));
    run(&mut g, 900);
    assert_eq!(g.loc, "village");
    g.command(Command::MoveTo(23.5, 0.5));
    run(&mut g, 900);
    assert_eq!(g.loc, "farm", "never came home: at {:?}", (g.player.x, g.player.y));
    assert_eq!(g.map.crops.len(), 1, "the planted crop vanished");
    assert!(g.player.y > 28.0, "arrived back at y={}", g.player.y);
    let names: Vec<&str> = g.npcs.iter().map(|n| n.name).collect();
    assert!(names.contains(&"Mary"), "farm cast missing on return");
}

#[test]
fn the_map_edge_still_holds() {
    let mut g = Game::new_seeded(1);
    // the meadows opened the east path, but the top of the map is wall
    g.command(Command::MoveTo(45.5, 4.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "farm");
    assert!(g.player.x < 45.5, "walked through the north-east fence");
}
