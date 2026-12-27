//! Farming: the design's money loop ("earn money selling goods",
//! ideas.jpg) on the Map 1 tilled plots. `Command::Interact` works the
//! tile the player faces: empty soil plants a seed, a ripe crop harvests
//! to gold. Crops grow one stage a day at midnight - the pages' daily
//! watering chore and unwatered-crop death land in #19 on top of the
//! `Crop { kind, stage, watered }` state introduced in #18.

use super::{Game, Ground};

/// Growth stages: seed -> sprout -> grown -> ripe (harvestable).
pub const MAX_STAGE: u8 = 3;
/// What a ripe crop sells for at harvest (until a shipping box exists).
pub const CROP_PRICE: u32 = 12;
/// Farm work costs this much energy - the design's energy rule ("a
/// kiss from a spouse gives energy" implies work spends it).
pub const WORK_COST: u8 = 4;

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

    /// Work the faced soil tile: plant on empty soil, harvest a ripe
    /// crop. Anything else does nothing (tools/gifts hang off this same
    /// command later).
    pub(crate) fn interact(&mut self) {
        let t = self.faced_tile();
        // the plaza notice board reads out its open requests
        if self
            .map
            .structures
            .iter()
            .any(|s| s.kind == super::map::StructKind::NoticeBoard
                && t.0 >= s.x && t.0 < s.x + s.w && t.1 >= s.y && t.1 < s.y + s.h)
        {
            super::shops::read_board(self);
            return;
        }
        if self.map.ground(t.0, t.1) != Ground::Soil {
            return;
        }
        let workable = match self.map.crops.get(&t) {
            None => true,
            Some(c) => c.stage >= MAX_STAGE,
        };
        if !workable {
            return; // still growing
        }
        if self.player.energy < WORK_COST {
            self.event_log
                .push(format!("day {} - too tired to work the field", self.day));
            return;
        }
        self.player.energy -= WORK_COST;
        if self.map.crops.remove(&t).is_some() {
            self.gold += CROP_PRICE;
            self.event_log
                .push(format!("day {} - harvested a crop (+{}g)", self.day, CROP_PRICE));
        } else {
            // a generic seedling until #19 plants the held seed kind
            self.map.crops.insert(
                t,
                super::map::Crop {
                    kind: super::map::CropKind::Parsnip,
                    stage: 1,
                    watered: false,
                },
            );
            self.event_log
                .push(format!("day {} - planted a seed", self.day));
        }
    }

    /// Midnight farm work: every planted crop grows a stage.
    /// Unconditional for now - #19 adds the watering check (unwatered
    /// crops die) and rain auto-watering on top of this.
    pub fn grow_crops(&mut self) {
        for c in self.map.crops.values_mut() {
            if c.stage < MAX_STAGE {
                c.stage += 1;
            }
        }
    }
}

