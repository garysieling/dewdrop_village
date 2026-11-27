//! Calendar + sky: seasons tick over, weather rolls per-day on the seed,
//! and the roll is replayable.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

#[test]
fn seasons_cycle_through_the_year() {
    let g = Game::new_seeded(1);
    assert_eq!(g.season(), Season::Spring);
    assert_eq!(g.day_of_season(), 1);
    let mut g = g;
    run(&mut g, DAY_FRAMES * 27); // -> day 28, still Spring
    assert_eq!((g.season(), g.day_of_season()), (Season::Spring, 28));
    run(&mut g, DAY_FRAMES); // -> day 29 = Summer 1
    assert_eq!((g.season(), g.day_of_season()), (Season::Summer, 1));
    run(&mut g, DAY_FRAMES * 84); // -> day 113 = Spring of year 2
    assert_eq!((g.season(), g.day_of_season()), (Season::Spring, 1));
}

#[test]
fn day_one_is_sunny_then_the_sky_rolls() {
    let mut g = Game::new_seeded(1);
    assert_eq!(g.weather, Weather::Sunny, "first morning is always clear");
    run(&mut g, DAY_FRAMES * 40);
    // rain must appear somewhere in 40 days at ~18% odds (and the roll
    // is deterministic, so this isn't a flake - it's a fixed forecast)
    let mut g2 = Game::new_seeded(1);
    let mut saw_rain = false;
    for _ in 0..40 {
        run(&mut g2, DAY_FRAMES);
        saw_rain |= g2.weather == Weather::Rain;
    }
    assert!(saw_rain, "no rain in 40 days on seed 1");
}

#[test]
fn forecast_is_replayable() {
    let mut a = Game::new_seeded(9);
    let mut b = Game::new_seeded(9);
    for _ in 0..10 {
        run(&mut a, DAY_FRAMES);
        run(&mut b, DAY_FRAMES);
        assert_eq!(a.weather, b.weather, "day {} forecast diverged", a.day);
    }
    // a different seed rolls a different week (eventually)
    let mut c = Game::new_seeded(10);
    let mut differed = false;
    let mut a2 = Game::new_seeded(9);
    for _ in 0..20 {
        run(&mut a2, DAY_FRAMES);
        run(&mut c, DAY_FRAMES);
        differed |= a2.weather != c.weather;
    }
    assert!(differed, "seeds 9 and 10 agree for 20 days straight");
}

#[test]
fn weather_is_on_the_model() {
    let mut g = Game::new_seeded(1);
    g.command(Command::SetWeather(Weather::Rain));
    assert_eq!(g.ui_model().weather, Weather::Rain);
    assert_eq!(g.ui_model().season, Season::Spring);
}
