//! Small drawing/file helpers the client shares.

use dewdrop_core::engine::Buffer;

/// Deterministic per-tile jitter for ground variation: same tile, same
/// seed, same speckle every run (and every recorder run).
pub fn tile_jitter(seed: u64, x: i32, y: i32) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ seed;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(x as u64);
    mix(y as u64);
    h
}

/// RGBA -> minifb's packed u32 (0x00RRGGBB on little-endian).
pub fn to_u32(buf: &Buffer) -> Vec<u32> {
    buf.pixels
        .chunks_exact(4)
        .map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32)
        .collect()
}

/// PNG writer for dumps and frame sequences (the `png` dep also drives
/// the recorder's APNG sink).
pub fn save_png(path: &str, buf: &Buffer) -> std::io::Result<()> {
    let other = |e: png::EncodingError| std::io::Error::new(std::io::ErrorKind::Other, e.to_string());
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(f, buf.width as u32, buf.height as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut w = enc.write_header().map_err(other)?;
    w.write_image_data(&buf.pixels).map_err(other)
}
