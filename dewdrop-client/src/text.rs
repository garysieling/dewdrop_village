//! A tiny 3x5 bitmap font for HUD labels, the dialogue box and the
//! character picker - just enough glyphs for chat lines and numbers.
//! Lowercase maps onto the uppercase glyphs.

use dewdrop_core::engine::Buffer;

/// One glyph as 5 rows of 3 pixels ('#' = ink).
fn glyph(c: char) -> [&'static str; 5] {
    let c = c.to_ascii_uppercase();
    match c {
        'A' => [" # ", "# #", "###", "# #", "# #"],
        'B' => ["## ", "# #", "## ", "# #", "## "],
        'C' => [" ##", "#  ", "#  ", "#  ", " ##"],
        'D' => ["## ", "# #", "# #", "# #", "## "],
        'E' => ["###", "#  ", "## ", "#  ", "###"],
        'F' => ["###", "#  ", "## ", "#  ", "#  "],
        'G' => [" ##", "#  ", "# #", "# #", " ##"],
        'H' => ["# #", "# #", "###", "# #", "# #"],
        'I' => ["###", " # ", " # ", " # ", "###"],
        'J' => ["  #", "  #", "  #", "# #", " # "],
        'K' => ["# #", "# #", "## ", "# #", "# #"],
        'L' => ["#  ", "#  ", "#  ", "#  ", "###"],
        'M' => ["# #", "###", "# #", "# #", "# #"],
        'N' => ["# #", "## ", "# #", " ##", "# #"],
        'O' => [" # ", "# #", "# #", "# #", " # "],
        'P' => ["## ", "# #", "## ", "#  ", "#  "],
        'Q' => [" # ", "# #", "# #", "## ", "  #"],
        'R' => ["## ", "# #", "## ", "# #", "# #"],
        'S' => [" ##", "#  ", " # ", "  #", "## "],
        'T' => ["###", " # ", " # ", " # ", " # "],
        'U' => ["# #", "# #", "# #", "# #", "###"],
        'V' => ["# #", "# #", "# #", "# #", " # "],
        'W' => ["# #", "# #", "# #", "###", "# #"],
        'X' => ["# #", "# #", " # ", "# #", "# #"],
        'Y' => ["# #", "# #", " # ", " # ", " # "],
        'Z' => ["###", "  #", " # ", "#  ", "###"],
        '0' => ["###", "# #", "# #", "# #", "###"],
        '1' => [" # ", "## ", " # ", " # ", "###"],
        '2' => ["## ", "  #", " # ", "#  ", "###"],
        '3' => ["## ", "  #", " ##", "  #", "## "],
        '4' => ["# #", "# #", "###", "  #", "  #"],
        '5' => ["###", "#  ", "## ", "  #", "## "],
        '6' => [" ##", "#  ", "###", "# #", "###"],
        '7' => ["###", "  #", "  #", " # ", " # "],
        '8' => ["###", "# #", "###", "# #", "###"],
        '9' => ["###", "# #", "###", "  #", "## "],
        '.' => ["   ", "   ", "   ", "   ", " # "],
        ',' => ["   ", "   ", "   ", " # ", "#  "],
        '!' => [" # ", " # ", " # ", "   ", " # "],
        '?' => ["## ", "  #", " # ", "   ", " # "],
        '\'' => [" # ", " # ", "   ", "   ", "   "],
        ':' => ["   ", " # ", "   ", " # ", "   "],
        '-' => ["   ", "   ", "###", "   ", "   "],
        '+' => ["   ", " # ", "###", " # ", "   "],
        '/' => ["  #", "  #", " # ", "#  ", "#  "],
        '(' => ["  #", " # ", " # ", " # ", "  #"],
        ')' => ["#  ", " # ", " # ", " # ", "#  "],
        '<' => ["  #", " # ", "#  ", " # ", "  #"],
        '>' => ["#  ", " # ", "  #", " # ", "#  "],
        _ => ["   ", "   ", "   ", "   ", "   "],
    }
}

/// Pixel width of a string at scale 1 (4px per glyph, -1 trailing gap).
pub fn text_w(s: &str) -> i32 {
    if s.is_empty() {
        0
    } else {
        s.len() as i32 * 4 - 1
    }
}

/// Font styles: 0 PRINT (crisp), 1 BUBBLE (wobbly baseline + a slight
/// forward lean, like marker handwriting), 2 MARKER (bold double-strike).
/// `text_w` is unaffected - the styles only move ink, never advance.
pub fn text_st(b: &mut Buffer, x: i32, y: i32, scale: i32, rgb: (u8, u8, u8), s: &str, style: u8) {
    // baseline wobble pattern for BUBBLE, indexed per character so a
    // string reads hand-lettered but stays deterministic
    const WOBBLE: [i32; 6] = [0, -1, 1, 0, 1, -1];
    for (i, c) in s.chars().enumerate() {
        let g = glyph(c);
        let gx = x + i as i32 * 4 * scale;
        let oy = if style == 1 { WOBBLE[(i * 7 + 3) % WOBBLE.len()] * scale } else { 0 };
        for (gy, row) in g.iter().enumerate() {
            // BUBBLE leans: each lower row steps a little right
            let lean = if style == 1 { ((gy as i32 - 2) / 2) * scale } else { 0 };
            for (gx2, p) in row.chars().enumerate() {
                if p == '#' {
                    let px = gx + gx2 as i32 * scale + lean;
                    let py = y + gy as i32 * scale + oy;
                    b.rect(px, py, scale, scale, rgb.0, rgb.1, rgb.2);
                    if style == 2 {
                        // MARKER: a second pass offset down-right thickens
                        // every stroke into a highlighter line
                        b.rect(px + 1, py + 1, scale, scale, rgb.0, rgb.1, rgb.2);
                    }
                }
            }
        }
    }
}

/// Draw `s` at (x, y), each pixel a `scale`-sized block. `shadow` first
/// draws a 1px-down-right copy for readability over bright ground.
pub fn text(b: &mut Buffer, x: i32, y: i32, scale: i32, rgb: (u8, u8, u8), s: &str) {
    text_st(b, x, y, scale, rgb, s, 0);
}

/// `text` with a dark 1px drop shadow - the usual readable-on-grass call.
pub fn text_sh(b: &mut Buffer, x: i32, y: i32, scale: i32, rgb: (u8, u8, u8), s: &str) {
    text_sh_st(b, x, y, scale, rgb, s, 0);
}

/// `text_sh` in a picker font style.
pub fn text_sh_st(b: &mut Buffer, x: i32, y: i32, scale: i32, rgb: (u8, u8, u8), s: &str, style: u8) {
    text_st(b, x + 1, y + 1, scale, (20, 24, 18), s, style);
    text_st(b, x, y, scale, rgb, s, style);
}
