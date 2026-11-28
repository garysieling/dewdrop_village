//! The RGBA pixel buffer every render target shares: the client's
//! `View::render` fills one, the window blits it, the recorder encodes it,
//! the wasm page hands its pointer to a canvas. Drawing helpers live here
//! (rects, blits) so client code never needs raw indexing.

#[derive(Clone)]
pub struct Buffer {
    pub width: usize,
    pub height: usize,
    /// RGBA, row-major, 4 bytes a pixel
    pub pixels: Vec<u8>,
}

impl Buffer {
    pub fn new(width: usize, height: usize) -> Self {
        Buffer { width, height, pixels: vec![0; width * height * 4] }
    }

    pub fn filled(width: usize, height: usize, r: u8, g: u8, b: u8) -> Self {
        let mut buf = Buffer::new(width, height);
        buf.rect(0, 0, width as i32, height as i32, r, g, b);
        buf
    }

    /// One opaque pixel, clipped.
    pub fn set(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let i = (y as usize * self.width + x as usize) * 4;
            self.pixels[i] = r;
            self.pixels[i + 1] = g;
            self.pixels[i + 2] = b;
            self.pixels[i + 3] = 255;
        }
    }

    /// One pixel honoring the source alpha (straight blend, clipped).
    pub fn set_blend(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
        if a == 0 { return; }
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let i = (y as usize * self.width + x as usize) * 4;
            let a = a as u16;
            self.pixels[i] = ((r as u16 * a + self.pixels[i] as u16 * (255 - a)) / 255) as u8;
            self.pixels[i + 1] = ((g as u16 * a + self.pixels[i + 1] as u16 * (255 - a)) / 255) as u8;
            self.pixels[i + 2] = ((b as u16 * a + self.pixels[i + 2] as u16 * (255 - a)) / 255) as u8;
            self.pixels[i + 3] = 255;
        }
    }

    /// Opaque filled rect, clipped.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: u8, g: u8, b: u8) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        if x1 <= x0 || y1 <= y0 { return; }
        for yy in y0..y1 {
            let row = yy as usize * self.width;
            for xx in x0..x1 {
                let i = (row + xx as usize) * 4;
                self.pixels[i] = r;
                self.pixels[i + 1] = g;
                self.pixels[i + 2] = b;
                self.pixels[i + 3] = 255;
            }
        }
    }

    /// Copy a source rect, honoring source alpha (0 = skip, else blend).
    pub fn blit_from(&mut self, src: &Buffer, src_x: i32, src_y: i32,
                     dst_x: i32, dst_y: i32, w: i32, h: i32) {
        for yy in 0..h {
            for xx in 0..w {
                let (sx, sy) = (src_x + xx, src_y + yy);
                if sx < 0 || sy < 0 || sx as usize >= src.width || sy as usize >= src.height {
                    continue;
                }
                let si = (sy as usize * src.width + sx as usize) * 4;
                let a = src.pixels[si + 3];
                if a == 0 { continue; }
                if a == 255 {
                    self.set(dst_x + xx, dst_y + yy,
                             src.pixels[si], src.pixels[si + 1], src.pixels[si + 2]);
                } else {
                    self.set_blend(dst_x + xx, dst_y + yy,
                                   src.pixels[si], src.pixels[si + 1], src.pixels[si + 2], a);
                }
            }
        }
    }

    /// Nearest-neighbor integer/float rescale into a new buffer.
    pub fn scaled(&self, scale: f32) -> Buffer {
        let w = ((self.width as f32) * scale).max(1.0).round() as usize;
        let h = ((self.height as f32) * scale).max(1.0).round() as usize;
        let mut out = Buffer::new(w, h);
        for y in 0..h {
            let sy = ((y as f32) / scale) as usize;
            if sy >= self.height { continue; }
            for x in 0..w {
                let sx = ((x as f32) / scale) as usize;
                if sx >= self.width { continue; }
                let si = (sy * self.width + sx) * 4;
                let di = (y * w + x) * 4;
                out.pixels[di..di + 4].copy_from_slice(&self.pixels[si..si + 4]);
            }
        }
        out
    }

    /// Nearest-neighbor blit of the whole source at an integer-ish scale.
    pub fn blit_scaled(&mut self, src: &Buffer, dst_x: i32, dst_y: i32, scale: f32) {
        let w = (src.width as f32 * scale) as i32;
        let h = (src.height as f32 * scale) as i32;
        for y in 0..h {
            let sy = (y as f32 / scale) as i32;
            for x in 0..w {
                let sx = (x as f32 / scale) as i32;
                if sx < 0 || sy < 0 || sx as usize >= src.width || sy as usize >= src.height {
                    continue;
                }
                let si = (sy as usize * src.width + sx as usize) * 4;
                let a = src.pixels[si + 3];
                if a == 0 { continue; }
                self.set(dst_x + x, dst_y + y,
                         src.pixels[si], src.pixels[si + 1], src.pixels[si + 2]);
            }
        }
    }

    /// Uncompressed 24-bit BMP - the headless dump format that needs no deps.
    pub fn save_bmp(&self, path: &str) -> std::io::Result<()> {
        let (w, h) = (self.width as u32, self.height as u32);
        let row = (w * 3 + 3) & !3;
        let img = row * h;
        let mut out = Vec::with_capacity(54 + img as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(54 + img).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(w as i32).to_le_bytes());
        out.extend_from_slice(&(h as i32).to_le_bytes()); // bottom-up
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&[0; 24]);
        for y in (0..h).rev() {
            let mut pad = Vec::new();
            for x in 0..w {
                let i = (y as usize * self.width + x as usize) * 4;
                out.extend_from_slice(&[self.pixels[i + 2], self.pixels[i + 1], self.pixels[i]]);
            }
            pad.resize((row - w * 3) as usize, 0);
            out.extend_from_slice(&pad);
        }
        std::fs::write(path, out)
    }
}
