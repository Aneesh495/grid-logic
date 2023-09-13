//! `gl-ocr`: Optional grid image importer with per-cell editable confidence.

pub mod classifier;
pub mod image_io;
pub mod sauvola;

pub use classifier::{
    recognize_grid, OcrCellPrediction, OcrImportResult, SymbolCandidateScore,
};
pub use image_io::{render_grid_image, LumaImage};
pub use sauvola::{refine_grid_line_positions, sauvola_binarize, topological_crossings_16x16};
