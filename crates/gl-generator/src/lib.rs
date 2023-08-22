//! `gl-generator`: Seeded verified puzzle generator, difficulty calibrator, and corpus builder.

pub mod builder;
pub mod calibration_stats;
pub mod corpus;
pub mod difficulty;
pub mod holdouts;

pub use builder::{
    generate_connected_jigsaw_regions, generate_puzzle, generate_solved_grid, GenerateConfig,
    GeneratedPuzzle,
};
pub use calibration_stats::{summarize_calibration, CalibrationSummary};
pub use corpus::{
    default_5000_corpus_plan, generate_verified_corpus, CorpusEntrySummary, CorpusManifest,
    CorpusSliceSpec,
};
pub use difficulty::{calibrate_difficulty, DifficultyAssessment, DifficultyBand};
pub use holdouts::{
    curated_holdout_fixtures, synthesize_crosscheck_board, FixtureExpectation, HoldoutFixture,
};
