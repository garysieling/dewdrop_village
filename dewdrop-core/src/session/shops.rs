//! Shops and the notice board: the design's "earn money" economy wired
//! to commands. Haveir sells gift items by kind (flowers are his whole
//! pitch for courting), Rin sells the double bed marriage needs, and
//! the plaza board posts villager requests that pay gold on delivery.
//!
//! `Command::Buy` at a storefront buys one of the held item kind;
//! `Command::Interact` on the board posts the open requests.

use super::map::StructKind;
use super::npcs::ItemKind;
use super::Game;

/// Haveir's prices per item kind - his shelf and the seed stock
/// (answers-money-shops.jpg: seeds run ~10-70g). Goods you can't buy
/// anywhere (eggs come from chickens, wood/rocks come from the land)
/// price at 0 - `sold_by_haveir` keeps them off his shelf.
pub fn price(k: ItemKind) -> u32 {
    match k {
        ItemKind::Soda => 6,
        ItemKind::Food => 8,
        ItemKind::Flower => 10,
        ItemKind::Fish => 10,
        ItemKind::Tea => 12,
        ItemKind::Art => 15,
        ItemKind::Book => 15,
        ItemKind::Doll => 20,
        ItemKind::Weapon => 50,
        ItemKind::Trash => 1,
        ItemKind::Ring => RING_PRICE,
        ItemKind::ParsnipSeed => 15,
        ItemKind::FlowerSeed => 25,
        ItemKind::Parsnip => 8,
        ItemKind::Egg | ItemKind::EggSilver | ItemKind::EggGold | ItemKind::EggPurple => 0,
        ItemKind::Wood | ItemKind::Rock | ItemKind::Branch => 0,
        // booth-only luxuries - `booth_goods` is the real stock list
        ItemKind::Truffle => TRUFFLE_PRICE,
        ItemKind::Pearl => PEARL_PRICE,
        ItemKind::Starfruit => STARFRUIT_PRICE,
    }
}

/// What the shipping box pays per item overnight (answers-selling.jpg
/// + answers-money-shops.jpg bands: flowers ~5g, eggs 20/50/~75/125,
/// rocks and branches "very little"). #22 owns the real sell tables and
/// direct shop selling - this is the farm box's price list.
pub fn sell_price(k: ItemKind) -> u32 {
    match k {
        ItemKind::Soda => 3,
        ItemKind::Food => 4,
        ItemKind::Flower => 5,
        ItemKind::Fish => 5,
        ItemKind::Tea => 6,
        ItemKind::Art => 8,
        ItemKind::Book => 8,
        ItemKind::Doll => 10,
        ItemKind::Weapon => 25,
        ItemKind::Trash => 1,
        ItemKind::Ring => 0, // the proposal keepsake never sells
        ItemKind::ParsnipSeed => 6,
        ItemKind::FlowerSeed => 10,
        ItemKind::Parsnip => 12,
        ItemKind::Egg => 20,
        ItemKind::EggSilver => 50,
        ItemKind::EggGold => 75,
        ItemKind::EggPurple => 125,
        ItemKind::Wood => 2,
        ItemKind::Rock => 2,
        ItemKind::Branch => 1,
        // the booth buys its own exotics back at a third of stock
        ItemKind::Truffle => TRUFFLE_PRICE / 3,
        ItemKind::Pearl => PEARL_PRICE / 3,
        ItemKind::Starfruit => STARFRUIT_PRICE / 3,
    }
}

/// Can the shipping box take this? Everything except the mermaid ring.
pub fn sellable(k: ItemKind) -> bool {
    k != ItemKind::Ring
}

/// Merge `count` of `item` into a (item, count) list - the shipping
/// manifest and the seed-box stash share the shape.
pub fn merge_stack(list: &mut Vec<(ItemKind, u16)>, item: ItemKind, count: u16) {
    if let Some(s) = list.iter_mut().find(|s| s.0 == item) {
        s.1 += count;
    } else {
        list.push((item, count));
    }
}

/// Midnight: the shipping box sells its manifest and the morning log
/// reports the earnings (answers-selling.jpg: "shows earnings the next
/// morning").
pub fn settle_shipments(game: &mut Game) {
    if game.shipments.is_empty() {
        return;
    }
    let mut total = 0u32;
    for &(item, count) in &game.shipments {
        total += sell_price(item) * count as u32;
    }
    game.shipments.clear();
    game.gold += total;
    game.event_log.push(format!(
        "day {} - the shipping box earned {}g overnight",
        game.day,
        total
    ));
}

/// Does Haveir stock this kind? Seeds and groceries yes; eggs come
/// from chickens, wood/rocks from the land, the ring only from Yara -
/// #22 owns the real stock lists and sell prices.
pub fn sold_by_haveir(k: ItemKind) -> bool {
    matches!(
        k,
        ItemKind::Soda
            | ItemKind::Food
            | ItemKind::Flower
            | ItemKind::Fish
            | ItemKind::Tea
            | ItemKind::Art
            | ItemKind::Book
            | ItemKind::Doll
            | ItemKind::Weapon
            | ItemKind::Trash
            | ItemKind::ParsnipSeed
            | ItemKind::FlowerSeed
            | ItemKind::Parsnip
    )
}

/// Yara's mermaid ring - the proposal item (marriage.jpg). Only she
/// sells it, only in the rain.
pub const RING_PRICE: u32 = 1000;
/// Rin's double bed - the marriage requirement (marriage.jpg).
pub const BED_PRICE: u32 = 500;
/// How close the player must stand to a storefront, tiles.
pub const SHOP_REACH: f32 = 2.8;

// --- Nora's booth store (answers-money-shops.jpg) -------------------
// "Appears Tuesday and Thursday, noon-6pm; sells random exotic things
// from a cart pulled by a pink cow." Day 1 is a Monday (the pages don't
// anchor a weekday - this is the sim's choice), the year wraps every
// 7 days, and a game hour is `DAY_FRAMES / 24` ticks.

/// Nora's exotics and their prices - the design gives no numbers, so
/// these sit above Haveir's groceries but below the ring.
pub const TRUFFLE_PRICE: u32 = 120;
pub const STARFRUIT_PRICE: u32 = 90;
pub const PEARL_PRICE: u32 = 300;

/// The cart's footprint on the village plaza (x, y, w, h) - a virtual
/// structure: walkable ground until it rolls into town.
pub const BOOTH_RECT: (i32, i32, i32, i32) = (36, 14, 3, 2);

/// Day-of-week for `day`: 0 = Monday .. 6 = Sunday.
pub fn weekday(day: u64) -> u8 {
    ((day - 1) % 7) as u8
}

/// The game's hour 0-23 from the day clock.
pub fn hour(tick_of_day: u64) -> u8 {
    (tick_of_day / (super::DAY_FRAMES / 24)) as u8
}

/// Is the booth on its rounds today? Tuesday or Thursday.
pub fn booth_day(day: u64) -> bool {
    matches!(weekday(day), 1 | 3)
}

/// Is the cart in town right now? Tuesday/Thursday, noon through 6pm.
pub fn booth_open(game: &Game) -> bool {
    booth_day(game.day) && (12..18).contains(&hour(game.tick_of_day))
}

/// Is the booth actually here - open hours AND we're in the village?
pub fn booth_here(game: &Game) -> bool {
    game.loc == "village" && booth_open(game)
}

/// The two exotics on the cart today - "random" per the pages, so the
/// stock rotates deterministically by day (one of the three rests).
pub fn booth_goods(day: u64) -> [(ItemKind, u32); 2] {
    const ALL: [(ItemKind, u32); 3] = [
        (ItemKind::Truffle, TRUFFLE_PRICE),
        (ItemKind::Starfruit, STARFRUIT_PRICE),
        (ItemKind::Pearl, PEARL_PRICE),
    ];
    let rest = (day % 3) as usize;
    let mut out = [(ItemKind::Truffle, 0); 2];
    let mut n = 0;
    for (idx, (k, p)) in ALL.iter().enumerate() {
        if idx != rest {
            out[n] = (*k, *p);
            n += 1;
        }
    }
    out
}

/// Does Haveir buy this back? His counter takes food, plants and
/// seeds (answers-selling.jpg) - including the eggs his customers'
/// chickens lay. Woods/rocks/branches and oddities stay with the box.
pub fn haveir_buys(k: ItemKind) -> bool {
    matches!(
        k,
        ItemKind::Food
            | ItemKind::Soda
            | ItemKind::Fish
            | ItemKind::Tea
            | ItemKind::Parsnip
            | ItemKind::Flower
            | ItemKind::ParsnipSeed
            | ItemKind::FlowerSeed
            | ItemKind::Egg
            | ItemKind::EggSilver
            | ItemKind::EggGold
            | ItemKind::EggPurple
    )
}

/// Is the player close enough to Nora's cart to trade?
pub(crate) fn near_booth(game: &Game) -> bool {
    if !booth_here(game) {
        return false;
    }
    let (px, py) = (game.player.x, game.player.y);
    let (x, y, w, h) = BOOTH_RECT;
    // distance to the cart's rectangle - the counter faces south
    let cx = px.clamp(x as f32, (x + w) as f32);
    let cy = py.clamp(y as f32, (y + h) as f32);
    (px - cx).hypot(py - cy) <= SHOP_REACH
}

/// `Command::Sell`: hand the held stack to the nearest shop that
/// wants it - Haveir's groceries counter or Nora's booth. Pays the
/// shipping-box price per item (answers-selling.jpg).
pub fn sell(game: &mut Game) {
    let Some(&(item, count)) = game.player.bag.get(game.player.held) else {
        game.event_log.push(format!(
            "day {} - hold what you want to sell (Q cycles).",
            game.day
        ));
        return;
    };
    if item == ItemKind::Ring || !sellable(item) {
        game.event_log.push(format!(
            "day {} - {} isn't for sale.",
            game.day,
            item.name()
        ));
        return;
    }
    // Nora's cart buys back its own exotics - nothing else
    if near_booth(game) {
        if !matches!(item, ItemKind::Truffle | ItemKind::Pearl | ItemKind::Starfruit) {
            game.event_log.push(format!(
                "day {} - Nora: {}? My cart only deals in wonders.",
                game.day, item.name()
            ));
            return;
        }
        let total = sell_price(item) * count as u32;
        take_held_stack(game);
        game.gold += total;
        game.event_log.push(format!(
            "day {} - Nora: sold {} x{} for {}g!",
            game.day, item.name(), count, total
        ));
        return;
    }
    match shop_at(game) {
        Some(StructKind::Shop) if haveir_buys(item) => {
            let total = sell_price(item) * count as u32;
            take_held_stack(game);
            game.gold += total;
            game.event_log.push(format!(
                "day {} - Haveir: sold {} x{} for {}g",
                game.day, item.name(), count, total
            ));
        }
        Some(StructKind::Shop) => {
            game.event_log.push(format!(
                "day {} - Haveir: {}? I only buy food, plants and seeds.",
                game.day, item.name()
            ));
        }
        _ => {
            game.event_log.push(format!(
                "day {} - no shop here will buy {} - use the shipping box.",
                game.day, item.name()
            ));
        }
    }
}

/// Remove the whole held stack (selling hands over everything held).
fn take_held_stack(game: &mut Game) {
    let held = game.player.held;
    if held < game.player.bag.len() {
        game.player.bag.remove(held);
    }
    if game.player.held >= game.player.bag.len() {
        game.player.held = game.player.bag.len().saturating_sub(1);
    }
}

/// A villager's posted request on the board: bring them an item for a
/// gold reward (the Ideas page's "board with requests").
pub struct Request {
    pub npc: &'static str,
    pub item: ItemKind,
    pub reward: u32,
    pub done: bool,
}

/// The board's postings - fixed from the sheets so tests can rely on
/// them (request generation lands later).
pub fn requests() -> Vec<Request> {
    vec![
        Request { npc: "Olivia", item: ItemKind::Doll, reward: 60, done: false },
        Request { npc: "Josh", item: ItemKind::Soda, reward: 30, done: false },
        Request { npc: "Austin", item: ItemKind::Weapon, reward: 80, done: false },
        Request { npc: "Carlee", item: ItemKind::Tea, reward: 25, done: false },
        Request { npc: "Nina", item: ItemKind::Book, reward: 35, done: false },
    ]
}

/// The nearest storefront the player could be shopping at: the door
/// tile is the structure's bottom-center. Inside a `shop:*` world the
/// counter stands in for the facade it sells - Haveir's stocks food
/// and seeds, Rin's the bed (#55). The street counters keep working
/// too, so shopping works inside or out.
pub(crate) fn shop_at(game: &Game) -> Option<StructKind> {
    let (px, py) = (game.player.x, game.player.y);
    game.map
        .structures
        .iter()
        .filter(|s| {
            matches!(
                s.kind,
                StructKind::Shop | StructKind::Furniture | StructKind::Counter
            )
        })
        .map(|s| {
            let dx = (s.x + s.w / 2) as f32 + 0.5 - px;
            let dy = (s.y + s.h) as f32 - py;
            (s.kind, dx * dx + dy * dy)
        })
        .filter(|(_, d)| *d <= SHOP_REACH * SHOP_REACH)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(k, _)| match k {
            StructKind::Counter if game.loc == "shop:rin" => StructKind::Furniture,
            StructKind::Counter => StructKind::Shop,
            k => k,
        })
}

/// `Command::Buy`: at Haveir's, one of the held item kind goes into the
/// bag for its price; at Rin's, the double bed (once); at Nora's open
/// booth, one of the day's exotics.
pub fn buy(game: &mut Game) {
    if near_booth(game) {
        return booth_buy(game);
    }
    match shop_at(game) {
        Some(StructKind::Furniture) => {
            if game.player.has_bed {
                game.event_log
                    .push(format!("day {} - Rin: that bed's already yours!", game.day));
            } else if game.gold < BED_PRICE {
                game.event_log.push(format!(
                    "day {} - Rin: the double bed is {}g - come back richer.",
                    game.day, BED_PRICE
                ));
            } else {
                game.gold -= BED_PRICE;
                game.player.has_bed = true;
                game.event_log.push(format!(
                    "day {} - bought Rin's double bed (-{}g)",
                    game.day, BED_PRICE
                ));
            }
        }
        Some(StructKind::Shop) => {
            let Some(&(item, _)) = game.player.bag.get(game.player.held) else {
                game.event_log.push(format!(
                    "day {} - Haveir: hold what you want more of (Q cycles).",
                    game.day
                ));
                return;
            };
            if item == ItemKind::Ring {
                game.event_log.push(format!(
                    "day {} - Haveir: a mermaid ring? Only Yara at the beach \
                     sells those - and only in the rain.",
                    game.day
                ));
                return;
            }
            if !sold_by_haveir(item) {
                game.event_log.push(format!(
                    "day {} - Haveir: {}? I don't stock that.",
                    game.day,
                    item.name()
                ));
                return;
            }
            let cost = price(item);
            if game.gold < cost {
                game.event_log.push(format!(
                    "day {} - Haveir: that's {}g - you're short.",
                    game.day, cost
                ));
                return;
            }
            game.gold -= cost;
            if let Some(slot) = game.player.bag.iter_mut().find(|s| s.0 == item) {
                slot.1 += 1;
            } else {
                game.player.bag.push((item, 1));
            }
            game.event_log.push(format!(
                "day {} - bought {} (-{}g)",
                game.day,
                item.name(),
                cost
            ));
        }
        _ => {
            // no storefront - maybe it's Yara's bush on the rainy beach
            let (px, py) = (game.player.x, game.player.y);
            let near_yara = game
                .npcs
                .iter()
                .any(|n| n.rain_only && n.active(game.weather)
                    && (n.x - px).hypot(n.y - py) <= SHOP_REACH);
            if !near_yara {
                return;
            }
            if game.gold < RING_PRICE {
                game.talk_log.push(format!(
                    "day {} - Yara: the mermaid ring is {}g, dear - come back richer.",
                    game.day, RING_PRICE
                ));
                return;
            }
            game.gold -= RING_PRICE;
            if let Some(slot) = game.player.bag.iter_mut().find(|s| s.0 == ItemKind::Ring) {
                slot.1 += 1;
            } else {
                game.player.bag.push((ItemKind::Ring, 1));
            }
            game.event_log.push(format!(
                "day {} - bought the mermaid ring from Yara (-{}g)",
                game.day, RING_PRICE
            ));
        }
    }
}

/// Nora's cart: buy one of today's exotics - the held stack must be a
/// kind she's actually stocking.
fn booth_buy(game: &mut Game) {
    let Some(&(item, _)) = game.player.bag.get(game.player.held) else {
        game.event_log.push(format!(
            "day {} - Nora: welcome! Hold what you fancy (Q cycles).",
            game.day
        ));
        return;
    };
    let Some(&(_, cost)) = booth_goods(game.day)
        .iter()
        .find(|(k, _)| *k == item)
    else {
        game.event_log.push(format!(
            "day {} - Nora: {}? Not today - come back on market day.",
            game.day, item.name()
        ));
        return;
    };
    if game.gold < cost {
        game.event_log.push(format!(
            "day {} - Nora: that's {}g, dear - you're short.",
            game.day, cost
        ));
        return;
    }
    game.gold -= cost;
    merge_stack(&mut game.player.bag, item, 1);
    game.event_log.push(format!(
        "day {} - Nora sold you {} (-{}g)",
        game.day, item.name(), cost
    ));
}

/// `Interact` on the notice board reads the open requests aloud.
pub fn read_board(game: &mut Game) {
    let open: Vec<String> = game
        .requests
        .iter()
        .filter(|r| !r.done)
        .map(|r| format!("{} wants {} - {}g", r.npc, r.item.name(), r.reward))
        .collect();
    if open.is_empty() {
        game.talk_log
            .push(format!("day {} - the board: nothing posted today.", game.day));
    } else {
        for line in open {
            game.talk_log
                .push(format!("day {} - board: {}", game.day, line));
        }
    }
}

/// After a gift lands: if it matches an open request for that villager,
/// it pays its reward (the request completes either way the reaction
/// goes - you brought the thing).
pub fn check_request(game: &mut Game, npc_name: &'static str, item: ItemKind) {
    let Some(r) = game
        .requests
        .iter_mut()
        .find(|r| !r.done && r.npc == npc_name && r.item == item)
    else {
        return;
    };
    r.done = true;
    let reward = r.reward;
    game.gold += reward;
    game.event_log.push(format!(
        "day {} - delivered {}'s request (+{}g)",
        game.day, npc_name, reward
    ));
}
