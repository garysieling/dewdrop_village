//! The desktop window and the headless frame dump - the dev front-end.
//!
//!   cargo run -p dewdrop-client --bin dewdrop_ui                    window
//!   cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame N  headless
//!
//! Flags: --dump-frame N   run N frames, write the frame to --out, exit
//!        --out PATH       .png or .bmp (default dump.png)
//!        --seed N         world seed (default 1)
//!        --zoom F         camera zoom (default 1)
//!        --cam x,y        camera start in map tiles (default: the player)
//!        --focus K        player|house|coop|well - centre the shot on it
//!        --frames N       interactive run length cap
//! Env:   DEWDROP_DUMP_WALK=dx,dy - hold a walk direction during a dump,
//!        like game2's GAME2_DUMP_WALK

use dewdrop_client::{self as client, Art, View};
use dewdrop_core::engine::Buffer;
use dewdrop_core::session::{Command, Dir, Game, Look, StructKind, Weather, LOOK_LABELS, LOOK_OPTIONS};

fn arg<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

fn dump_frame(args: &[String]) -> ! {
    let n: u64 = arg(args, "--dump-frame").and_then(|v| v.parse().ok()).unwrap_or(0);
    let seed: u64 = arg(args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let out = arg(args, "--out").unwrap_or("dump.png").to_string();
    let mut game = Game::new_seeded(seed);
    // DEWDROP_LOOK=name,gender,skin,hair,hat,top,topcolor,pattern,bottom,
    // bottomcolor,socks,shoestyle,shoecolor,eyes,pet,petkind,font - shot
    // a custom farmer
    if let Ok(v) = std::env::var("DEWDROP_LOOK") {
        let p: Vec<u8> = v.split(',').skip(1).filter_map(|s| s.parse().ok()).collect();
        if p.len() == LOOK_OPTIONS.len() {
            let name = v.split(',').next().unwrap_or("").to_string();
            let look = Look {
                gender: p[0], skin: p[1], hair: p[2], hair_len: p[3],
                hair_tex: p[4], hat: p[5],
                top: p[6], top_color: p[7], top_pattern: p[8],
                bottom: p[9], bottom_color: p[10], socks: p[11],
                shoe_style: p[12], shoe_color: p[13],
                eyes: p[14], pet: p[15], pet_kind: p[16], font: p[17],
            };
            game.command(Command::Customize { name, look });
        }
    }
    // DEWDROP_LOVE=name,level - stage a romance state for heart-tag
    // shots: 1 dating (6 stars), 2 engaged (12), 3 married (15). Farm
    // cast names only - village NPCs are parked in their worlds.
    if let Ok(v) = std::env::var("DEWDROP_LOVE") {
        let mut it = v.split(',');
        let name = it.next().unwrap_or("");
        let level: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if let Some(n) = game
            .npcs
            .iter_mut()
            .find(|n| n.name.eq_ignore_ascii_case(name))
        {
            n.dating = level >= 1;
            n.friendship = match level {
                1 => 600,
                2 => 1200,
                _ => 1500,
            };
            n.married = level >= 3;
        }
    }
    // DEWDROP_PET=name - name the follower pet and max its hearts
    // (needs DEWDROP_LOOK ...pet,petkind to have picked one)
    if let Ok(v) = std::env::var("DEWDROP_PET") {
        for c in game.critters.iter_mut() {
            if dewdrop_core::session::npcs::is_pet(c.kind) && !c.stray {
                c.name = v.clone();
                c.hearts = 5;
            }
        }
    }
    // DEWDROP_STRAY=1 - stage the day-11 stray + naming scene
    if std::env::var("DEWDROP_STRAY").is_ok() {
        let (px, py) = (game.player.x + 1.5, game.player.y);
        game.critters.push(dewdrop_core::session::npcs::Critter::stray(
            2, 0, px, py,
        ));
        game.pending_choice = Some(dewdrop_core::session::PendingChoice {
            kind: dewdrop_core::session::ChoiceKind::PetName,
            beat: 0,
            npc: u8::MAX,
            prompt: "A friendly stray is watching you. What should we call it?"
                .to_string(),
            options: ["Biscuit", "Clover", "Maple"],
        });
    }
    // DEWDROP_BOOTH=1 - stage Nora's cart: Tuesday 1pm, player walked
    // to the village plaza (for booth-open shots)
    if std::env::var("DEWDROP_BOOTH").is_ok() {
        game.day = 2;
        game.tick_of_day = 13 * (dewdrop_core::session::DAY_FRAMES / 24);
        game.player.x = 24.0;
        game.player.y = 32.8;
        game.command(Command::Walk(0.0, 1.0));
        for _ in 0..90 {
            game.update();
        }
        game.command(Command::Walk(0.0, 0.0));
        game.command(Command::MoveTo(37.0, 16.0));
        for _ in 0..700 {
            game.update();
        }
    }
    // DEWDROP_TALK=name[:weather] - stage one talk with a villager:
    // teleports the player beside them and chats once, so the
    // dialogue box shows the line in the dumped frame
    if let Ok(v) = std::env::var("DEWDROP_TALK") {
        let mut it = v.split(':');
        let name = it.next().unwrap_or("");
        if let Some(w) = it.next() {
            game.command(Command::SetWeather(match w {
                "rain" => Weather::Rain,
                _ => Weather::Sunny,
            }));
        }
        if let Some(i) = game
            .npcs
            .iter()
            .position(|n| n.name.eq_ignore_ascii_case(name))
        {
            let (nx, ny) = (game.npcs[i].x, game.npcs[i].y);
            game.player.x = nx + 1.0;
            game.player.y = ny;
            game.command(Command::Talk);
        }
    }
    // DEWDROP_BARN=site|built|ready - stage the barn offer states:
    // site = the sign on the plot, built = the finished barn,
    // ready = offer + resources so a scripted `use` raises it
    if let Ok(v) = std::env::var("DEWDROP_BARN") {
        use dewdrop_core::session::{quest, Structure, StructKind};
        match v.as_str() {
            "site" => game.barn_offer = true,
            "built" => {
                let (x, y, w, h) = quest::BARN_PLOT;
                game.map.structures.push(Structure {
                    kind: StructKind::Barn, x, y, w, h,
                });
                game.barn_built = true;
            }
            "ready" => {
                game.barn_offer = true;
                game.gold = 2000;
                game.player.bag = vec![
                    (dewdrop_core::session::ItemKind::Wood, 300),
                    (dewdrop_core::session::ItemKind::Rock, 150),
                ];
            }
            _ => {}
        }
    }
    // DEWDROP_SCENE=1 - stage a jealousy scene for a dump-frame shot
    if std::env::var("DEWDROP_SCENE").is_ok() {
        game.pending_choice = Some(dewdrop_core::session::PendingChoice {
            kind: dewdrop_core::session::ChoiceKind::Jealousy,
            beat: 0,
            npc: 2,
            prompt: "Cleo saw the flower! \"I saw that. I SAW that. What do you say?\""
                .to_string(),
            options: [
                "It's just a flower, relax.",
                "You're right. I'm sorry.",
                "I can see whoever I want!",
            ],
        });
    }
    // DEWDROP_OLIVIA=1 - stage the 2-star magazine scene: swap into the
    // village, 9am, Olivia at 2 stars, player at her front door - the
    // real scene fires on the first update
    if std::env::var("DEWDROP_OLIVIA").is_ok() {
        use dewdrop_core::session::DAY_FRAMES;
        game.day = 1;
        game.tick_of_day = 9 * (DAY_FRAMES / 24) + 1;
        game.loc = "village";
        let (map, npcs, critters) = game.worlds.remove("village").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 10.5;
        game.player.y = 27.5;
        for n in game.npcs.iter_mut() {
            if n.id == 4 {
                n.friendship = 200;
            }
        }
    }
    // DEWDROP_VILLAGE=1 - stage a shot in the village: swap worlds;
    // pair with DEWDROP_POS=x,y to pick the spot
    if std::env::var("DEWDROP_VILLAGE").is_ok() {
        game.loc = "village";
        let (map, npcs, critters) = game.worlds.remove("village").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
    }
    // DEWDROP_MARYS=1 - stage a shot on Mary's Farm: swap the farm and
    // marys_farm worlds, stand on the lane facing the house
    if std::env::var("DEWDROP_MARYS").is_ok() {
        game.loc = "marys_farm";
        let (map, npcs, critters) = game.worlds.remove("marys_farm").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 26.0;
        game.player.y = 18.0;
        game.player.facing = dewdrop_core::session::Dir::Up;
    }
    // DEWDROP_HOME=1 - stage a shot inside the farmhouse: swap the
    // worlds and stand below the bed facing it (the SLEEP hint shows)
    if std::env::var("DEWDROP_HOME").is_ok() {
        game.loc = "home:farm";
        let (map, npcs, critters) = game.worlds.remove("home:farm").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 9.5;
        game.player.y = 6.5;
        game.player.facing = dewdrop_core::session::Dir::Up;
    }
    // DEWDROP_SHOP=haveir|rin - stage a shot inside a store: swap the
    // village and shop worlds, stand at the counter facing it
    if let Ok(which) = std::env::var("DEWDROP_SHOP") {
        let key: &'static str = if which == "rin" { "shop:rin" } else { "shop:haveir" };
        game.loc = key;
        let (map, npcs, critters) = game.worlds.remove(key).unwrap();
        game.worlds.insert(
            "village",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 6.5;
        game.player.y = 4.5;
        game.player.facing = dewdrop_core::session::Dir::Up;
    }
    // DEWDROP_MEADOWS=1 - stage a shot in the Meadows: swap the farm and
    // meadows worlds, stand near the east shore facing the water
    if std::env::var("DEWDROP_MEADOWS").is_ok() {
        game.loc = "meadows";
        let (map, npcs, critters) = game.worlds.remove("meadows").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 34.0;
        game.player.y = 18.0;
        game.player.facing = dewdrop_core::session::Dir::Right;
    }
    // DEWDROP_DUCK=1 - stage an adopted duck by the pen on Mary's Farm:
    // swaps worlds if needed, spends the 1,500g, flags it, spawns the
    // duckling, and stands the player at the pen
    if std::env::var("DEWDROP_DUCK").is_ok() {
        use dewdrop_core::session::npcs::Critter;
        if game.loc != "marys_farm" {
            game.loc = "marys_farm";
            let (map, npcs, critters) = game.worlds.remove("marys_farm").unwrap();
            game.worlds.insert(
                "farm",
                (
                    std::mem::replace(&mut game.map, map),
                    std::mem::replace(&mut game.npcs, npcs),
                    std::mem::replace(&mut game.critters, critters),
                ),
            );
        }
        game.gold = game.gold.saturating_sub(1500);
        game.flags.insert("mary_duck".to_string());
        game.critters.push(Critter::chick(5, 0, 29.5, 23.5));
        game.player.x = 29.5;
        game.player.y = 21.5;
        game.player.facing = dewdrop_core::session::Dir::Down;
    }
    // DEWDROP_GATHER=1 - stage a satchel of gatherables so the HUD's
    // wood/rock/branch readout shows in a dump
    if std::env::var("DEWDROP_GATHER").is_ok() {
        use dewdrop_core::session::npcs::ItemKind;
        game.player.bag = vec![
            (ItemKind::Wood, 12),
            (ItemKind::Rock, 5),
            (ItemKind::Branch, 8),
        ];
        game.player.held = 0;
    }
    // DEWDROP_POS=x,y - place the player anywhere (applies after the
    // other staging envs, so it can reposition inside a swapped world)
    if let Ok(v) = std::env::var("DEWDROP_POS") {
        if let Some((x, y)) = v.split_once(',') {
            if let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>()) {
                game.player.x = x;
                game.player.y = y;
            }
        }
    }
    if let Some(w) = arg(args, "--weather") {
        let w = match w {
            "rain" => Weather::Rain,
            _ => Weather::Sunny,
        };
        game.command(Command::SetWeather(w));
    }
    let mut view = View::new(Art::load_fs("assets/rd", seed));
    view.art.set_player_look(&game.player.look);
    view.zoom = arg(args, "--zoom").and_then(|v| v.parse().ok()).unwrap_or(2.0);
    // an explicit camera stays put; the default chases the player so a
    // held walk during the dump stays in frame
    view.follow = arg(args, "--cam").is_none() && arg(args, "--focus").is_none();

    // camera: --cam, else --focus, else the player
    if let Some((x, y)) = arg(args, "--cam")
        .and_then(|v| v.split_once(','))
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
    {
        view.look_at(x, y);
    } else {
        let m = game.ui_model();
        let (tx, ty) = match arg(args, "--focus").unwrap_or("player") {
            "house" => m
                .structures
                .iter()
                .find(|s| s.kind == StructKind::House)
                .map(|s| (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0)),
            "coop" => m
                .structures
                .iter()
                .find(|s| s.kind == StructKind::Coop)
                .map(|s| (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0)),
            "well" => m
                .structures
                .iter()
                .find(|s| s.kind == StructKind::Well)
                .map(|s| (s.x as f32, s.y as f32)),
            _ => Some((m.player.x, m.player.y)),
        }
        .unwrap_or((m.player.x, m.player.y));
        view.look_at(tx, ty);
    }

    // a held walk during the dump, for action shots
    let held = std::env::var("DEWDROP_DUMP_WALK").ok().and_then(|v| {
        v.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
    });
    if let Some((dx, dy)) = held {
        game.command(Command::Walk(dx, dy));
    }

    for _ in 0..n {
        game.update();
    }
    let buf = view.render(&game.ui_model(), (-1, -1));
    let res = if out.ends_with(".bmp") { buf.save_bmp(&out) } else { client::save_png(&out, &buf) };
    match res {
        Ok(()) => {
            client::sayln!("{}x{} frame at tick {} -> {}", buf.width, buf.height, n, out);
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("dump failed: {}", e);
            std::process::exit(1);
        }
    }
}

/// The start-of-game screen: type a name, cycle the look rows, watch the
/// paper doll walk. Enter starts with the pick; Escape skips it (the
/// design's default farmer).
#[cfg(not(target_arch = "wasm32"))]
fn pick_farmer(win: &mut minifb::Window, w: usize, h: usize) -> (String, Look) {
    use minifb::{Key, MouseButton, MouseMode};
    const KEYS: &[(Key, char)] = &[
        (Key::A, 'a'), (Key::B, 'b'), (Key::C, 'c'), (Key::D, 'd'), (Key::E, 'e'),
        (Key::F, 'f'), (Key::G, 'g'), (Key::H, 'h'), (Key::I, 'i'), (Key::J, 'j'),
        (Key::K, 'k'), (Key::L, 'l'), (Key::M, 'm'), (Key::N, 'n'), (Key::O, 'o'),
        (Key::P, 'p'), (Key::Q, 'q'), (Key::R, 'r'), (Key::S, 's'), (Key::T, 't'),
        (Key::U, 'u'), (Key::V, 'v'), (Key::W, 'w'), (Key::X, 'x'), (Key::Y, 'y'),
        (Key::Z, 'z'), (Key::Space, ' '), (Key::Apostrophe, '\''),
        (Key::Minus, '-'), (Key::Period, '.'),
    ];
    let mut name = String::new();
    // the designer's default: a girl
    let mut look = Look::default();
    // hats + generated pets live on Art; the picker previews through it
    let art = Art::load_fs("assets/rd", 0);
    let mut sel = 0usize; // 0 = name row, then the look slots
    let rows = LOOK_OPTIONS.len() + 1;
    let mut f = 0u64;
    let mut mouse_was_down = false;
    while win.is_open() {
        if win.is_key_pressed(Key::Enter, minifb::KeyRepeat::No)
            || win.is_key_pressed(Key::Escape, minifb::KeyRepeat::No)
        {
            return (name.trim().to_string(), look);
        }
        if win.is_key_pressed(Key::Up, minifb::KeyRepeat::No) {
            sel = (sel + rows - 1) % rows;
        }
        if win.is_key_pressed(Key::Down, minifb::KeyRepeat::No) {
            sel = (sel + 1) % rows;
        }
        let (l, r) = (
            win.is_key_pressed(Key::Left, minifb::KeyRepeat::No),
            win.is_key_pressed(Key::Right, minifb::KeyRepeat::No),
        );
        if sel > 0 && (l || r) {
            let slot = sel - 1;
            let n = LOOK_OPTIONS[slot];
            let cur = look_slot(&mut look, slot);
            *cur = if r { (*cur + 1) % n } else { (*cur + n - 1) % n };
        }
        if sel == 0 {
            for &(k, c) in KEYS {
                if win.is_key_pressed(k, minifb::KeyRepeat::No) && name.len() < 12 {
                    name.push(c);
                }
            }
            if win.is_key_pressed(Key::Backspace, minifb::KeyRepeat::No) {
                name.pop();
            }
        }

        // mouse: click a row to select it, its < > buttons to cycle,
        // or a palette swatch to pick a color directly
        let (mw, mh) = win.get_size();
        let (bx, by) = win
            .get_mouse_pos(MouseMode::Clamp)
            .map(|(mx, my)| {
                (
                    (mx * w as f32 / mw.max(1) as f32) as i32,
                    (my * h as f32 / mh.max(1) as f32) as i32,
                )
            })
            .unwrap_or((-1, -1));
        let down = win.get_mouse_down(MouseButton::Left) && bx >= 0;
        if down && !mouse_was_down {
            // palette swatches first - they float over the row area
            let mut swatch_hit = false;
            // garment rows carry swatches: TOP(6)->7, BOTTOM(9)->10,
            // SHOES(12)->13 - style and color rows share the palette
            if sel > 0 && matches!(sel - 1, 6 | 7 | 9 | 10 | 12 | 13) {
                let ps = sel - 1;
                let pal_slot = if ps <= 7 { 7 } else if ps <= 10 { 10 } else { 13 };
                let pal = client::palette_rgb(pal_slot);
                for (ci, _) in pal.iter().enumerate() {
                    let sx = 430 + ci as i32 * 24;
                    if (sx - 1..=sx + 19).contains(&bx) && (62..=84).contains(&by) {
                        *look_slot(&mut look, pal_slot) = ci as u8;
                        sel = pal_slot + 1;
                        swatch_hit = true;
                        break;
                    }
                }
            }
            if !swatch_hit {
                'rows: for i in 0..rows {
                    let y = 58 + i as i32 * 24;
                    if !(y - 5..=y + 18).contains(&by) {
                        continue;
                    }
                    if i > 0 {
                        let value = look_value(&look, i - 1);
                        let vend = 130 + client::text::text_w(value) * 2 + 8;
                        if (vend..=vend + 17).contains(&bx) {
                            let n = LOOK_OPTIONS[i - 1];
                            let cur = look_slot(&mut look, i - 1);
                            *cur = (*cur + n - 1) % n;
                            sel = i;
                            break 'rows;
                        }
                        if (vend + 22..=vend + 39).contains(&bx) {
                            let n = LOOK_OPTIONS[i - 1];
                            let cur = look_slot(&mut look, i - 1);
                            *cur = (*cur + 1) % n;
                            sel = i;
                            break 'rows;
                        }
                    }
                    sel = i;
                    break;
                }
            }
        }
        mouse_was_down = down;

        // draw the screen
        let mut b = Buffer::filled(w, h, 26, 40, 30);
        b.rect(0, h as i32 - 40, w as i32, 40, 36, 52, 36);
        client::text::text_sh_st(&mut b, 24, 12, 4, (252, 240, 180), "WHO ARE YOU?", look.font);
        for i in 0..rows {
            let y = 58 + i as i32 * 24;
            let on = i == sel;
            let rgb = if on { (252, 224, 110) } else { (214, 216, 204) };
            if on {
                client::text::text_sh_st(&mut b, 26, y, 2, (252, 224, 110), ">", look.font);
            }
            let label = if i == 0 { "NAME" } else { LOOK_LABELS[i - 1].0 };
            client::text::text_sh_st(&mut b, 44, y, 2, rgb, label, look.font);
            let value = if i == 0 {
                let caret = if f / 30 % 2 == 0 { "_" } else { "" };
                format!("{}{}", name, caret)
            } else {
                look_value(&look, i - 1).to_string()
            };
            client::text::text_sh_st(&mut b, 130, y, 2, rgb, &value, look.font);
            // < > cycle buttons beside the value - clickable like the
            // color swatches below
            if i > 0 {
                let vend = 130 + client::text::text_w(&value) * 2 + 8;
                for (bi, arrow) in ["<", ">"].iter().enumerate() {
                    let bx = vend + bi as i32 * 22;
                    b.rect(bx, y - 3, 18, 16, 52, 60, 48);
                    b.rect(bx, y - 3, 18, 1, 90, 100, 84);
                    b.rect(bx, y + 12, 18, 1, 90, 100, 84);
                    b.rect(bx, y - 3, 1, 16, 90, 100, 84);
                    b.rect(bx + 17, y - 3, 1, 16, 90, 100, 84);
                    client::text::text_sh_st(&mut b, bx + 6, y, 1, rgb, arrow, look.font);
                }
            }
        }
        // the paper doll, walking in place
        let fr = (f / 12 % 4) as u8;
        let doll = art.figure(&look, Dir::Down, fr);
        let scale = 7;
        let px = w as i32 - doll.width as i32 * scale - 80;
        let py = h as i32 - doll.height as i32 * scale - 120;
        blit_scaled(&mut b, &doll, px, py, scale);
        // the chosen pet stands beside them - same preview rule
        if look.pet != 0 {
            let spr = art.pet_sprite(look.pet, look.pet_kind, Dir::Down);
            let ps = 6;
            let pet_px = px - spr.width as i32 * ps - 20;
            let pet_py = py + doll.height as i32 * scale - spr.height as i32 * ps;
            blit_scaled(&mut b, &spr, pet_px, pet_py, ps);
        }
        // picking a garment or its color shows that palette's swatches
        // beside the rows - color lives next to the thing it paints
        if sel > 0 && matches!(sel - 1, 6 | 7 | 9 | 10 | 12 | 13) {
            let ps = sel - 1;
            let (pal_slot, title) = if ps <= 7 {
                (7, "TOP COLORS")
            } else if ps <= 10 {
                (10, "BOTTOM COLORS")
            } else {
                (13, "SHOE COLORS")
            };
            let pal = client::palette_rgb(pal_slot);
            let cur = *look_slot(&mut look, pal_slot);
            client::text::text_sh_st(&mut b, 430, 44, 2, (252, 224, 110), title, look.font);
            for (ci, c) in pal.iter().enumerate() {
                let sx = 430 + ci as i32 * 24;
                let sy = 64;
                b.rect(sx, sy, 18, 18, c.0, c.1, c.2);
                b.rect(sx, sy, 18, 1, 20, 20, 20);
                b.rect(sx, sy + 17, 18, 1, 20, 20, 20);
                b.rect(sx, sy, 1, 18, 20, 20, 20);
                b.rect(sx + 17, sy, 1, 18, 20, 20, 20);
                if ci as u8 == cur {
                    b.rect(sx - 1, sy - 1, 20, 1, 252, 224, 110);
                    b.rect(sx - 1, sy + 18, 20, 1, 252, 224, 110);
                    b.rect(sx - 1, sy - 1, 1, 20, 252, 224, 110);
                    b.rect(sx + 18, sy - 1, 1, 20, 252, 224, 110);
                }
            }
        }
        client::text::text_sh_st(&mut b, 24, h as i32 - 28, 2, (200, 208, 190),
            "CLICK OR USE ARROWS - TYPE YOUR NAME - ENTER STARTS", look.font);
        // DEWDROP_PICK_DUMP=path - headless evidence of the picker UI
        if f == 0 {
            if let Ok(path) = std::env::var("DEWDROP_PICK_DUMP") {
                let _ = client::save_png(&path, &b);
            }
        }
        let _ = win.update_with_buffer(&client::to_u32(&b), w, h);
        f += 1;
    }
    (String::new(), look)
}

/// Nearest-neighbour blit of a sprite buffer at `scale`.
#[cfg(not(target_arch = "wasm32"))]
fn blit_scaled(b: &mut Buffer, spr: &Buffer, px: i32, py: i32, scale: i32) {
    for yy in 0..spr.height as i32 * scale {
        for xx in 0..spr.width as i32 * scale {
            let si = ((yy / scale) as usize * spr.width + (xx / scale) as usize) * 4;
            if spr.pixels[si + 3] == 0 {
                continue;
            }
            let di = ((py + yy) as usize * b.width + (px + xx) as usize) * 4;
            b.pixels[di..di + 4].copy_from_slice(&spr.pixels[si..si + 4]);
        }
    }
}

/// A look slot as a mutable field - the picker cycles these.
/// Slot order matches `LOOK_OPTIONS`/`LOOK_LABELS` in session.rs.
fn look_slot(look: &mut Look, slot: usize) -> &mut u8 {
    match slot {
        0 => &mut look.gender,
        1 => &mut look.skin,
        2 => &mut look.hair,
        3 => &mut look.hair_len,
        4 => &mut look.hair_tex,
        5 => &mut look.hat,
        6 => &mut look.top,
        7 => &mut look.top_color,
        8 => &mut look.top_pattern,
        9 => &mut look.bottom,
        10 => &mut look.bottom_color,
        11 => &mut look.socks,
        12 => &mut look.shoe_style,
        13 => &mut look.shoe_color,
        14 => &mut look.eyes,
        15 => &mut look.pet,
        16 => &mut look.pet_kind,
        _ => &mut look.font,
    }
}

/// The current value's name for a slot row ("GIRL", "STRIPES", ...). The
/// KIND row's names come from the chosen species.
fn look_value(look: &Look, slot: usize) -> &'static str {
    let cur = match slot {
        0 => look.gender, 1 => look.skin, 2 => look.hair, 3 => look.hair_len,
        4 => look.hair_tex, 5 => look.hat, 6 => look.top, 7 => look.top_color,
        8 => look.top_pattern, 9 => look.bottom, 10 => look.bottom_color,
        11 => look.socks, 12 => look.shoe_style, 13 => look.shoe_color,
        14 => look.eyes, 15 => look.pet, 16 => look.pet_kind, _ => look.font,
    };
    if slot == 16 {
        let kinds = dewdrop_core::session::PET_KINDS[look.pet as usize];
        if kinds.is_empty() {
            return "-";
        }
        return kinds[cur as usize % kinds.len()];
    }
    let t = LOOK_LABELS[slot].1;
    t[cur as usize % t.len()]
}

#[cfg(not(target_arch = "wasm32"))]
fn window(args: &[String]) {
    use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};

    let seed: u64 = arg(args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let cap: Option<u64> = arg(args, "--frames").and_then(|v| v.parse().ok());
    let mut game = Game::new_seeded(seed);
    let mut view = View::new(Art::load_fs("assets/rd", seed));
    view.zoom = arg(args, "--zoom").and_then(|v| v.parse().ok()).unwrap_or(2.0);
    view.follow = true;
    {
        let m = game.ui_model();
        view.look_at(m.player.x, m.player.y);
    }

    let mut win = match Window::new(
        "Dewdrop Village",
        view.w,
        view.h,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("can't open the window: {}", e);
            std::process::exit(1);
        }
    };
    win.set_target_fps(60);

    // who are you? - unless --no-pick (scripted/screenshot runs)
    if !args.iter().any(|a| a == "--no-pick") {
        let (name, look) = pick_farmer(&mut win, view.w, view.h);
        game.command(Command::Customize { name, look });
        view.art.set_player_look(&look);
    }

    let mut frame: u64 = 0;
    let mut spoken = 0usize;
    let mut happened = 0usize;
    while win.is_open() && !win.is_key_down(Key::Escape) && cap.map_or(true, |c| frame < c) {
        // WASD / arrows: held-direction walk, like the game2 window
        let mut d = (0.0f32, 0.0f32);
        if win.is_key_down(Key::W) || win.is_key_down(Key::Up) {
            d.1 -= 1.0;
        }
        if win.is_key_down(Key::S) || win.is_key_down(Key::Down) {
            d.1 += 1.0;
        }
        if win.is_key_down(Key::A) || win.is_key_down(Key::Left) {
            d.0 -= 1.0;
        }
        if win.is_key_down(Key::D) || win.is_key_down(Key::Right) {
            d.0 += 1.0;
        }
        game.command(Command::Walk(d.0, d.1));
        // Shift runs (and running sometimes turns into a cartwheel)
        game.command(Command::Run(
            win.is_key_down(Key::LeftShift) || win.is_key_down(Key::RightShift),
        ));
        if win.is_key_pressed(Key::P, minifb::KeyRepeat::No) {
            game.command(Command::TogglePause);
        }
        if win.is_key_pressed(Key::Escape, minifb::KeyRepeat::No) {
            game.command(Command::CancelApproach);
        }
        if win.is_key_pressed(Key::T, minifb::KeyRepeat::No)
            || win.is_key_pressed(Key::E, minifb::KeyRepeat::No)
        {
            game.command(Command::Talk);
        }
        if win.is_key_pressed(Key::F, minifb::KeyRepeat::No) {
            game.command(Command::Interact);
        }
        if win.is_key_pressed(Key::G, minifb::KeyRepeat::No) {
            game.command(Command::Give);
        }
        if win.is_key_pressed(Key::B, minifb::KeyRepeat::No) {
            game.command(Command::Buy);
        }
        if win.is_key_pressed(Key::S, minifb::KeyRepeat::No) {
            game.command(Command::Sell);
        }
        if win.is_key_pressed(Key::Q, minifb::KeyRepeat::No) {
            game.command(Command::CycleItem);
        }
        if win.is_key_pressed(Key::R, minifb::KeyRepeat::No) {
            game.command(Command::Ride);
        }
        // scripted scenes answer with 1/2/3
        if win.is_key_pressed(Key::Key1, minifb::KeyRepeat::No) {
            game.command(Command::Choice(0));
        }
        if win.is_key_pressed(Key::Key2, minifb::KeyRepeat::No) {
            game.command(Command::Choice(1));
        }
        if win.is_key_pressed(Key::Key3, minifb::KeyRepeat::No) {
            game.command(Command::Choice(2));
        }
        // click-to-move, through the camera
        if win.get_mouse_down(MouseButton::Left) {
            if let Some((mx, my)) = win.get_mouse_pos(MouseMode::Clamp) {
                game.command(Command::ClickMap {
                    mx: mx as i32,
                    my: my as i32,
                    cam_x: view.cam_x,
                    cam_y: view.cam_y,
                    zoom: view.zoom,
                });
            }
        }
        game.update();
        let m = game.ui_model();
        // talk transcript prints to the console until a HUD lands
        for line in &m.talk_log[spoken..] {
            client::sayln!("  {}", line);
        }
        spoken = m.talk_log.len();
        for line in &m.event_log[happened..] {
            client::sayln!("* {}", line);
        }
        happened = m.event_log.len();
        let buf = view.render(&m, (-1, -1));
        win.update_with_buffer(&client::to_u32(&buf), buf.width, buf.height)
            .unwrap_or(());
        frame += 1;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--dump-frame") {
        dump_frame(&args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    window(&args);
    #[cfg(target_arch = "wasm32")]
    {
        eprintln!("dewdrop_ui is a native tool - the page runs the game");
        std::process::exit(2);
    }
}
