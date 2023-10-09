//! Bilinear perspective grid rectification and skew-angle estimation for OCR image preprocessing.

use crate::image_io::LumaImage;
use crate::sauvola::sauvola_binarize;

/// Four corner coordinates `(x, y)` in clockwise order: TL, TR, BR, BL.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridQuad {
    pub tl: (f64, f64),
    pub tr: (f64, f64),
    pub br: (f64, f64),
    pub bl: (f64, f64),
}

/// Applies bilinear quadrilateral sampling to warp `quad` from `src` into a square
/// `out_size x out_size` rectified grayscale [`LumaImage`].
pub fn warp_quad_to_square(src: &LumaImage, quad: GridQuad, out_size: usize) -> LumaImage {
    let out_size = out_size.max(32);
    let mut out = LumaImage::white(out_size, out_size);
    let denom = (out_size - 1) as f64;

    for y in 0..out_size {
        let v = y as f64 / denom;
        for x in 0..out_size {
            let u = x as f64 / denom;
            // Bilinear blend across quad corners
            let sx = (1.0 - u) * (1.0 - v) * quad.tl.0
                + u * (1.0 - v) * quad.tr.0
                + u * v * quad.br.0
                + (1.0 - u) * v * quad.bl.0;
            let sy = (1.0 - u) * (1.0 - v) * quad.tl.1
                + u * (1.0 - v) * quad.tr.1
                + u * v * quad.br.1
                + (1.0 - u) * v * quad.bl.1;
            let sample = sample_bilinear(src, sx, sy);
            out.set(x, y, sample);
        }
    }
    out
}

fn sample_bilinear(img: &LumaImage, x: f64, y: f64) -> u8 {
    if x < 0.0 || y < 0.0 || x >= (img.width as f64 - 1.0) || y >= (img.height as f64 - 1.0) {
        let cx = x.round().clamp(0.0, (img.width.saturating_sub(1)) as f64) as usize;
        let cy = y.round().clamp(0.0, (img.height.saturating_sub(1)) as f64) as usize;
        return img.get(cx, cy);
    }
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let dx = x - x0 as f64;
    let dy = y - y0 as f64;

    let p00 = img.get(x0, y0) as f64;
    let p10 = img.get(x0 + 1, y0) as f64;
    let p01 = img.get(x0, y0 + 1) as f64;
    let p11 = img.get(x0 + 1, y0 + 1) as f64;

    let top = p00 * (1.0 - dx) + p10 * dx;
    let bot = p01 * (1.0 - dx) + p11 * dx;
    (top * (1.0 - dy) + bot * dy).round().clamp(0.0, 255.0) as u8
}

/// Searches small deskew rotation angles (`-4.0..=+4.0` degrees) and returns the angle
/// maximizing horizontal projection peak sharpness (aligned grid lines).
pub fn estimate_skew_angle_deg(img: &LumaImage) -> f64 {
    let bin = sauvola_binarize(img, 12, 0.25);
    let w = img.width;
    let h = img.height;
    let cx = w as f64 / 2.0;
    let cy = h as f64 / 2.0;

    let mut best_angle = 0.0f64;
    let mut best_score = -1.0f64;

    for step in -8..=8 {
        let deg = step as f64 * 0.5;
        let rad = deg.to_radians();
        let sin_a = rad.sin();
        let cos_a = rad.cos();

        let mut row_hist = vec![0.0f64; h];
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                if bin[y * w + x] {
                    let ny = ((x as f64 - cx) * sin_a + (y as f64 - cy) * cos_a + cy).round();
                    if ny >= 0.0 && (ny as usize) < h {
                        row_hist[ny as usize] += 1.0;
                    }
                }
            }
        }
        // Variance of row histogram peaks sharply when grid lines are horizontal
        let mean: f64 = row_hist.iter().sum::<f64>() / h as f64;
        let var: f64 = row_hist.iter().map(|&v| (v - mean) * (v - mean)).sum();
        if var > best_score {
            best_score = var;
            best_angle = deg;
        }
    }
    best_angle
}
