//! `gl-tutor`: Human-readable deduction tutor implementing replayable local logic steps.

pub mod aic;
pub mod als;
pub mod audit;
pub mod basic;
pub mod chains;
pub mod coloring_3d_medusa;
pub mod difficulty_explain;
pub mod engine;
pub mod finned_swordfish;
pub mod fish_wings;
pub mod grouped_aic;
pub mod hidden_fish_wings;
pub mod killer_advanced;
pub mod model;
pub mod sue_de_coq;
pub mod uniqueness_patterns;
pub mod variants;

pub use audit::replay_and_verify_tutor_steps;
pub use difficulty_explain::{summarize_tutor_report, TutorNarrativeSummary};
pub use engine::{HumanTutor, TutorReport};
pub use hidden_fish_wings::{
    find_remote_pairs, find_sashimi_x_wing, find_skyscraper, find_two_string_kite,
};
pub use model::{
    BifurcationAdvice, CandidateElimination, CellPlacement, DeductionStep, InferenceLink,
    TechniqueKind, TechniqueTier, TutorBoard, TutorStatus,
};
