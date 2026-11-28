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
fn walking_off_any_edge_jumps_to_the_next_world() {
    let mut g = Game::new_seeded(1);
    // east edge anywhere -> the Meadows, landing at the same height
    g.player.x = 44.0;
    g.player.y = 20.5;
    g.command(Command::Walk(1.0, 0.0));
    run(&mut g, 60);
    assert_eq!(g.loc, "meadows");
    assert!((g.player.y - 20.5).abs() < 1.0, "landed at y={}", g.player.y);

    // west edge -> back to the farm
    g.player.x = 3.0;
    g.player.y = 20.5;
    g.command(Command::Walk(-1.0, 0.0));
    run(&mut g, 60);
    assert_eq!(g.loc, "farm");

    // south edge off-path -> the village at the same x
    g.player.x = 10.0;
    g.player.y = 32.0;
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 60);
    assert_eq!(g.loc, "village");
    assert!((g.player.x - 10.0).abs() < 1.5, "landed at x={}", g.player.x);

    // north edge -> back to the farm
    g.player.x = 10.0;
    g.player.y = 2.0;
    g.command(Command::Walk(0.0, -1.0));
    run(&mut g, 60);
    assert_eq!(g.loc, "farm");

    // but the unfenced dead edges still hold: the farm's north row is wall
    g.player.x = 10.0;
    g.player.y = 4.0;
    g.command(Command::Walk(0.0, -1.0));
    run(&mut g, 120);
    assert_eq!(g.loc, "farm");
    assert!(g.player.y > 2.5, "walked through the north fence");
}

#[test]
fn the_pet_follows_you_across_worlds() {
    let mut g = Game::new_seeded(1);
    g.command(Command::Customize {
        name: "w".into(),
        look: Look { pet: 2, pet_kind: 1, ..Look::default() },
    });
    assert!(g.critters.iter().any(|c| c.kind == 2 && c.variant == 1),
        "the dog didn't spawn");

    // through the south edge - the dog comes along, the hens stay home
    g.player.x = 10.0;
    g.player.y = 32.0;
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 60);
    assert_eq!(g.loc, "village");
    assert!(g.critters.iter().any(|c| c.kind == 2), "the dog stayed behind");
    assert!(!g.critters.iter().any(|c| c.kind == 0), "the hens came along");

    // and it heels near the player rather than its old anchor
    let dog = g.critters.iter().find(|c| c.kind == 2).unwrap();
    let (dx, dy) = (dog.x - g.player.x, dog.y - g.player.y);
    assert!(dx * dx + dy * dy < 6.0 * 6.0, "the dog wandered off");
}

#[test]
fn house_doors_need_a_room_invite() {
    let mut g = Game::new_seeded(1);
    // into the village, then onto Olivia+Nora's doorstep (home:0)
    g.loc = "village";
    let (map, npcs, critters) = g.worlds.remove("village").unwrap();
    g.worlds.insert("farm", (std::mem::replace(&mut g.map, map),
        std::mem::replace(&mut g.npcs, npcs), std::mem::replace(&mut g.critters, critters)));
    g.player.x = 11.0;
    g.player.y = 26.5;
    g.update();
    assert_eq!(g.loc, "village", "walked in uninvited");
    assert!(g.talk_log.iter().any(|l| l.contains("locked")));

    // Olivia warms up to 3 stars -> her door opens, and she's inside
    let o = g.npcs.iter_mut().find(|n| n.id == 4).unwrap();
    o.friendship = 300;
    o.room_ok = true;
    g.update();
    assert_eq!(g.loc, "home:0");
    assert!(g.npcs.iter().any(|n| n.id == 4), "Olivia isn't home");
    assert!(g.npcs.iter().any(|n| n.id == 5), "Nora isn't home");

    // back outside - the sisters take their village spots again
    g.player.x = 5.5;
    g.player.y = 8.5;
    g.update();
    assert_eq!(g.loc, "village");
    assert!(g.npcs.iter().any(|n| n.id == 4), "Olivia didn't come back out");
    let o = g.npcs.iter().find(|n| n.id == 4).unwrap();
    assert!((o.ax - 11.0).abs() < 1.0, "Olivia's anchor is off: {}", o.ax);
}
