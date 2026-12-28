//! `UiModel` is the only client-safe view - these tests pin the public
//! fields the farming/economy/quest tickets added so they can't be
//! dropped silently.

use crate::session::*;

#[test]
fn the_public_view_carries_items_crops_pets_and_quest_state() {
    let mut g = Game::new_seeded(1);
    // stock every stash the view should mirror
    g.player.seed_box = vec![(ItemKind::ParsnipSeed, 3)];
    g.shipments = vec![(ItemKind::Egg, 2), (ItemKind::Wood, 5)];
    g.barn_offer = true;
    g.barn_letter = true;
    g.coop_upgraded = true;
    g.barn_storage = vec![(ItemKind::Rock, 9)];
    g.requests[0].done = true;

    let m = g.ui_model();
    // player-visible stashes
    assert_eq!(m.player.seed_box, vec![(ItemKind::ParsnipSeed, 3)]);
    assert_eq!(m.shipments, vec![(ItemKind::Egg, 2), (ItemKind::Wood, 5)]);
    assert_eq!(m.barn_storage, vec![(ItemKind::Rock, 9)]);
    // quest/economy flags
    assert!(m.barn_offer);
    assert!(m.letter_waiting);
    assert!(m.barn_site, "offer + farm loc draws the sign");
    assert!(m.coop_upgraded);
    // the board's postings, done flag included
    assert_eq!(m.requests.len(), 5);
    assert!(m.requests[0].done);
    assert!(!m.requests[1].done);
    assert_eq!(m.requests[0].npc, "Olivia");
}

#[test]
fn locked_doors_report_the_home_exits_a_player_cant_use() {
    let g = Game::new_seeded(1);
    // on the farm only home:farm exists - always open, never locked
    assert!(g.ui_model().locked_doors.is_empty());

    // swap into the village: six home doors, all locked at 0 stars
    let mut g = g;
    g.loc = "village";
    let (map, npcs, critters) = g.worlds.remove("village").unwrap();
    g.worlds.insert("farm", (
        std::mem::replace(&mut g.map, map),
        std::mem::replace(&mut g.npcs, npcs),
        std::mem::replace(&mut g.critters, critters),
    ));
    let locked = g.ui_model().locked_doors;
    assert_eq!(locked.len(), 6, "six village homes all locked: {:?}", locked);
    assert!(locked.contains(&"home:0"));

    // warm Olivia (home:0's resident) past 3 stars - her door opens
    for n in g.npcs.iter_mut() {
        if n.id == 4 {
            n.friendship = 300;
        }
    }
    let locked = g.ui_model().locked_doors;
    assert_eq!(locked.len(), 5);
    assert!(!locked.contains(&"home:0"));
}

#[test]
fn crops_and_critters_carry_their_full_public_state() {
    let mut g = Game::new_seeded(1);
    g.player.bag = vec![(ItemKind::ParsnipSeed, 5)];
    g.player.held = 0;
    g.player.x = 32.0;
    g.player.y = 11.5;
    g.player.facing = Dir::Down;
    g.command(Command::Interact);
    g.command(Command::Interact); // water it

    let m = g.ui_model();
    assert_eq!(m.crops.len(), 1);
    let c = &m.crops[0];
    assert_eq!(c.kind, CropKind::Parsnip);
    assert_eq!(c.stage, 1);
    assert!(c.watered);
    // the farm's two chicks are public critters
    assert_eq!(m.critters.len(), 2);
}

#[test]
fn the_pet_roster_has_five_kinds_per_species() {
    // unicorn horse + pit bull dog shipped in #52 - every species
    // offers the same five kind slots the picker cycles
    assert_eq!(LOOK_OPTIONS[16], 5);
    for kinds in PET_KINDS.iter().skip(1) {
        assert_eq!(kinds.len(), 5);
    }
    assert_eq!(PET_KINDS[4][4], "UNICORN");
    assert_eq!(PET_KINDS[2][4], "PIT BULL");
}

#[test]
fn look_tables_stay_in_lockstep_with_the_look_struct() {
    // every picker row needs a count and a name list of the same size,
    // and the color palettes the client draws must cover the indices
    assert_eq!(LOOK_OPTIONS.len(), LOOK_LABELS.len());
    for (i, (&n, (_, names))) in LOOK_OPTIONS.iter().zip(LOOK_LABELS).enumerate() {
        // slot 16 (KIND) names come from PET_KINDS per species, not here
        if i == 16 {
            continue;
        }
        assert_eq!(n as usize, names.len(), "slot {i} count != names");
    }
    // the designer's new rows: hair length/curl, socks, split shoes
    assert_eq!(LOOK_OPTIONS[3], 3);
    assert_eq!(LOOK_OPTIONS[4], 4);
    assert_eq!(LOOK_OPTIONS[11], 4);
    assert_eq!(LOOK_OPTIONS[12], 6);
    assert_eq!(LOOK_OPTIONS[13], 6);
}
