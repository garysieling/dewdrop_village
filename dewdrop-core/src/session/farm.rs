//! Farming: the design's money loop ("earn money selling goods",
//! ideas.jpg) on the Map 1 tilled plots. `Command::Interact` works the
//! tile the player faces:
//!
//! - empty soil + a held seed -> plants that crop (consumes the seed)
//! - a growing crop -> waters it (unwatered crops die at midnight)
//! - a ripe crop -> harvests one item into the bag
//! - the shipping crate -> sends the held sellable stack out overnight
//! - the seed crate -> stashes / withdraws the held seed stack
//!
//! Farm work costs `WORK_COST` energy; crops grow one stage a day at
//! midnight and ripe crops wait for harvest without water.

use super::map::{Crop, CropKind, StructKind};
use super::npcs::ItemKind;
use super::{Game, Ground};

/// Growth stages: seed -> sprout -> grown -> ripe (harvestable).
pub const MAX_STAGE: u8 = 3;
/// Farm work costs this much energy - the design's energy rule ("a
/// kiss from a spouse gives energy" implies work spends it).
pub const WORK_COST: u8 = 4;

/// Which crop a seed packet grows into (answers-farming-chickens.jpg:
/// the plots accept any seeds - flowers and parsnips so far).
pub fn seed_to_crop(k: ItemKind) -> Option<CropKind> {
    match k {
        ItemKind::ParsnipSeed => Some(CropKind::Parsnip),
        ItemKind::FlowerSeed => Some(CropKind::Flower),
        _ => None,
    }
}

/// What a ripe crop harvests into the bag.
pub fn crop_to_item(k: CropKind) -> ItemKind {
    match k {
        CropKind::Parsnip => ItemKind::Parsnip,
        CropKind::Flower => ItemKind::Flower,
    }
}

/// Add `count` of `item` to the satchel, merging into an existing slot.
fn bag_add(bag: &mut Vec<(ItemKind, u16)>, item: ItemKind, count: u16) {
    if let Some(s) = bag.iter_mut().find(|s| s.0 == item) {
        s.1 += count;
    } else {
        bag.push((item, count));
    }
}

/// Remove the held slot entirely and fix `held` (same pattern as
/// `npcs::give` when a stack runs out).
fn take_held(game: &mut Game) -> Option<(ItemKind, u16)> {
    let held = game.player.held;
    let slot = game.player.bag.get(held).copied()?;
    game.player.bag.remove(held);
    if game.player.held >= game.player.bag.len() {
        game.player.held = game.player.bag.len().saturating_sub(1);
    }
    Some(slot)
}

/// Does the faced tile land inside this structure's footprint?
fn faced_struct(game: &Game, t: (i32, i32), kind: StructKind) -> bool {
    game.map
        .structures
        .iter()
        .any(|s| s.kind == kind
            && t.0 >= s.x && t.0 < s.x + s.w && t.1 >= s.y && t.1 < s.y + s.h)
}

impl Game {
    /// The tile the player faces (the Stardew use-tile): their tile plus
    /// one step in the facing direction.
    pub fn faced_tile(&self) -> (i32, i32) {
        let (dx, dy) = match self.player.facing {
            super::Dir::Up => (0, -1),
            super::Dir::Down => (0, 1),
            super::Dir::Left => (-1, 0),
            super::Dir::Right => (1, 0),
        };
        (self.player.x.floor() as i32 + dx, self.player.y.floor() as i32 + dy)
    }

    /// What `Interact` would do on the faced tile, plus who `Talk`
    /// would greet - the HUD hint that makes every verb discoverable.
    /// Mirrors `interact`'s dispatch order; returns None when there's
    /// nothing to do here.
    pub fn interact_hint(&self) -> Option<String> {
        if self.pending_choice.is_some() || self.paused {
            return None;
        }
        let mut parts: Vec<String> = Vec::new();
        // talk first - it's the verb with no world footprint
        let (px, py) = (self.player.x, self.player.y);
        if let Some(n) = self
            .npcs
            .iter()
            .filter(|n| {
                (n.x - px).hypot(n.y - py) <= super::npcs::TALK_REACH
                    && n.active(self.weather)
            })
            .min_by(|a, b| {
                (a.x - px)
                    .hypot(a.y - py)
                    .partial_cmp(&(b.x - px).hypot(b.y - py))
                    .unwrap()
            })
        {
            parts.push(format!("T - TALK TO {}", n.name.to_uppercase()));
            if self.player.bag.get(self.player.held).is_some() {
                parts.push(format!("G - GIVE TO {}", n.name.to_uppercase()));
            }
        }
        let t = self.faced_tile();
        let kind = self
            .map
            .structures
            .iter()
            .find(|s| {
                t.0 >= s.x && t.0 < s.x + s.w && t.1 >= s.y && t.1 < s.y + s.h
            })
            .map(|s| s.kind);
        let f = match kind {
            Some(StructKind::NoticeBoard) => Some("F - READ THE BOARD".to_string()),
            Some(StructKind::ShipBox) => Some("F - SHIP HELD ITEMS".to_string()),
            Some(StructKind::SeedBox) => Some("F - SEED BOX".to_string()),
            Some(StructKind::Mailbox) => Some("F - CHECK THE MAIL".to_string()),
            Some(StructKind::Barn) => Some("F - BARN STORAGE".to_string()),
            Some(StructKind::Bed) => Some("F - SLEEP UNTIL MORNING".to_string()),
            Some(StructKind::Coop) if self.loc == "farm" => Some(if self.coop_upgraded {
                "F - THE COOP".to_string()
            } else {
                format!(
                    "F - UPGRADE COOP ({}g + {} wood)",
                    super::ranch::COOP_UPGRADE_GOLD, super::ranch::COOP_UPGRADE_WOOD
                )
            }),
            Some(StructKind::DuckPen) => Some(if self.flags.contains(super::ranch::DUCK_FLAG) {
                "F - YOUR DUCK".to_string()
            } else {
                format!("F - ADOPT A DUCK ({}g)", super::ranch::DUCK_ADOPT_GOLD)
            }),
            Some(StructKind::PetBowl) => {
                let fed = self.critters.iter().any(|c| {
                    super::npcs::is_pet(c.kind) && !c.stray && c.fed_day == self.day
                });
                Some(if fed {
                    "F - BOWL ALREADY FULL".to_string()
                } else {
                    "F - FILL THE PET BOWL".to_string()
                })
            }
            Some(StructKind::Tree) => Some("F - CHOP THE TREE".to_string()),
            Some(StructKind::Rock) => Some("F - MINE THE ROCK".to_string()),
            Some(StructKind::Bush) => Some("F - GATHER BRANCHES".to_string()),
            _ => None,
        };
        if let Some(f) = f {
            parts.push(f);
        } else {
            // no structure: the barn plot, a stray/pet, or a crop tile
            let (bx, by, bw, bh) = super::quest::BARN_PLOT;
            if self.barn_offer && !self.barn_built
                && t.0 >= bx && t.0 < bx + bw && t.1 >= by && t.1 < by + bh
            {
                parts.push("F - BUILD THE BARN".to_string());
            } else if self.map.ground(t.0, t.1) == Ground::Soil {
                match self.map.crops.get(&t) {
                    Some(c) if c.stage >= MAX_STAGE => {
                        parts.push("F - HARVEST".to_string());
                    }
                    Some(c) if !c.watered => {
                        parts.push("F - WATER".to_string());
                    }
                    Some(_) => {}
                    None => {
                        if let Some(&(item, _)) =
                            self.player.bag.get(self.player.held)
                        {
                            if let Some(crop) = seed_to_crop(item) {
                                let name = match crop {
                                    CropKind::Parsnip => "PARSNIP",
                                    CropKind::Flower => "FLOWER",
                                };
                                parts.push(format!("F - PLANT {}", name));
                            }
                        }
                    }
                }
            } else {
                // open ground: a stray wants help, else a pet wants ears
                let near_stray = self
                    .critters
                    .iter()
                    .any(|c| c.stray && (c.x - px).hypot(c.y - py) <= super::ranch::PET_REACH);
                if near_stray {
                    parts.push("F - HELP THE STRAY".to_string());
                } else {
                    let near_pet = self.critters.iter().any(|c| {
                        super::npcs::is_livestock(c.kind)
                            || (super::npcs::is_pet(c.kind) && !c.stray)
                    } && (c.x - px).hypot(c.y - py) <= super::ranch::PET_REACH);
                    if near_pet {
                        parts.push("F - PET".to_string());
                    }
                    let near_horse = self.critters.iter().any(|c| {
                        c.kind == super::ranch::HORSE_KIND && !c.stray
                    } && (c.x - px).hypot(c.y - py) <= super::ranch::RIDE_REACH);
                    if near_horse {
                        parts.push(if self.player.mounted {
                            "R - SLIDE OFF".to_string()
                        } else {
                            "R - RIDE".to_string()
                        });
                    }
                }
            }
        }
        // shops trade by proximity, not facing - advertise the counter
        if super::shops::near_booth(self) {
            parts.push("B - BUY - S - SELL".to_string());
        } else {
            match super::shops::shop_at(self) {
                Some(StructKind::Shop) => parts.push("B - BUY - S - SELL".to_string()),
                Some(StructKind::Furniture) if !self.player.has_bed => parts.push(format!(
                    "B - BUY THE BED ({}g)",
                    super::shops::BED_PRICE
                )),
                _ => {}
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("    "))
        }
    }

    /// Work the faced tile - see the module docs for the dispatch.
    pub(crate) fn interact(&mut self) {
        let t = self.faced_tile();
        // the plaza notice board reads out its open requests
        if faced_struct(self, t, StructKind::NoticeBoard) {
            super::shops::read_board(self);
            return;
        }
        if faced_struct(self, t, StructKind::ShipBox) {
            self.ship_held();
            return;
        }
        if faced_struct(self, t, StructKind::SeedBox) {
            self.seed_box_swap();
            return;
        }
        if faced_struct(self, t, StructKind::Mailbox) {
            super::quest::mailbox(self);
            return;
        }
        if faced_struct(self, t, StructKind::Barn) {
            super::quest::barn_store(self);
            return;
        }
        // the marked barn plot builds once Bia's offer is live
        if super::quest::barn_site(self, t) {
            return;
        }
        // a bed skips to tomorrow morning - Stardew-style
        if faced_struct(self, t, StructKind::Bed) {
            self.sleep();
            return;
        }
        // gatherables and the coop upgrade live next door in ranch
        if super::ranch::interact_structure(self, t) {
            return;
        }
        if self.map.ground(t.0, t.1) != Ground::Soil {
            // nothing to work underfoot - a stray wants naming, else pets
            if !super::ranch::try_stray(self) {
                super::ranch::try_pet(self);
            }
            return;
        }
        match self.map.crops.get(&t) {
            Some(c) if c.stage >= MAX_STAGE => self.harvest(t),
            Some(c) if !c.watered => self.water(t),
            Some(_) => {
                self.event_log.push(format!(
                    "day {} - that crop is already watered",
                    self.day
                ));
            }
            None => self.plant(t),
        }
    }

    /// Too tired to work the field.
    fn too_tired(&mut self) -> bool {
        if self.player.energy >= WORK_COST {
            return false;
        }
        self.event_log
            .push(format!("day {} - too tired to work the field", self.day));
        true
    }

    /// Empty soil + a held seed packet -> plant it.
    fn plant(&mut self, t: (i32, i32)) {
        let Some(&(item, _)) = self.player.bag.get(self.player.held) else {
            self.event_log.push(format!(
                "day {} - nothing to plant - hold a seed packet (Q cycles)",
                self.day
            ));
            return;
        };
        let Some(kind) = seed_to_crop(item) else {
            self.event_log.push(format!(
                "day {} - {} isn't a seed - hold a seed packet to plant",
                self.day,
                item.name()
            ));
            return;
        };
        if self.too_tired() {
            return;
        }
        self.player.energy -= WORK_COST;
        // consume one seed from the held stack
        let held = self.player.held;
        self.player.bag[held].1 -= 1;
        if self.player.bag[held].1 == 0 {
            self.player.bag.remove(held);
            if self.player.held >= self.player.bag.len() {
                self.player.held = self.player.bag.len().saturating_sub(1);
            }
        }
        self.map.crops.insert(
            t,
            Crop { kind, stage: 1, watered: false },
        );
        self.event_log.push(format!(
            "day {} - planted {}",
            self.day,
            crop_to_item(kind).name()
        ));
    }

    /// A growing crop -> water it (the daily chore; unwatered dies).
    fn water(&mut self, t: (i32, i32)) {
        if self.too_tired() {
            return;
        }
        self.player.energy -= WORK_COST;
        if let Some(c) = self.map.crops.get_mut(&t) {
            c.watered = true;
        }
        self.event_log
            .push(format!("day {} - watered the crop", self.day));
    }

    /// A ripe crop -> one item into the bag.
    fn harvest(&mut self, t: (i32, i32)) {
        if self.too_tired() {
            return;
        }
        self.player.energy -= WORK_COST;
        if let Some(c) = self.map.crops.remove(&t) {
            let item = crop_to_item(c.kind);
            bag_add(&mut self.player.bag, item, 1);
            self.event_log.push(format!(
                "day {} - harvested {}",
                self.day,
                item.name()
            ));
        }
    }

    /// The shipping crate: the held stack goes out tonight and sells
    /// overnight for `sell_price` (answers-selling.jpg).
    fn ship_held(&mut self) {
        let Some(&(item, count)) = self.player.bag.get(self.player.held) else {
            self.event_log
                .push(format!("day {} - nothing to ship - hold something sellable", self.day));
            return;
        };
        if !super::shops::sellable(item) {
            self.event_log.push(format!(
                "day {} - {} isn't sellable - the box wants goods",
                self.day,
                item.name()
            ));
            return;
        }
        let total = super::shops::sell_price(item) * count as u32;
        take_held(self);
        super::shops::merge_stack(&mut self.shipments, item, count);
        self.event_log.push(format!(
            "day {} - put {} in the shipping box (~{}g tonight)",
            self.day,
            item.name(),
            total
        ));
    }

    /// The "supply seed" crate: a free stash. Hold a seed stack to
    /// deposit it; interact empty-handed to take the stash back.
    fn seed_box_swap(&mut self) {
        let held_is_seed = self
            .player
            .bag
            .get(self.player.held)
            .map(|&(item, _)| seed_to_crop(item).is_some())
            .unwrap_or(false);
        if held_is_seed {
            let Some((item, count)) = take_held(self) else { return };
            super::shops::merge_stack(&mut self.player.seed_box, item, count);
            self.event_log.push(format!(
                "day {} - stashed {} in the seed box",
                self.day,
                item.name()
            ));
            return;
        }
        if self.player.seed_box.is_empty() {
            self.event_log.push(format!(
                "day {} - the seed box is empty - leave seeds here to stash them",
                self.day
            ));
            return;
        }
        let stash = std::mem::take(&mut self.player.seed_box);
        for (item, count) in stash {
            bag_add(&mut self.player.bag, item, count);
        }
        self.event_log
            .push(format!("day {} - took the stashed seeds back", self.day));
    }

    /// Midnight farm work: watered crops below ripe grow a stage and
    /// dry out again; unwatered ones die. Ripe crops wait for harvest.
    /// Returns how many withered for the morning log.
    pub fn grow_crops(&mut self) -> usize {
        let mut withered = 0;
        self.map.crops.retain(|_, c| {
            if c.stage >= MAX_STAGE {
                return true; // ripe waits for harvest, no water needed
            }
            if c.watered {
                c.stage += 1;
                c.watered = false;
                true
            } else {
                withered += 1;
                false
            }
        });
        withered
    }
}
