//! Adaptive Sauvola local thresholding, projection-based grid line peak detection,
//! and topological stroke features for noisy/photographed Sudoku grids.

use crate::image_io::LumaImage;

/// Applies Sauvola adaptive thresholding using integral images in O(width * height) time.
///
/// Effective for unevenly lit or shadowed grid photographs where global Otsu fails.
pub fn sauvola_binarize(img: &LumaImage, window_radius: usize, k: f64) -> Vec<bool> {
    let w = img.width;
    let h = img.height;
    let r = window_radius.max(3);
    let stride = w + 1;

    let mut integral = vec![0.0f64; (w + 1) * (h + 1)];
    let mut integral_sq = vec![0.0f64; (w + 1) * (h + 1)];

    for y in 0..h {
        let mut row_sum = 0.0f64;
        let mut row_sq = 0.0f64;
        for x in 0..w {
            let v = img.pixels[y * w + x] as f64;
            row_sum += v;
            row_sq += v * v;
            integral[(y + 1) * stride + (x + 1)] = integral[y * stride + (x + 1)] + row_sum;
            integral_sq[(y + 1) * stride + (x + 1)] =
                integral_sq[y * stride + (x + 1)] + row_sq;
        }
    }

    let mut out = vec![false; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(r);
        let y1 = (y + r + 1).min(h);
        for x in 0..w {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r + 1).min(w);
            let area = ((x1 - x0) * (y1 - y0)) as f64;
            let sum = integral[y1 * stride + x1]
                - integral[y0 * stride + x1]
                - integral[y1 * stride + x0]
                + integral[y0 * stride + x0];
            let sq = integral_sq[y1 * stride + x1]
                - integral_sq[y0 * stride + x1]
                - integral_sq[y1 * stride + x0]
                + integral_sq[y0 * stride + x0];
            let mean = sum / area;
            let var = (sq / area - mean * mean).max(0.0);
            let std_dev = var.sqrt();
            let thresh = mean * (1.0 + k * (std_dev / 128.0 - 1.0));
            out[y * w + x] = (img.pixels[y * w + x] as f64) <= thresh;
        }
    }
    out
}

/// Estimates `size + 1` grid line positions along X or Y via ink projection peaks.
pub fn refine_grid_line_positions(
    binary: &[bool],
    w: usize,
    h: usize,
    horizontal: bool,
    size: usize,
) -> Vec<usize> {
    let span = if horizontal { h } else { w };
    let cross = if horizontal { w } else { h };
    let mut profile = vec![0usize; span];

    for p in 0..span {
        let mut count = 0usize;
        for q in 0..cross {
            let on = if horizontal {
                binary[p * w + q]
            } else {
                binary[q * w + p]
            };
            if on {
                count += 1;
            }
        }
        profile[p] = count;
    }

    // Locate first and last strong line (> 35% of cross span)
    let threshold = (cross * 35) / 100;
    let first = profile.iter().position(|&v| v >= threshold).unwrap_or(0);
    let last = profile
        .iter()
        .rposition(|&v| v >= threshold)
        .unwrap_or(span.saturating_sub(1));

    let mut lines = Vec::with_capacity(size + 1);
    let total_span = last.saturating_sub(first).max(size);
    for i in 0..=size {
        let approx = first + (i * total_span) / size;
        let win = (total_span / (size * 6)).max(2);
        let lo = approx.saturating_sub(win);
        let hi = (approx + win + 1).min(span);
        let best = (lo..hi).max_by_key(|&pos| profile[pos]).unwrap_or(approx);
        lines.push(best);
    }
    lines
}

/// Extracts simple topological crossing counts (horizontal & vertical stroke transitions)
/// on a `16x16` normalized binary patch for tie-breaking similar digits (e.g. 3 vs 8 vs 9).
pub fn topological_crossings_16x16(patch: &[f32; 256]) -> (usize, usize) {
    let mid_y = 8usize;
    let mid_x = 8usize;
    let mut h_cross = 0usize;
    let mut prev = false;
    for x in 0..16 {
        let on = patch[mid_y * 16 + x] > 0.5;
        if on && !prev {
            h_cross += 1;
        }
        prev = on;
    }

    let mut v_cross = 0usize;
    let mut prev_v = false;
    for y in 0..16 {
        let on = patch[y * 16 + mid_x] > 0.5;
        if on && !prev_v {
            v_cross += 1;
        }
        prev_v = on;
    }
    (h_cross, v_cross)
}
