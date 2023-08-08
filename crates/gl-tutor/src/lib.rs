//! `gl-tutor`: Human-readable deduction tutor implementing replayable local logic steps.

pub mod basic;
pub mod chains;
pub mod engine;
pub mod fish_wings;
pub mod model;
pub mod variants;

pub use engine::{HumanTutor, TutorReport};
pub use model::{
    BifurcationAdvice, CandidateElimination, CellPlacement, DeductionStep, InferenceLink,
    TechniqueKind, TechniqueTier, TutorBoard, TutorStatus,
};
