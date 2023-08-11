//! Grid boundary detection, cell slicing, normalized template classification, and editable confidence.

use crate::image_io::{glyph_bitmap_5x7, LumaImage};
use gl_core::{GridDims, PuzzleSpec};
use serde::{Deserialize, Serialize};

/// Single candidate alternative returned by the cell OCR classifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolCandidateScore {
    pub symbol: u16,
    pub confidence: f32,
}

/// OCR prediction for a single cell, supporting user override and confidence editing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrCellPrediction {
    pub cell_index: usize,
    pub row: usize,
    pub col: usize,
    pub predicted_symbol: u16,
    pub confidence: f32,
    pub requires_review: bool,
    pub alternatives: Vec<SymbolCandidateScore>,
    pub user_override: Option<u16>,
    pub user_confidence: Option<f32>,
}

/// Complete editable OCR import bundle produced from a grid image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrImportResult {
    pub size: usize,
    pub image_width: usize,
    pub image_height: usize,
    pub detected_bbox: [usize; 4],
    pub auto_accept_threshold: f32,
    pub cells: Vec<OcrCellPrediction>,
    pub low_confidence_indices: Vec<usize>,
}

impl OcrImportResult {
    /// Applies a manual symbol edit and optional confidence override to a cell.
    pub fn set_cell_override(&mut self, cell_index: usize, symbol: u16, confidence: Option<f32>) {
        if let Some(cell) = self.cells.get_mut(cell_index) {
            cell.user_override = Some(symbol);
            cell.user_confidence = confidence;
            cell.requires_review = confidence.unwrap_or(1.0) < self.auto_accept_threshold;
        }
        self.low_confidence_indices = self
            .cells
            .iter()
            .filter(|c| c.requires_review)
            .map(|c| c.cell_index)
            .collect();
    }

    /// Converts the reviewed OCR predictions into a [`PuzzleSpec`].
    pub fn to_puzzle_spec(&self, dims: GridDims) -> PuzzleSpec {
        let mut spec = PuzzleSpec::new_classic(dims);
        for cell in &self.cells {
            if cell.cell_index < spec.givens.len() {
                spec.givens[cell.cell_index] = cell.user_override.unwrap_or(cell.predicted_symbol);
            }
        }
        spec.ensure_id();
        spec
    }
}

/// Runs grid detection and normalized symbol classification on `img` for a `size x size` puzzle.
pub fn recognize_grid(
    img: &LumaImage,
    size: usize,
    auto_accept_threshold: f32,
) -> Result<OcrImportResult, String> {
    if size < 2 || size > 16 {
        return Err("OCR import supports grid sizes 2..=16".into());
    }
    if img.width < size * 8 || img.height < size * 8 {
        return Err("image resolution is too low for grid slicing".into());
    }

    // 1. Binarize using Otsu threshold (inclusive `<=`, plus midpoint safeguard for gray grid lines)
    let otsu = compute_otsu_threshold(&img.pixels);
    let thresh = otsu.max(128);
    let binary: Vec<bool> = img.pixels.iter().map(|&p| p <= thresh).collect();

    // 2. Locate grid bounding box via row/col ink density projections
    let bbox = detect_grid_bbox(&binary, img.width, img.height);
    let [x0, y0, x1, y1] = bbox;
    let bw = (x1 - x0).max(size);
    let bh = (y1 - y0).max(size);

    let templates = build_normalized_templates(size);
    let mut cells = Vec::with_capacity(size * size);
    let mut low_confidence_indices = Vec::new();

    for r in 0..size {
        for c in 0..size {
            let idx = r * size + c;
            let cx0 = x0 + (c * bw) / size;
            let cx1 = x0 + ((c + 1) * bw) / size;
            let cy0 = y0 + (r * bh) / size;
            let cy1 = y0 + ((r + 1) * bh) / size;

            // Trim 14% inset from each cell edge to skip grid borders
            let pad_x = ((cx1 - cx0) / 7).max(1);
            let pad_y = ((cy1 - cy0) / 7).max(1);
            let ix0 = (cx0 + pad_x).min(cx1);
            let ix1 = cx1.saturating_sub(pad_x).max(ix0);
            let iy0 = (cy0 + pad_y).min(cy1);
            let iy1 = cy1.saturating_sub(pad_y).max(iy0);

            let (predicted_symbol, confidence, alternatives) =
                classify_cell_region(&binary, img.width, ix0, iy0, ix1, iy1, &templates);

            let requires_review = confidence < auto_accept_threshold;
            if requires_review {
                low_confidence_indices.push(idx);
            }

            cells.push(OcrCellPrediction {
                cell_index: idx,
                row: r,
                col: c,
                predicted_symbol,
                confidence,
                requires_review,
                alternatives,
                user_override: None,
                user_confidence: None,
            });
        }
    }

    Ok(OcrImportResult {
        size,
        image_width: img.width,
        image_height: img.height,
        detected_bbox: bbox,
        auto_accept_threshold,
        cells,
        low_confidence_indices,
    })
}

fn compute_otsu_threshold(pixels: &[u8]) -> u8 {
    let mut hist = [0u64; 256];
    for &p in pixels {
        hist[p as usize] += 1;
    }
    let total = pixels.len() as f64;
    let mut sum_all = 0.0;
    for (i, &c) in hist.iter().enumerate() {
        sum_all += (i as f64) * (c as f64);
    }

    let mut sum_bg = 0.0;
    let mut w_bg = 0.0;
    let mut max_var = -1.0;
    let mut best_t = 128u8;

    for (t, &c) in hist.iter().enumerate() {
        w_bg += c as f64;
        if w_bg == 0.0 {
            continue;
        }
        let w_fg = total - w_bg;
        if w_fg == 0.0 {
            break;
        }
        sum_bg += (t as f64) * (c as f64);
        let m_bg = sum_bg / w_bg;
        let m_fg = (sum_all - sum_bg) / w_fg;
        let var = w_bg * w_fg * (m_bg - m_fg) * (m_bg - m_fg);
        if var > max_var {
            max_var = var;
            best_t = t as u8;
        }
    }
    best_t
}

fn detect_grid_bbox(binary: &[bool], w: usize, h: usize) -> [usize; 4] {
    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    for y in 0..h {
        for x in 0..w {
            if binary[y * w + x] {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        [0, 0, w, h]
    } else {
        [min_x, min_y, max_x + 1, max_y + 1]
    }
}

fn build_normalized_templates(size: usize) -> Vec<(u16, [f32; 256])> {
    let mut out = Vec::new();
    for sym in 1..=(size as u16) {
        if let Some(bm) = glyph_bitmap_5x7(sym) {
            let mut min_x = 5usize;
            let mut max_x = 0usize;
            let mut min_y = 7usize;
            let mut max_y = 0usize;
            for (y, &row_bits) in bm.iter().enumerate() {
                for x in 0..5 {
                    if (row_bits & (1 << (4 - x))) != 0 {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            let gw = (max_x - min_x + 1).max(1);
            let gh = (max_y - min_y + 1).max(1);
            let mut patch = [0.0f32; 256];
            for py in 0..16 {
                let sy = min_y + (py * gh) / 16;
                for px in 0..16 {
                    let sx = min_x + (px * gw) / 16;
                    let on = (bm[sy] & (1 << (4 - sx))) != 0;
                    patch[py * 16 + px] = if on { 1.0 } else { 0.0 };
                }
            }
            out.push((sym, patch));
        }
    }
    out
}

fn classify_cell_region(
    binary: &[bool],
    stride: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    templates: &[(u16, [f32; 256])],
) -> (u16, f32, Vec<SymbolCandidateScore>) {
    let area = (x1 - x0) * (y1 - y0);
    if area == 0 {
        return (0, 0.99, Vec::new());
    }

    let mut min_x = x1;
    let mut max_x = x0;
    let mut min_y = y1;
    let mut max_y = y0;
    let mut ink_count = 0usize;

    for y in y0..y1 {
        for x in x0..x1 {
            if binary[y * stride + x] {
                ink_count += 1;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    let ink_ratio = ink_count as f32 / area as f32;
    if ink_ratio < 0.015 || min_x > max_x || min_y > max_y {
        let conf = (1.0 - ink_ratio * 20.0).clamp(0.75, 0.99);
        return (0, conf, vec![SymbolCandidateScore { symbol: 0, confidence: conf }]);
    }

    // Normalize ink bounding box to 16x16 patch
    let gw = (max_x - min_x + 1).max(1);
    let gh = (max_y - min_y + 1).max(1);
    let mut patch = [0.0f32; 256];
    for py in 0..16 {
        let sy = min_y + (py * gh) / 16;
        for px in 0..16 {
            let sx = min_x + (px * gw) / 16;
            patch[py * 16 + px] = if binary[sy * stride + sx] { 1.0 } else { 0.0 };
        }
    }

    let mut scores: Vec<(u16, f32)> = templates
        .iter()
        .map(|(sym, tmpl)| (*sym, cosine_similarity(&patch, tmpl)))
        .collect();
    scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    if scores.is_empty() {
        return (0, 0.5, Vec::new());
    }

    // Calibrate confidence from softmax over scaled cosine similarities
    let max_sim = scores[0].1;
    let exps: Vec<f32> = scores.iter().map(|(_, s)| ((s - max_sim) * 8.0).exp()).collect();
    let sum_exp: f32 = exps.iter().sum();
    let alternatives: Vec<SymbolCandidateScore> = scores
        .iter()
        .zip(exps.iter())
        .take(3)
        .map(|((sym, _), &e)| SymbolCandidateScore {
            symbol: *sym,
            confidence: (e / sum_exp).clamp(0.0, 1.0),
        })
        .collect();

    let top_sym = alternatives[0].symbol;
    let top_conf = (alternatives[0].confidence * max_sim.clamp(0.4, 1.0)).clamp(0.05, 0.99);
    (top_sym, top_conf, alternatives)
}

fn cosine_similarity(a: &[f32; 256], b: &[f32; 256]) -> f32 {
    let mean_a: f32 = a.iter().sum::<f32>() / 256.0;
    let mean_b: f32 = b.iter().sum::<f32>() / 256.0;
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for i in 0..256 {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        dot += da * db;
        na += da * da;
        nb += db * db;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        (dot / (na.sqrt() * nb.sqrt())).max(0.0)
    }
}
