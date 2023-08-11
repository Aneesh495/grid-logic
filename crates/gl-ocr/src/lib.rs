//! `gl-ocr`: Optional grid image importer with per-cell editable confidence.

pub mod classifier;
pub mod image_io;

pub use classifier::{
    recognize_grid, OcrCellPrediction, OcrImportResult, SymbolCandidateScore,
};
pub use image_io::{render_grid_image, LumaImage};
