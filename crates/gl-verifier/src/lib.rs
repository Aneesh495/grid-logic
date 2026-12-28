//! `gl-verifier`: Independent direct rule checker, tiny oracle solver, and formal certificate verifier.

pub mod certificate_diff;
pub mod diff_replay;
pub mod direct_checker;
pub mod exhaustive_audit;
pub mod external_bundle;
pub mod holdout_oracle;
pub mod proof_checker;
pub mod tiny_solver;
pub mod trace_replay;

pub use certificate_diff::{
    audit_trace_state_machine, compare_certificate_bundle, infer_bundle_status,
    CertificateBundleDiff, TraceTransitionAudit,
};
pub use diff_replay::{check_multi_certificate_consistency, MultiCertificateConsistency};
pub use direct_checker::{DirectCheckResult, DirectChecker, DirectViolation};
pub use exhaustive_audit::{verify_exhaustive_solution_set, ExhaustiveComparisonReport};
pub use external_bundle::{
    verify_external_submission, ExternalProofSubmission, ExternalVerificationOutcome,
};
pub use holdout_oracle::{evaluate_holdout_case, HoldoutCheckRecord, HoldoutEvidence, HoldoutExpectedStatus};
pub use proof_checker::{CertificateVerifier, VerificationVerdict};
pub use tiny_solver::{TinyOracleResult, TinyOracleSolver};
pub use trace_replay::{replay_trace_checkpoints, TraceReplaySummary};
