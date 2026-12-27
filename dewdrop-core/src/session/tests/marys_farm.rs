//! Mary's Farm: the west gate off the player's farm, Ria + Raina's
//! cast, their hens, and the enterable house (home:mary).

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Step onto an exit tile and let `check_exit` swap worlds.
fn step_on_exit(g: &mut Game, x: f32, y: f32) {
    g.player.x = x;
    g.player.y = y;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    g.update();
}

#[test]
fn the_west_gate_walks_to_marys_farm() {
    let mut g = Game::new_seeded(1);
    assert_eq!(g.loc, "farm");
    step_on_exit(&mut g, 2.5, 18.5);
    assert_eq!(g.loc, "marys_farm", "west gate didn't open");
    // landed inside the east gate path
    assert!(g.player.x > 39.0, "arrived at x={}", g.player.x);
    let names: Vec<&str> = g.npcs.iter().map(|n| n.name).collect();
    assert!(names.contains(&"Ria") && names.contains(&"Raina"),
        "mary's cast missing: {:?}", names);
    // her hens are here too
    assert!(g.critters.iter().any(|c| c.kind == 0), "no hens");
}

#[test]
fn the_east_gate_walks_back_to_the_farm() {
    let mut g = Game::new_seeded(1);
    step_on_exit(&mut g, 2.5, 18.5);
    assert_eq!(g.loc, "marys_farm");
    step_on_exit(&mut g, 43.5, 18.5);
    assert_eq!(g.loc, "farm", "never came home");
    assert!(g.player.x < 6.0, "arrived at x={}", g.player.x);
    let names: Vec<&str> = g.npcs.iter().map(|n| n.name).collect();
    assert!(names.contains(&"Mary"), "farm cast missing: {:?}", names);
}

#[test]
fn the_new_roster_has_the_right_marriage_flags() {
    let g = Game::new_seeded(1);
    // Jerry joined the village cast
    let (_, village_npcs, _) = g.worlds.get("village").unwrap();
    let jerry = village_npcs.iter().find(|n| n.name == "Jerry")
        .expect("Jerry missing from the village");
    assert_eq!(jerry.id, 16);
    assert!(jerry.marriageable, "chars-more-2: Jerry can marry");
    // Ria can't, Raina can
    let (_, mary_npcs, _) = g.worlds.get("marys_farm").unwrap();
    let ria = mary_npcs.iter().find(|n| n.name == "Ria").unwrap();
    let raina = mary_npcs.iter().find(|n| n.name == "Raina").unwrap();
    assert_eq!(ria.id, 17);
    assert!(!ria.marriageable, "Ria can't marry");
    assert_eq!(raina.id, 18);
    assert!(raina.marriageable, "Raina can marry");
}

#[test]
fn marys_house_opens_with_a_3_star_invite() {
    let mut g = Game::new_seeded(1);
    step_on_exit(&mut g, 2.5, 18.5);
    assert_eq!(g.loc, "marys_farm");
    // locked first
    step_on_exit(&mut g, 21.5, 9.5);
    assert_eq!(g.loc, "marys_farm", "door opened uninvited");
    assert!(g.talk_log.iter().any(|l| l.contains("locked")));
    // warm up Ria, then the door opens onto home:mary
    for n in g.npcs.iter_mut() {
        if n.id == 17 {
            n.friendship = 300;
        }
    }
    step_on_exit(&mut g, 21.5, 9.5);
    assert_eq!(g.loc, "home:mary", "invite didn't open the door");
    // and the way back lands on the lane below the door - one more
    // frame proves it doesn't bounce straight back inside
    step_on_exit(&mut g, 5.5, 8.5);
    assert_eq!(g.loc, "marys_farm");
    g.update();
    assert_eq!(g.loc, "marys_farm", "back door re-triggered itself");
    assert!((g.player.x - 21.5).abs() < 1.0 && (g.player.y - 10.5).abs() < 1.0,
        "back door landed at {:?}", (g.player.x, g.player.y));
}

#[test]
fn the_gate_path_is_walkable_from_the_farm_side() {
    let mut g = Game::new_seeded(1);
    // walk the west path to the gate like a player would
    g.player.x = 6.5;
    g.player.y = 18.5;
    g.player.facing = Dir::Left;
    g.command(Command::Walk(-1.0, 0.0));
    run(&mut g, 240);
    g.command(Command::Walk(0.0, 0.0));
    assert_eq!(g.loc, "marys_farm", "walked the path but stayed: at {:?}",
        (g.player.x, g.player.y));
}
