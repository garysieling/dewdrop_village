//! The first-day quest and Bia's barn: meet every villager (the
//! Wizard and rain-only Yara excepted), ignore it and her letter
//! arrives, either way the marked plot builds for gold + wood + rocks
//! and stores items.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Stand south of the mailbox (17,10) facing up and interact.
fn read_mailbox(g: &mut Game) {
    g.player.x = 17.5;
    g.player.y = 11.5;
    g.player.facing = Dir::Up;
    g.command(Command::Interact);
}

/// Stand south of the barn plot's north edge and face up into it.
fn at_barn_plot(g: &mut Game) {
    g.player.x = 37.5;
    g.player.y = 23.5;
    g.player.facing = Dir::Up;
}

#[test]
fn the_quest_counts_every_villager_but_wizard_and_yara() {
    let mut g = Game::new_seeded(1);
    // the excluded two don't count
    quest::note_talk(&mut g, 15);
    quest::note_talk(&mut g, 14);
    assert!(!g.quest_talked.contains(&15));
    assert!(!g.quest_talked.contains(&14));
    // everyone else does - ids 0 through 13
    for id in 0..=13u8 {
        quest::note_talk(&mut g, id);
    }
    assert!(g.quest_done, "meeting the whole cast completes it");
    run(&mut g, 2); // the "bia_offer" story beat lands it
    assert!(g.barn_offer, "Bia's offer lands on completion");
    assert!(!g.barn_letter, "no letter needed - she called it in");
}

#[test]
fn ignoring_the_quest_brings_bias_letter() {
    let mut g = Game::new_seeded(1);
    // talk to a couple villagers but not everyone
    quest::note_talk(&mut g, 0);
    quest::note_talk(&mut g, 7);
    run(&mut g, DAY_FRAMES); // day 1 -> 2
    assert!(g.barn_letter, "the mailbox letter arrives");
    // the letter is an Auto beat - it lands without pausing for a pick
    assert!(g.pending_choice.is_none());
    assert!(g.event_log.iter().any(|l| l.contains("letter arrived")));
    assert!(!g.barn_offer, "the offer waits for the letter to be read");
    read_mailbox(&mut g);
    g.update(); // the "bia_offer" story beat lands it
    assert!(g.barn_offer);
    assert!(!g.barn_letter);
    assert!(g.talk_log.iter().any(|l| l.contains("letter from Bia")));
}

#[test]
fn doing_the_quest_means_no_letter() {
    let mut g = Game::new_seeded(1);
    for id in 0..=13u8 {
        quest::note_talk(&mut g, id);
    }
    run(&mut g, DAY_FRAMES);
    assert!(!g.barn_letter, "the quest was done - nothing to apologize for");
}

#[test]
fn the_barn_plot_is_inert_until_the_offer() {
    let mut g = Game::new_seeded(1);
    at_barn_plot(&mut g);
    g.command(Command::Interact);
    assert!(!g.barn_built, "no offer, no barn");
    assert!(g.map.structures.iter().all(|s| s.kind != StructKind::Barn));
}

#[test]
fn the_barn_builds_once_for_gold_wood_and_rocks() {
    let mut g = Game::new_seeded(1);
    g.barn_offer = true;
    g.gold = 600;
    g.player.bag = vec![(ItemKind::Wood, 250), (ItemKind::Rock, 150)];
    g.player.held = 0;
    at_barn_plot(&mut g);
    g.command(Command::Interact);
    assert!(g.barn_built);
    assert_eq!(g.gold, 100);
    // resources consumed across the stacks
    let wood = g.player.bag.iter().find(|s| s.0 == ItemKind::Wood).map(|s| s.1).unwrap_or(0);
    let rock = g.player.bag.iter().find(|s| s.0 == ItemKind::Rock).map(|s| s.1).unwrap_or(0);
    assert_eq!(wood, 50);
    assert_eq!(rock, 50);
    assert!(g.map.structures.iter().any(|s| s.kind == StructKind::Barn));
    // once only
    g.command(Command::Interact);
    assert_eq!(g.gold, 100, "no double charge");
}

#[test]
fn the_barn_refuses_when_poor() {
    let mut g = Game::new_seeded(1);
    g.barn_offer = true;
    g.gold = 100;
    at_barn_plot(&mut g);
    g.command(Command::Interact);
    assert!(!g.barn_built);
    assert!(g.event_log.iter().any(|l| l.contains("you're short")));
}

#[test]
fn the_barn_stores_and_releases_items() {
    let mut g = Game::new_seeded(1);
    g.barn_offer = true;
    g.gold = 1000;
    g.player.bag = vec![(ItemKind::Wood, 200), (ItemKind::Rock, 100)];
    g.player.held = 0;
    at_barn_plot(&mut g);
    g.command(Command::Interact); // build
    assert!(g.barn_built);
    // stand at the barn's south edge and face up into it
    let barn = g.map.structures.iter().find(|s| s.kind == StructKind::Barn).unwrap();
    let (bx, by, bw, _) = (barn.x, barn.y, barn.w, barn.h);
    g.player.x = bx as f32 + bw as f32 / 2.0;
    g.player.y = (by + 3) as f32 + 0.5; // one tile south of the barn's south row
    g.player.facing = Dir::Up;
    // hold a parsnip stack and deposit it
    g.player.bag = vec![(ItemKind::Parsnip, 4)];
    g.player.held = 0;
    g.command(Command::Interact);
    assert!(g.player.bag.is_empty());
    assert_eq!(g.barn_storage, vec![(ItemKind::Parsnip, 4)]);
    // empty-handed: everything comes back
    g.command(Command::Interact);
    assert!(g.barn_storage.is_empty());
    assert!(g.player.bag.contains(&(ItemKind::Parsnip, 4)));
}
