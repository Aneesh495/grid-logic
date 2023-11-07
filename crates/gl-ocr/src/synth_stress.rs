//! Synthetic image degradation (lighting gradients, Gaussian-like noise, low contrast)
//! and OCR confidence calibration benchmark helpers.

use crate::classifier::recognize_grid;
use crate::image_io::{render_grid_image, LumaImage};
use gl_core::DeterministicRng;
use serde::{Deserialize, Serialize};

/// Calibration metrics measuring OCR accuracy vs flagged-review rate under image noise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrCalibrationMetrics {
    pub total_cells: usize,
    pub exact_matches: usize,
    pub auto_accepted_correct: usize,
    pub auto_accepted_incorrect: usize,
    pub flagged_for_review: usize,
    pub accuracy: f32,
}

/// Applies deterministic illumination gradient and salt-and-pepper/additive noise to `img`.
pub fn degrade_image(img: &LumaImage, seed: u64, noise_amplitude: u8, gradient: i16) -> LumaImage {
    let mut rng = DeterministicRng::from_seed(seed);
    let mut out = img.clone();
    for y in 0..img.height {
        let g_bias = ((y as i32 * gradient as i32) / img.height.max(1) as i32) as i16;
        for x in 0..img.width {
            let base = img.get(x, y) as i16;
            let delta = if noise_amplitude > 0 {
                (rng.gen_range((noise_amplitude as usize) * 2 + 1) as i16) - (noise_amplitude as i16)
            } else {
                0
            };
            let v = (base + g_bias + delta).clamp(0, 255) as u8;
            out.set(x, y, v);
        }
    }
    out
}

/// Benchmarks OCR predictions against ground truth `givens` on synthetically degraded images.
pub fn benchmark_ocr_under_noise(
    givens: &[u16],
    size: usize,
    seed: u64,
    noise_amplitude: u8,
    threshold: f32,
) -> Result<OcrCalibrationMetrics, String> {
    let clean = render_grid_image(givens, size, 44);
    let noisy = degrade_image(&clean, seed, noise_amplitude, -35);
    let res = recognize_grid(&noisy, size, threshold)?;

    let mut exact_matches = 0usize;
    let mut auto_accepted_correct = 0usize;
    let mut auto_accepted_incorrect = 0usize;
    let mut flagged_for_review = 0usize;

    for cell in &res.cells {
        let expected = givens[cell.cell_index];
        let ok = cell.predicted_symbol == expected;
        if ok {
            exact_matches += 1;
        }
        if cell.requires_review {
            flagged_for_review += 1;
        } else if ok {
            auto_accepted_correct += 1;
        } else {
            auto_accepted_incorrect += 1;
        }
    }

    let total_cells = res.cells.len().max(1);
    Ok(OcrCalibrationMetrics {
        total_cells,
        exact_matches,
        auto_accepted_correct,
        auto_accepted_incorrect,
        flagged_for_review,
        accuracy: exact_matches as f32 / total_cells as f32,
    })
}
