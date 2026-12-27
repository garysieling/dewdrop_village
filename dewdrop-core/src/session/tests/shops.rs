//! Shops + the notice board: Haveir sells restocks, Rin sells the
//! double bed once, and posted requests pay gold on delivery.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Hop the player into the village by the south exit.
fn to_village(g: &mut Game) {
    g.player.x = 24.0;
    g.player.y = 32.5;
    g.command(Command::Walk(0.0, 1.0));
    run(g, 30);
    assert_eq!(g.loc, "village");
}

#[test]
fn haveir_sells_the_held_item_for_gold() {
    let mut g = Game::new_seeded(1);
    to_village(&mut g);
    // stand at the grocery door (shop at 12,8 8x5 -> door ~16,13)
    g.player.x = 16.5;
    g.player.y = 14.0;
    g.player.bag = vec![(ItemKind::Flower, 1)];
    g.player.held = 0;
    let gold0 = g.gold;
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0 - 10, "a flower costs 10g");
    assert_eq!(g.player.bag, vec![(ItemKind::Flower, 2)]);
    // too poor: refused
    g.gold = 2;
    g.command(Command::Buy);
    assert_eq!(g.player.bag[0].1, 2);
}

#[test]
fn haveir_stocks_seeds_but_not_eggs_or_wood() {
    let mut g = Game::new_seeded(1);
    to_village(&mut g);
    g.player.x = 16.5;
    g.player.y = 14.0;
    // eggs come from chickens, wood from the land - not his shelf
    g.player.bag = vec![(ItemKind::Egg, 1)];
    g.player.held = 0;
    g.command(Command::Buy);
    assert_eq!(g.player.bag, vec![(ItemKind::Egg, 1)]);
    // seeds are his stock, in the 10-70g band
    g.player.bag = vec![(ItemKind::ParsnipSeed, 1)];
    let gold0 = g.gold;
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0 - 15, "parsnip seeds cost 15g");
    assert_eq!(g.player.bag[0], (ItemKind::ParsnipSeed, 2));
}

#[test]
fn rin_sells_the_double_bed_once() {
    let mut g = Game::new_seeded(1);
    to_village(&mut g);
    // furniture store at 28,8 8x5 -> door ~32,13
    g.player.x = 32.5;
    g.player.y = 14.0;
    let gold0 = g.gold;
    g.command(Command::Buy);
    assert!(g.player.has_bed);
    assert_eq!(g.gold, gold0 - 500);
    // already owned: no double charge
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0 - 500);
    // on the farm there's nobody to sell it
    let mut g = Game::new_seeded(1);
    g.command(Command::Buy);
    assert!(!g.player.has_bed);
}

#[test]
fn the_notice_board_posts_requests() {
    let mut g = Game::new_seeded(1);
    to_village(&mut g);
    // board at 26,15 2x2 - stand west of it, face right
    g.player.x = 25.0;
    g.player.y = 16.0;
    g.player.facing = Dir::Right;
    g.command(Command::Interact);
    assert!(g.talk_log.iter().any(|l| l.contains("Olivia wants")),
        "no board lines: {:?}", g.talk_log);
}

#[test]
fn delivering_a_request_pays_gold() {
    let mut g = Game::new_seeded(1);
    to_village(&mut g);
    // Olivia (village id 4, index 0) wants a Doll - 60g
    g.player.bag = vec![(ItemKind::Doll, 1)];
    g.player.held = 0;
    g.player.x = g.npcs[0].x + 1.0;
    g.player.y = g.npcs[0].y;
    let gold0 = g.gold;
    g.command(Command::Give);
    assert_eq!(g.gold, gold0 + 60, "the request pays its reward");
    assert!(g.requests[0].done);
    assert!(g.event_log.iter().any(|l| l.contains("delivered Olivia")));
}
