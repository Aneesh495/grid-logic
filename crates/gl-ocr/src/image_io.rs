//! Grayscale image decoding (PNG, PGM/PPM) and crisp synthetic puzzle rendering for OCR testing.

use gl_core::{CoreError, CoreResult};
use std::io::Cursor;

/// Normalized 8-bit grayscale image (`0` = black ink, `255` = white paper).
#[derive(Debug, Clone)]
pub struct LumaImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl LumaImage {
    /// Creates a white canvas.
    pub fn white(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![255; width * height],
        }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.pixels[y * self.width + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, val: u8) {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x] = val;
        }
    }

    /// Decodes PNG or Netpbm (PGM P2/P5, PPM P3/P6) bytes into a grayscale [`LumaImage`].
    pub fn decode_bytes(bytes: &[u8]) -> CoreResult<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Self::decode_png(bytes);
        }
        if bytes.starts_with(b"P5") || bytes.starts_with(b"P6") || bytes.starts_with(b"P2") {
            return Self::decode_pnm(bytes);
        }
        Err(CoreError::Codec(
            "unsupported image format (expected PNG or PGM/PPM)".into(),
        ))
    }

    fn decode_png(bytes: &[u8]) -> CoreResult<Self> {
        let decoder = png::Decoder::new(Cursor::new(bytes));
        let mut reader = decoder
            .read_info()
            .map_err(|e| CoreError::Codec(format!("PNG header error: {e}")))?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader
            .next_frame(&mut buf)
            .map_err(|e| CoreError::Codec(format!("PNG frame error: {e}")))?;
        let w = info.width as usize;
        let h = info.height as usize;
        let data = &buf[..info.buffer_size()];
        let mut pixels = Vec::with_capacity(w * h);

        match info.color_type {
            png::ColorType::Grayscale => {
                pixels.extend_from_slice(&data[..w * h]);
            }
            png::ColorType::GrayscaleAlpha => {
                for ch in data.chunks_exact(2) {
                    let g = ch[0] as u16;
                    let a = ch[1] as u16;
                    let blended = (g * a + 255 * (255 - a)) / 255;
                    pixels.push(blended as u8);
                }
            }
            png::ColorType::Rgb => {
                for ch in data.chunks_exact(3) {
                    let y = (77 * ch[0] as u32 + 150 * ch[1] as u32 + 29 * ch[2] as u32) >> 8;
                    pixels.push(y as u8);
                }
            }
            png::ColorType::Rgba => {
                for ch in data.chunks_exact(4) {
                    let y = (77 * ch[0] as u32 + 150 * ch[1] as u32 + 29 * ch[2] as u32) >> 8;
                    let a = ch[3] as u32;
                    let blended = (y * a + 255 * (255 - a)) / 255;
                    pixels.push(blended as u8);
                }
            }
            png::ColorType::Indexed => {
                return Err(CoreError::Codec(
                    "indexed-palette PNGs are not directly supported; convert to RGB/Grayscale".into(),
                ));
            }
        }
        Ok(Self {
            width: w,
            height: h,
            pixels,
        })
    }

    fn decode_pnm(bytes: &[u8]) -> CoreResult<Self> {
        let mut idx = 0usize;
        let next_tok = |pos: &mut usize| -> Option<String> {
            while *pos < bytes.len() {
                if bytes[*pos] == b'#' {
                    while *pos < bytes.len() && bytes[*pos] != b'\n' {
                        *pos += 1;
                    }
                } else if bytes[*pos].is_ascii_whitespace() {
                    *pos += 1;
                } else {
                    break;
                }
            }
            if *pos >= bytes.len() {
                return None;
            }
            let start = *pos;
            while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() {
                *pos += 1;
            }
            Some(String::from_utf8_lossy(&bytes[start..*pos]).to_string())
        };

        let magic = next_tok(&mut idx).ok_or_else(|| CoreError::Codec("missing PNM magic".into()))?;
        let w: usize = next_tok(&mut idx)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| CoreError::Codec("invalid PNM width".into()))?;
        let h: usize = next_tok(&mut idx)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| CoreError::Codec("invalid PNM height".into()))?;
        let _maxval: usize = next_tok(&mut idx)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| CoreError::Codec("invalid PNM maxval".into()))?;
        if idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let rest = &bytes[idx..];
        let mut pixels = Vec::with_capacity(w * h);
        match magic.as_str() {
            "P5" => {
                if rest.len() < w * h {
                    return Err(CoreError::Codec("truncated P5 PGM".into()));
                }
                pixels.extend_from_slice(&rest[..w * h]);
            }
            "P6" => {
                if rest.len() < w * h * 3 {
                    return Err(CoreError::Codec("truncated P6 PPM".into()));
                }
                for ch in rest[..w * h * 3].chunks_exact(3) {
                    let y = (77 * ch[0] as u32 + 150 * ch[1] as u32 + 29 * ch[2] as u32) >> 8;
                    pixels.push(y as u8);
                }
            }
            "P2" => {
                let text = String::from_utf8_lossy(rest);
                for tok in text.split_whitespace().take(w * h) {
                    let v: u8 = tok
                        .parse()
                        .map_err(|_| CoreError::Codec("invalid P2 pixel".into()))?;
                    pixels.push(v);
                }
                if pixels.len() != w * h {
                    return Err(CoreError::Codec("truncated P2 PGM".into()));
                }
            }
            _ => return Err(CoreError::Codec(format!("unsupported PNM magic {magic}"))),
        }
        Ok(Self {
            width: w,
            height: h,
            pixels,
        })
    }

    /// Encodes the grayscale image to PNG bytes.
    pub fn encode_png(&self) -> CoreResult<Vec<u8>> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|e| CoreError::Codec(e.to_string()))?;
            writer
                .write_image_data(&self.pixels)
                .map_err(|e| CoreError::Codec(e.to_string()))?;
        }
        Ok(out)
    }
}

/// 5x7 crisp bitmap font patterns for digits `1..=9` and letters `A..=G` (covering up to 16x16).
pub fn glyph_bitmap_5x7(symbol: u16) -> Option<[u8; 7]> {
    match symbol {
        1 => Some([
            0b00100,
            0b01100,
            0b00100,
            0b00100,
            0b00100,
            0b00100,
            0b01110,
        ]),
        2 => Some([
            0b01110,
            0b10001,
            0b00001,
            0b00110,
            0b01000,
            0b10000,
            0b11111,
        ]),
        3 => Some([
            0b11110,
            0b00001,
            0b00001,
            0b01110,
            0b00001,
            0b00001,
            0b11110,
        ]),
        4 => Some([
            0b00010,
            0b00110,
            0b01010,
            0b10010,
            0b11111,
            0b00010,
            0b00010,
        ]),
        5 => Some([
            0b11111,
            0b10000,
            0b11110,
            0b00001,
            0b00001,
            0b10001,
            0b01110,
        ]),
        6 => Some([
            0b01110,
            0b10000,
            0b10000,
            0b11110,
            0b10001,
            0b10001,
            0b01110,
        ]),
        7 => Some([
            0b11111,
            0b00001,
            0b00010,
            0b00100,
            0b01000,
            0b01000,
            0b01000,
        ]),
        8 => Some([
            0b01110,
            0b10001,
            0b10001,
            0b01110,
            0b10001,
            0b10001,
            0b01110,
        ]),
        9 => Some([
            0b01110,
            0b10001,
            0b10001,
            0b01111,
            0b00001,
            0b00001,
            0b01110,
        ]),
        10 => Some([
            0b01110,
            0b10001,
            0b10001,
            0b11111,
            0b10001,
            0b10001,
            0b10001,
        ]),
        11 => Some([
            0b11110,
            0b10001,
            0b10001,
            0b11110,
            0b10001,
            0b10001,
            0b11110,
        ]),
        12 => Some([
            0b01111,
            0b10000,
            0b10000,
            0b10000,
            0b10000,
            0b10000,
            0b01111,
        ]),
        13 => Some([
            0b11110,
            0b10001,
            0b10001,
            0b10001,
            0b10001,
            0b10001,
            0b11110,
        ]),
        14 => Some([
            0b11111,
            0b10000,
            0b10000,
            0b11110,
            0b10000,
            0b10000,
            0b11111,
        ]),
        15 => Some([
            0b11111,
            0b10000,
            0b10000,
            0b11110,
            0b10000,
            0b10000,
            0b10000,
        ]),
        16 => Some([
            0b01110,
            0b10001,
            0b10000,
            0b10111,
            0b10001,
            0b10001,
            0b01111,
        ]),
        _ => None,
    }
}

/// Renders a puzzle grid into a clean grayscale image with grid lines for OCR calibration and testing.
pub fn render_grid_image(givens: &[u16], size: usize, cell_px: usize) -> LumaImage {
    let margin = 16usize;
    let board_px = size * cell_px;
    let total = board_px + margin * 2;
    let mut img = LumaImage::white(total, total);

    // Draw grid lines
    for i in 0..=size {
        let pos = margin + i * cell_px;
        let thick = if i == 0 || i == size || i % 3 == 0 {
            2
        } else {
            1
        };
        for d in 0..thick {
            for t in margin..=(margin + board_px) {
                img.set(pos.saturating_sub(d / 2) + (d % 2), t, 30);
                img.set(t, pos.saturating_sub(d / 2) + (d % 2), 30);
            }
        }
    }

    // Draw glyph bitmaps scaled cleanly inside each cell
    let scale = (cell_px / 10).max(2);
    let gw = 5 * scale;
    let gh = 7 * scale;
    for r in 0..size {
        for c in 0..size {
            let sym = givens[r * size + c];
            if sym == 0 {
                continue;
            }
            if let Some(bm) = glyph_bitmap_5x7(sym) {
                let x0 = margin + c * cell_px + (cell_px.saturating_sub(gw)) / 2;
                let y0 = margin + r * cell_px + (cell_px.saturating_sub(gh)) / 2;
                for (row_idx, &bits) in bm.iter().enumerate() {
                    for col_idx in 0..5 {
                        if (bits & (1 << (4 - col_idx))) != 0 {
                            for dy in 0..scale {
                                for dx in 0..scale {
                                    img.set(
                                        x0 + col_idx * scale + dx,
                                        y0 + row_idx * scale + dy,
                                        15,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    img
}
