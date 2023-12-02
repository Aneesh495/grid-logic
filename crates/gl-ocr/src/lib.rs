//! `gl-ocr`: Optional grid image importer with per-cell editable confidence.

pub mod classifier;
pub mod grid_detector;
pub mod image_io;
pub mod perspective_warp;
pub mod sauvola;
pub mod synth_stress;

pub use classifier::{
    recognize_grid, OcrCellPrediction, OcrImportResult, SymbolCandidateScore,
};
pub use grid_detector::{
    adaptive_otsu_like_threshold, calibrate_grid_mesh, diagnose_image_quality,
    extract_aligned_cell_patch, horizontal_ink_projection, vertical_ink_projection,
    AlignedGridMesh, DetectedGridBounds, GridImageDiagnostics,
};
pub use image_io::{render_grid_image, LumaImage};
pub use perspective_warp::{estimate_skew_angle_deg, warp_quad_to_square, GridQuad};
pub use sauvola::{refine_grid_line_positions, sauvola_binarize, topological_crossings_16x16};
pub use synth_stress::{benchmark_ocr_under_noise, degrade_image, OcrCalibrationMetrics};
