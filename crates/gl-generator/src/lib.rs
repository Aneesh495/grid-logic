//! `gl-generator`: Seeded verified puzzle generator, difficulty calibrator, and corpus builder.

pub mod builder;
pub mod corpus;
pub mod difficulty;

pub use builder::{
    generate_connected_jigsaw_regions, generate_puzzle, generate_solved_grid, GenerateConfig,
    GeneratedPuzzle,
};
pub use corpus::{
    default_5000_corpus_plan, generate_verified_corpus, CorpusEntrySummary, CorpusManifest,
    CorpusSliceSpec,
};
pub use difficulty::{calibrate_difficulty, DifficultyAssessment, DifficultyBand};
