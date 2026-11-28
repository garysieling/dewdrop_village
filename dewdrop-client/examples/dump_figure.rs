use dewdrop_client::Art;
use dewdrop_core::engine::Buffer;
use dewdrop_core::session::Dir;

fn show(b: &Buffer) {
    for y in 0..b.height {
        let mut row = String::new();
        for x in 0..b.width {
            let i = (y * b.width + x) * 4;
            let (r, g, bl, a) = (b.pixels[i], b.pixels[i+1], b.pixels[i+2], b.pixels[i+3]);
            row.push(if a < 100 { '.' } else {
                let s = r as i32 + g as i32 + bl as i32;
                if s < 200 { '#' } else if s > 620 { 'W' } else if g > r && g > bl { 'G' }
                else if bl > r && bl > g { 'B' } else if r > g && r > bl { 'R' } else { '?' }
            });
        }
        println!("{}", row);
    }
}

fn main() {
    let art = Art::load_fs("assets/rd", 1);
    for (k, v, name) in [(1u8,0u8,"parrot-green"),(1,3,"parrot-rainbow"),(2,0,"dog-lab"),(2,1,"dog-spot"),(2,2,"dog-pug"),(2,3,"dog-collie"),(3,0,"cat-tabby"),(3,2,"cat-white"),(4,0,"horse-bay"),(4,2,"horse-palomino")] {
        let s = art.pet_sprite(k, v, Dir::Down);
        println!("== {} ({}x{}) ==", name, s.width, s.height);
        show(&s);
    }
    // a walk strip frame: nora down-stand (dir 2 block, frame 0 -> idx 8)
    if let Some(frames) = art.npc_strips.get("nora") {
        println!("== nora-walk cell8 (down stand) ==");
        show(&frames[8]);
        println!("== nora-walk cell9 (down step) ==");
        show(&frames[9]);
    }
}
