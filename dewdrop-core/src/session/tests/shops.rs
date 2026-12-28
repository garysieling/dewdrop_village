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

/// Put the player at Nora's cart on a booth day at 1pm.
fn at_booth(g: &mut Game, day: u64, hour: u64) {
    to_village(g);
    g.day = day;
    g.tick_of_day = hour * (DAY_FRAMES / 24);
    g.player.x = 37.5;
    g.player.y = 16.5;
}

#[test]
fn the_booth_only_opens_tue_thu_noon_to_six() {
    let mut g = Game::new_seeded(1);
    // Tuesday (day 2) at 1pm - open
    at_booth(&mut g, 2, 13);
    assert!(g.ui_model().booth_open);
    // Tuesday at 11am - not yet
    at_booth(&mut g, 2, 11);
    assert!(!g.ui_model().booth_open);
    // Wednesday - market day's off
    at_booth(&mut g, 3, 13);
    assert!(!g.ui_model().booth_open);
    // Thursday at 5pm - still open; 6pm - closed
    at_booth(&mut g, 4, 17);
    assert!(g.ui_model().booth_open);
    at_booth(&mut g, 4, 18);
    assert!(!g.ui_model().booth_open);
    // open hours but not in the village - the cart isn't here
    let mut g = Game::new_seeded(1);
    g.day = 2;
    g.tick_of_day = 13 * (DAY_FRAMES / 24);
    assert!(!g.ui_model().booth_open, "farm has no booth");
}

#[test]
fn nora_sells_the_days_exotics() {
    let mut g = Game::new_seeded(1);
    at_booth(&mut g, 2, 13); // day 2 rests the pearl: truffle + starfruit
    g.player.bag = vec![(ItemKind::Truffle, 1)];
    g.player.held = 0;
    let gold0 = g.gold;
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0 - shops::TRUFFLE_PRICE);
    assert_eq!(g.player.bag, vec![(ItemKind::Truffle, 2)]);
    // the resting exotic isn't for sale today
    g.player.bag = vec![(ItemKind::Pearl, 1)];
    g.command(Command::Buy);
    assert_eq!(g.player.bag, vec![(ItemKind::Pearl, 1)]);
    assert!(g.event_log.iter().any(|l| l.contains("Not today")));
}

#[test]
fn the_booth_trades_nothing_when_closed() {
    let mut g = Game::new_seeded(1);
    at_booth(&mut g, 3, 13); // Wednesday
    g.player.bag = vec![(ItemKind::Truffle, 1)];
    g.player.held = 0;
    let gold0 = g.gold;
    g.command(Command::Buy);
    g.command(Command::Sell);
    assert_eq!(g.gold, gold0, "no trade with an absent cart");
    assert_eq!(g.player.bag, vec![(ItemKind::Truffle, 1)]);
}

#[test]
fn haveir_buys_food_plants_seeds_and_eggs() {
    let mut g = Game::new_seeded(1);
    to_village(&mut g);
    g.player.x = 16.5;
    g.player.y = 14.0;
    // parsnips: 3 x 12g
    g.player.bag = vec![(ItemKind::Parsnip, 3)];
    g.player.held = 0;
    let gold0 = g.gold;
    g.command(Command::Sell);
    assert_eq!(g.gold, gold0 + 36);
    assert!(g.player.bag.is_empty(), "the whole stack sold");
    // seeds buy back too
    g.player.bag = vec![(ItemKind::FlowerSeed, 2)];
    g.command(Command::Sell);
    assert_eq!(g.gold, gold0 + 36 + 20);
    // but not lumber - that's the shipping box's job
    g.player.bag = vec![(ItemKind::Wood, 5)];
    g.command(Command::Sell);
    assert_eq!(g.gold, gold0 + 36 + 20);
    assert_eq!(g.player.bag, vec![(ItemKind::Wood, 5)]);
    assert!(g.event_log.iter().any(|l| l.contains("food, plants and seeds")));
}

#[test]
fn nora_buys_back_her_exotics() {
    let mut g = Game::new_seeded(1);
    at_booth(&mut g, 2, 13);
    g.player.bag = vec![(ItemKind::Truffle, 2)];
    g.player.held = 0;
    let gold0 = g.gold;
    g.command(Command::Sell);
    assert_eq!(g.gold, gold0 + shops::TRUFFLE_PRICE / 3 * 2);
    assert!(g.player.bag.is_empty());
    // a parsnip isn't booth stock - she doesn't want it
    g.player.bag = vec![(ItemKind::Parsnip, 1)];
    g.command(Command::Sell);
    assert_eq!(g.player.bag, vec![(ItemKind::Parsnip, 1)]);
    assert!(g.event_log.iter().any(|l| l.contains("wonders")));
}

#[test]
fn seed_prices_stay_in_the_10_to_70_band() {
    assert!((10..=70).contains(&shops::price(ItemKind::ParsnipSeed)));
    assert!((10..=70).contains(&shops::price(ItemKind::FlowerSeed)));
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

// ---- enterable stores (issue #55) ----

/// Walk through Haveir's door (village x15-16, y13) into his store.
fn into_haveir(g: &mut Game) {
    to_village(g);
    g.player.x = 15.5;
    g.player.y = 13.5;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    run(g, 2);
    assert_eq!(g.loc, "shop:haveir");
}

/// Walk through Rin's door (village x31-32, y13) into her store.
fn into_rin(g: &mut Game) {
    to_village(g);
    g.player.x = 31.5;
    g.player.y = 13.5;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    run(g, 2);
    assert_eq!(g.loc, "shop:rin");
}

#[test]
fn haveirs_store_sells_the_same_stock_inside() {
    let mut g = Game::new_seeded(1);
    into_haveir(&mut g);
    // stand at the counter (x4-7, y2) on its south side
    g.player.x = 6.5;
    g.player.y = 4.5;
    g.player.bag = vec![(ItemKind::Flower, 1)];
    g.player.held = 0;
    let gold0 = g.gold;
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0 - 10, "same price inside as out");
    assert_eq!(g.player.bag[0].1, 2);
    // the counter advertises the verb
    assert!(g
        .interact_hint()
        .is_some_and(|h| h.contains("B - BUY - S - SELL")));
}

#[test]
fn rins_store_sells_the_bed_inside() {
    let mut g = Game::new_seeded(1);
    into_rin(&mut g);
    g.player.x = 6.5;
    g.player.y = 4.5;
    let gold0 = g.gold;
    g.command(Command::Buy);
    assert!(g.player.has_bed, "Rin's counter sells the bed inside");
    assert_eq!(g.gold, gold0 - 500);
}

#[test]
fn the_store_door_walks_back_out() {
    let mut g = Game::new_seeded(1);
    into_haveir(&mut g);
    // the exit gap is the bottom-middle door tiles
    g.player.x = 5.5;
    g.player.y = 8.5;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    run(&mut g, 2);
    assert_eq!(g.loc, "village", "stepped back out the door");
    // and lands south of the door, not on it
    assert!(g.player.y > 13.0);
}
