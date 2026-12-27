//! Villagers: spawn spots, the amble, talk -> friendship -> stars.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

fn beside(g: &mut Game, i: usize) {
    // stand the player one tile east of villager i
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
}

#[test]
fn villagers_spawn_on_walkable_tiles() {
    let g = Game::new_seeded(1);
    assert_eq!(g.npcs.len(), 4, "the starter cast");
    for n in &g.npcs {
        assert!(!g.map.blocked_point(n.x, n.y), "{} spawns inside a wall", n.name);
        assert!(g.map.ground(n.x as i32, n.y as i32) != Ground::Soil,
            "{} anchors on a crop plot", n.name);
    }
    // the design cast is on the map: the neighbor, the twins, a girl
    let names: Vec<&str> = g.npcs.iter().map(|n| n.name).collect();
    assert_eq!(names, ["Mary", "Marigold", "Cleo", "Lena"]);
}

#[test]
fn talk_earns_points_once_a_day() {
    let mut g = Game::new_seeded(1);
    beside(&mut g, 0);
    g.command(Command::Talk);
    assert_eq!(g.npcs[0].friendship, npcs::TALK_PTS);
    assert_eq!(g.talk_log.len(), 1);
    assert!(g.talk_log[0].contains("Mary:"), "log: {}", g.talk_log[0]);
    // same day: a line but no more points
    g.command(Command::Talk);
    assert_eq!(g.npcs[0].friendship, npcs::TALK_PTS);
    assert_eq!(g.talk_log.len(), 2);
    // tomorrow: points again - catch up to her first, she ambles
    run(&mut g, DAY_FRAMES);
    beside(&mut g, 0);
    g.command(Command::Talk);
    assert_eq!(g.npcs[0].friendship, npcs::TALK_PTS * 2);
}

#[test]
fn talk_reaches_only_the_nearest() {
    let mut g = Game::new_seeded(1);
    // stand far from everyone: nothing happens
    g.player.x = 24.0;
    g.player.y = 34.0;
    g.command(Command::Talk);
    assert!(g.talk_log.is_empty());
}

#[test]
fn talk_turns_both_to_face() {
    let mut g = Game::new_seeded(1);
    beside(&mut g, 0); // player east of Mary
    g.command(Command::Talk);
    assert_eq!(g.npcs[0].facing, Dir::Right);
    assert_eq!(g.player.facing, Dir::Left);
}

#[test]
fn stars_ride_the_meter() {
    let mut g = Game::new_seeded(1);
    g.npcs[0].friendship = 0;
    assert_eq!(g.npcs[0].stars(), 0);
    g.npcs[0].friendship = npcs::PTS_PER_STAR * 3;
    assert_eq!(g.npcs[0].stars(), 3); // the design's "enter their room" tier
    g.npcs[0].friendship = npcs::PTS_PER_STAR * 99;
    assert_eq!(g.npcs[0].stars(), 15); // capped at the marriage tier
}

#[test]
fn villagers_amble_deterministically() {
    let mut a = Game::new_seeded(7);
    let mut b = Game::new_seeded(7);
    run(&mut a, 1500);
    run(&mut b, 1500);
    for (na, nb) in a.npcs.iter().zip(&b.npcs) {
        assert_eq!((na.x, na.y), (nb.x, nb.y), "{} diverged", na.name);
    }
    // and somebody did stroll (4 villagers, ~1/240 odds, 1500 frames)
    assert!(a.npcs.iter().any(|n| n.x != n.ax || n.y != n.ay),
        "nobody ambled in 1500 frames");
    // but nobody ended up standing in the tilled plots
    for n in &a.npcs {
        assert!(a.map.ground(n.x as i32, n.y as i32) != Ground::Soil,
            "{} strolled into a crop plot", n.name);
        assert!(!a.map.blocked_point(n.x, n.y),
            "{} ended up inside a wall", n.name);
    }
}

#[test]
fn villagers_route_around_structures() {
    let g = Game::new_seeded(1);
    // the coop sits mid-farm: a stroll across it must route around,
    // never through - every waypoint stays on open ground
    let s = g
        .map
        .structures
        .iter()
        .find(|s| s.kind == StructKind::Coop)
        .expect("the farm has a coop");
    let cy = s.y as f32 + s.h as f32 / 2.0;
    let from = (s.x as f32 - 1.5, cy + 0.5);
    let to = ((s.x + s.w) as f32 + 1.5, cy + 0.5);
    let path = npcs::stroll_path(&g.map, from, to).expect("a route exists");
    assert!(!path.is_empty());
    for &(wx, wy) in &path {
        let (tx, ty) = (wx.floor() as i32, wy.floor() as i32);
        assert!(
            !g.map.blocked(tx, ty),
            "waypoint ({wx}, {wy}) cuts through a wall"
        );
    }
    // and a target inside the coop itself is unreachable
    assert!(npcs::stroll_path(&g.map, from, (s.x as f32 + 0.5, cy)).is_none());
}
