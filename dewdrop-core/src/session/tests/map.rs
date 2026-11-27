//! Map layout: the Map 1 farm must match the designer's sketch.

use crate::session::*;

#[test]
fn farm_layout_matches_the_sketch() {
    let g = Game::new_seeded(1);
    // the house, 9x6 near the top
    assert!(g
        .map
        .structures
        .iter()
        .any(|s| s.kind == StructKind::House && s.w == 9 && s.h == 6));
    // the chicken coop
    assert!(g.map.structures.iter().any(|s| s.kind == StructKind::Coop));
    // the well, pet bowl and seed crate all exist
    for k in [StructKind::Well, StructKind::PetBowl, StructKind::SeedBox] {
        assert!(g.map.structures.iter().any(|s| s.kind == k), "missing {:?}", k);
    }
    // three 4x4 tilled plots on the right side
    let soil = g.map.grounds.iter().filter(|g| **g == Ground::Soil).count();
    assert_eq!(soil, 3 * 4 * 4);
    // both named exits from the sketch
    let labels: Vec<&str> = g.map.exits.iter().map(|e| e.label).collect();
    assert!(labels.contains(&"to the village"));
    assert!(labels.contains(&"to the Meadows"));
}

#[test]
fn structures_are_solid() {
    let g = Game::new_seeded(1);
    let house = g
        .map
        .structures
        .iter()
        .find(|s| s.kind == StructKind::House)
        .unwrap();
    assert!(g.map.blocked(house.x, house.y));
    assert!(g.map.blocked(house.x + 4, house.y + 3));
    assert!(!g.map.blocked(24, 10)); // the spawn doorstep is open
    // the map edge always blocks
    assert!(g.map.blocked(-1, 0));
    assert!(g.map.blocked(0, -1));
    assert!(g.map.blocked(g.map.w, 0));
}

#[test]
fn spawn_is_walkable() {
    let g = Game::new_seeded(1);
    assert!(!g.map.blocked_point(g.player.x, g.player.y));
}

#[test]
fn seeds_vary_scatter_but_not_layout() {
    let a = Game::new_seeded(1);
    let b = Game::new_seeded(2);
    let authored = |g: &Game| {
        g.map
            .structures
            .iter()
            .filter(|s| matches!(s.kind, StructKind::House | StructKind::Coop | StructKind::Well))
            .map(|s| (s.x, s.y, s.w, s.h))
            .collect::<Vec<_>>()
    };
    assert_eq!(authored(&a), authored(&b), "the sketch must not depend on the seed");
    // but the trees/rocks scatter should differ between seeds
    let scatter = |g: &Game| {
        g.map
            .structures
            .iter()
            .filter(|s| matches!(s.kind, StructKind::Tree | StructKind::Rock | StructKind::Bush))
            .map(|s| (s.kind, s.x, s.y))
            .collect::<Vec<_>>()
    };
    assert_ne!(scatter(&a), scatter(&b));
}
