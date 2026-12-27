//! Gifts: the held item -> character-sheet tastes -> friendship points,
//! canon's 2-per-week cap. Item categories and taste tables are in
//! `session/npcs.rs` from the designer's sheets (design/npcs.md).

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

fn beside(g: &mut Game, i: usize) {
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
}

/// Make `item` the only thing in the bag, held.
fn hold(g: &mut Game, item: ItemKind, count: u16) {
    g.player.bag = vec![(item, count)];
    g.player.held = 0;
}

#[test]
fn loved_gift_pays_canon_points() {
    let mut g = Game::new_seeded(1);
    hold(&mut g, ItemKind::Weapon, 2);
    beside(&mut g, 1); // Marigold loves swords
    g.command(Command::Give);
    assert_eq!(g.npcs[1].friendship, 80, "canon loved-gift points");
    assert_eq!(g.player.bag, vec![(ItemKind::Weapon, 1)], "one consumed");
    assert!(g.talk_log[0].contains("Marigold:"), "log: {}", g.talk_log[0]);
    // and she turns to face the giver
    assert_eq!(g.npcs[1].facing, Dir::Right);
    assert_eq!(g.player.facing, Dir::Left);
}

#[test]
fn hated_gift_costs_points() {
    let mut g = Game::new_seeded(1);
    g.npcs[0].friendship = 100;
    hold(&mut g, ItemKind::Trash, 1);
    beside(&mut g, 0); // Mary hates trash
    g.command(Command::Give);
    assert_eq!(g.npcs[0].friendship, 60, "hated is -40");
    // and the meter can't go below zero
    g.player.bag = vec![(ItemKind::Trash, 1)];
    g.player.held = 0;
    g.npcs[0].friendship = 10;
    g.npcs[0].gifts_used = 0;
    g.command(Command::Give);
    assert_eq!(g.npcs[0].friendship, 0);
}

#[test]
fn liked_and_neutral_gifts() {
    let mut g = Game::new_seeded(1);
    // Cleo likes a flower (+45)
    hold(&mut g, ItemKind::Flower, 1);
    beside(&mut g, 2);
    g.command(Command::Give);
    assert_eq!(g.npcs[2].friendship, 45);
    // a book is neutral to Mary (+20)
    hold(&mut g, ItemKind::Book, 1);
    beside(&mut g, 0);
    g.command(Command::Give);
    assert_eq!(g.npcs[0].friendship, 20);
    // disliked: Lena + soda (-20)
    g.npcs[3].friendship = 50;
    hold(&mut g, ItemKind::Soda, 1);
    beside(&mut g, 3);
    g.command(Command::Give);
    assert_eq!(g.npcs[3].friendship, 30);
}

#[test]
fn two_gifts_a_week_per_villager() {
    let mut g = Game::new_seeded(1);
    hold(&mut g, ItemKind::Flower, 3);
    beside(&mut g, 3); // Lena loves flowers
    g.command(Command::Give);
    g.command(Command::Give);
    assert_eq!(g.npcs[3].friendship, 160);
    assert_eq!(g.player.bag[0].1, 1);
    // the third is politely declined - no points, nothing consumed
    g.command(Command::Give);
    assert_eq!(g.npcs[3].friendship, 160);
    assert_eq!(g.player.bag[0].1, 1, "declined gifts aren't consumed");
    assert!(g.talk_log[2].contains("can't take another"), "log: {}", g.talk_log[2]);
}

#[test]
fn gift_cap_resets_next_week() {
    let mut g = Game::new_seeded(1);
    hold(&mut g, ItemKind::Flower, 3);
    beside(&mut g, 3);
    g.command(Command::Give);
    g.command(Command::Give);
    g.command(Command::Give); // declined
    // a week passes
    run(&mut g, DAY_FRAMES * 7);
    beside(&mut g, 3);
    g.command(Command::Give);
    assert_eq!(g.npcs[3].friendship, 240, "160 + 80 in the new week");
}

#[test]
fn cycling_the_bag_and_empty_hands() {
    let mut g = Game::new_seeded(1);
    g.player.bag = vec![
        (ItemKind::Flower, 1),
        (ItemKind::Trash, 2),
        (ItemKind::Food, 1),
    ];
    g.player.held = 0;
    g.command(Command::CycleItem);
    assert_eq!(g.player.held, 1);
    g.command(Command::CycleItem);
    g.command(Command::CycleItem);
    assert_eq!(g.player.held, 0, "wraps around");
    // empty bag: give is a harmless noop
    g.player.bag.clear();
    beside(&mut g, 0);
    g.command(Command::Give);
    assert_eq!(g.npcs[0].friendship, 0);
    // and nobody nearby: no line, no change
    g.player.bag = vec![(ItemKind::Flower, 1)];
    g.player.held = 0;
    g.player.x = 24.0;
    g.player.y = 34.0;
    g.command(Command::Give);
    assert_eq!(g.player.bag[0].1, 1);
}
