//! Adaptive edge-projection gridline detection, ROI quality diagnostics, and cell boundary calibration.

use crate::image_io::LumaImage;
use serde::{Deserialize, Serialize};

/// Pixel bounding box defining a detected square puzzle region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedGridBounds {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    pub size: usize,
    pub avg_cell_width: usize,
    pub avg_cell_height: usize,
}

/// Image quality and geometry diagnostics before glyph classification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridImageDiagnostics {
    pub width: usize,
    pub height: usize,
    pub mean_luma: f64,
    pub contrast_span: u8,
    pub foreground_ratio: f64,
    pub vertical_peak_strength: f64,
    pub horizontal_peak_strength: f64,
    pub uniform_grid_confidence: f64,
    pub warning_notes: Vec<String>,
}

/// Sub-pixel aligned row and column divider coordinates for `size x size` extraction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignedGridMesh {
    pub size: usize,
    pub x_cuts: Vec<usize>,
    pub y_cuts: Vec<usize>,
    pub bounds: DetectedGridBounds,
    pub diagnostics: GridImageDiagnostics,
}

/// Evaluates global luminance statistics and edge density for an input OCR image.
pub fn diagnose_image_quality(img: &LumaImage) -> GridImageDiagnostics {
    if img.pixels.is_empty() || img.width == 0 || img.height == 0 {
        return GridImageDiagnostics {
            width: img.width,
            height: img.height,
            mean_luma: 255.0,
            contrast_span: 0,
            foreground_ratio: 0.0,
            vertical_peak_strength: 0.0,
            horizontal_peak_strength: 0.0,
            uniform_grid_confidence: 0.0,
            warning_notes: vec!["Empty image buffer".to_string()],
        };
    }

    let mut min_p = 255u8;
    let mut max_p = 0u8;
    let mut sum: u64 = 0;
    for &p in &img.pixels {
        if p < min_p {
            min_p = p;
        }
        if p > max_p {
            max_p = p;
        }
        sum += p as u64;
    }

    let n = img.pixels.len() as f64;
    let mean_luma = sum as f64 / n;
    let contrast_span = max_p.saturating_sub(min_p);
    let mid_thresh = min_p.saturating_add(contrast_span / 2).max(120);
    let dark_count = img.pixels.iter().filter(|&&p| p <= mid_thresh).count();
    let foreground_ratio = dark_count as f64 / n;

    let col_proj = vertical_ink_projection(img, mid_thresh);
    let row_proj = horizontal_ink_projection(img, mid_thresh);
    let v_max = col_proj.iter().copied().max().unwrap_or(0) as f64 / img.height.max(1) as f64;
    let h_max = row_proj.iter().copied().max().unwrap_or(0) as f64 / img.width.max(1) as f64;

    let mut warnings = Vec::new();
    if contrast_span < 40 {
        warnings.push("Low image contrast (< 40 luminance levels); adaptive thresholding may noisily binarize.".into());
    }
    if foreground_ratio < 0.005 {
        warnings.push("Very sparse ink detected (< 0.5% pixels); verify puzzle crop.".into());
    } else if foreground_ratio > 0.45 {
        warnings.push("Heavy dark background (> 45% dark pixels); verify lighting or inversion.".into());
    }

    let uniform_conf = ((v_max.min(1.0) + h_max.min(1.0)) * 0.5).clamp(0.0, 1.0);
    GridImageDiagnostics {
        width: img.width,
        height: img.height,
        mean_luma,
        contrast_span,
        foreground_ratio,
        vertical_peak_strength: v_max,
        horizontal_peak_strength: h_max,
        uniform_grid_confidence: uniform_conf,
        warning_notes: warnings,
    }
}

/// Counts dark pixels strictly (`<= thresh`) in every column `0..img.width`.
pub fn vertical_ink_projection(img: &LumaImage, thresh: u8) -> Vec<usize> {
    let mut cols = vec![0usize; img.width];
    for y in 0..img.height {
        let row_off = y * img.width;
        for x in 0..img.width {
            if img.pixels[row_off + x] <= thresh {
                cols[x] += 1;
            }
        }
    }
    cols
}

/// Counts dark pixels (`<= thresh`) in every row `0..img.height`.
pub fn horizontal_ink_projection(img: &LumaImage, thresh: u8) -> Vec<usize> {
    let mut rows = vec![0usize; img.height];
    for y in 0..img.height {
        let row_off = y * img.width;
        let mut cnt = 0usize;
        for x in 0..img.width {
            if img.pixels[row_off + x] <= thresh {
                cnt += 1;
            }
        }
        rows[y] = cnt;
    }
    rows
}

/// Computes an adaptive percentile threshold from global luminance histogram.
pub fn adaptive_otsu_like_threshold(img: &LumaImage) -> u8 {
    let mut hist = [0usize; 256];
    for &p in &img.pixels {
        hist[p as usize] += 1;
    }
    let total = img.pixels.len().max(1) as f64;
    let mut sum_all = 0.0;
    for (i, &c) in hist.iter().enumerate() {
        sum_all += (i as f64) * (c as f64);
    }

    let mut sum_bg = 0.0;
    let mut weight_bg = 0.0;
    let mut max_var = -1.0;
    let mut best_t = 128u8;

    for (t, &c) in hist.iter().enumerate() {
        weight_bg += c as f64;
        if weight_bg == 0.0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }
        sum_bg += (t as f64) * (c as f64);
        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_all - sum_bg) / weight_fg;
        let var_between = weight_bg * weight_fg * (mean_bg - mean_fg) * (mean_bg - mean_fg);
        if var_between > max_var {
            max_var = var_between;
            best_t = t as u8;
        }
    }

    best_t.clamp(60, 210)
}

/// Detects the dominant dark grid bounding box inside `img` and aligns `size + 1` vertical & horizontal cuts.
pub fn calibrate_grid_mesh(img: &LumaImage, size: usize) -> Result<AlignedGridMesh, String> {
    if size < 2 {
        return Err(format!("grid size must be >= 2, got {size}"));
    }
    if img.width < size * 4 || img.height < size * 4 {
        return Err(format!(
            "image {}x{} is too small for {size}x{size} grid",
            img.width, img.height
        ));
    }

    let diagnostics = diagnose_image_quality(img);
    let thresh = adaptive_otsu_like_threshold(img);
    let col_proj = vertical_ink_projection(img, thresh);
    let row_proj = horizontal_ink_projection(img, thresh);

    let min_col_ink = (img.height as f64 * 0.25) as usize;
    let min_row_ink = (img.width as f64 * 0.25) as usize;

    let x0 = col_proj
        .iter()
        .position(|&v| v >= min_col_ink)
        .unwrap_or(0);
    let x1 = col_proj
        .iter()
        .rposition(|&v| v >= min_col_ink)
        .unwrap_or(img.width - 1)
        .max(x0 + size);

    let y0 = row_proj
        .iter()
        .position(|&v| v >= min_row_ink)
        .unwrap_or(0);
    let y1 = row_proj
        .iter()
        .rposition(|&v| v >= min_row_ink)
        .unwrap_or(img.height - 1)
        .max(y0 + size);

    let span_w = (x1 - x0).max(size);
    let span_h = (y1 - y0).max(size);
    let x_cuts = snap_cuts_to_peaks(&col_proj, x0, x1, size, (span_w / (size * 4)).max(1));
    let y_cuts = snap_cuts_to_peaks(&row_proj, y0, y1, size, (span_h / (size * 4)).max(1));

    let bounds = DetectedGridBounds {
        x0,
        y0,
        x1,
        y1,
        size,
        avg_cell_width: span_w / size,
        avg_cell_height: span_h / size,
    };

    Ok(AlignedGridMesh {
        size,
        x_cuts,
        y_cuts,
        bounds,
        diagnostics,
    })
}

fn snap_cuts_to_peaks(
    proj: &[usize],
    start: usize,
    end: usize,
    size: usize,
    search_radius: usize,
) -> Vec<usize> {
    let mut cuts = Vec::with_capacity(size + 1);
    let span = (end - start) as f64;
    for i in 0..=size {
        let nominal = start + ((i as f64 * span) / size as f64).round() as usize;
        let lo = nominal.saturating_sub(search_radius).max(0);
        let hi = (nominal + search_radius).min(proj.len().saturating_sub(1));
        let mut best_pos = nominal.min(proj.len().saturating_sub(1));
        let mut best_val = proj[best_pos];
        for pos in lo..=hi {
            if proj[pos] > best_val {
                best_val = proj[pos];
                best_pos = pos;
            }
        }
        cuts.push(best_pos);
    }
    // Guarantee strictly non-decreasing divider positions
    for i in 1..cuts.len() {
        if cuts[i] <= cuts[i - 1] {
            cuts[i] = (cuts[i - 1] + 1).min(proj.len().saturating_sub(1));
        }
    }
    cuts
}

/// Crops an inset grayscale patch for cell `(row, col)` using an [`AlignedGridMesh`].
pub fn extract_aligned_cell_patch(
    img: &LumaImage,
    mesh: &AlignedGridMesh,
    row: usize,
    col: usize,
    margin_ratio_pct: usize,
) -> Option<LumaImage> {
    if row >= mesh.size || col >= mesh.size {
        return None;
    }
    let lx0 = mesh.x_cuts[col];
    let lx1 = mesh.x_cuts[col + 1];
    let ly0 = mesh.y_cuts[row];
    let ly1 = mesh.y_cuts[row + 1];
    if lx1 <= lx0 + 2 || ly1 <= ly0 + 2 {
        return None;
    }

    let cw = lx1 - lx0;
    let ch = ly1 - ly0;
    let mx = ((cw * margin_ratio_pct) / 100).min(cw / 3);
    let my = ((ch * margin_ratio_pct) / 100).min(ch / 3);

    let sx0 = (lx0 + mx).min(img.width.saturating_sub(1));
    let sx1 = (lx1.saturating_sub(mx)).max(sx0 + 1).min(img.width);
    let sy0 = (ly0 + my).min(img.height.saturating_sub(1));
    let sy1 = (ly1.saturating_sub(my)).max(sy0 + 1).min(img.height);

    let pw = sx1 - sx0;
    let ph = sy1 - sy0;
    let mut patch = LumaImage::white(pw, ph);
    for dy in 0..ph {
        for dx in 0..pw {
            patch.set(dx, dy, img.get(sx0 + dx, sy0 + dy));
        }
    }
    Some(patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_io::render_grid_image;
    use gl_core::{GridDims, PuzzleSpec};

    #[test]
    fn calibrate_mesh_detects_rendered_4x4_grid_and_crops_cells() {
        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
        spec.givens = vec![
            1, 2, 0, 4,
            3, 4, 1, 2,
            0, 1, 4, 3,
            4, 3, 2, 0,
        ];
        let img = render_grid_image(&spec.givens, 4, 48);
        let mesh = calibrate_grid_mesh(&img, 4).unwrap();
        assert_eq!(mesh.x_cuts.len(), 5);
        assert_eq!(mesh.y_cuts.len(), 5);
        assert!(mesh.diagnostics.contrast_span >= 100);

        let patch = extract_aligned_cell_patch(&img, &mesh, 0, 0, 12).unwrap();
        assert!(patch.width >= 20 && patch.height >= 20);
        // Cell (0,0) holds '1', so there should be dark ink pixels in the patch
        assert!(patch.pixels.iter().any(|&p| p < 128));
    }
}
