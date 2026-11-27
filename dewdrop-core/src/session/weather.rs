//! The calendar and the sky. Dewdrop follows canon's shape: a year is 4
//! seasons of 28 days, and each new day rolls a weather on the seed's rng
//! stream (so the same seed always sees the same forecast). Rain matters
//! beyond looks: Yara only sells the mermaid ring on rainy days, and
//! watering chores skip rainy days once farming lands (issue #9).

use super::Game;

/// Days in a season; four seasons a year, like canon.
pub const SEASON_DAYS: u64 = 28;
/// Chance a new day is rainy (~canon's spring rate for now).
pub const RAIN_ODDS: f32 = 0.18;

/// Which quarter of the year a day sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Fall,
    Winter,
}

/// The day's sky. `Weather` is per-day: it rolls at midnight and holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    Sunny,
    Rain,
}

impl Game {
    /// 1-based season index for `day` (day 1 = Spring 1).
    pub fn season(&self) -> Season {
        match ((self.day - 1) / SEASON_DAYS) % 4 {
            0 => Season::Spring,
            1 => Season::Summer,
            2 => Season::Fall,
            _ => Season::Winter,
        }
    }

    /// 1-28 within the season.
    pub fn day_of_season(&self) -> u64 {
        (self.day - 1) % SEASON_DAYS + 1
    }

    /// Roll a new day's weather on the world rng - called at midnight,
    /// once, so the day's sky is settled and replayable.
    pub fn roll_weather(&mut self) {
        self.weather = if self.rng.chance(RAIN_ODDS) {
            Weather::Rain
        } else {
            Weather::Sunny
        };
    }
}
