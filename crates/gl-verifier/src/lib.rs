//! `gl-verifier`: Independent direct rule checker, tiny oracle solver, and formal certificate verifier.

pub mod direct_checker;
pub mod holdout_oracle;
pub mod proof_checker;
pub mod tiny_solver;
pub mod trace_replay;

pub use direct_checker::{DirectCheckResult, DirectChecker, DirectViolation};
pub use holdout_oracle::{evaluate_holdout_case, HoldoutCheckRecord, HoldoutExpectedStatus};
pub use proof_checker::{CertificateVerifier, VerificationVerdict};
pub use tiny_solver::{TinyOracleResult, TinyOracleSolver};
pub use trace_replay::{replay_trace_checkpoints, TraceReplaySummary};
