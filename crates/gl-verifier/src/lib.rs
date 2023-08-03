//! `gl-verifier`: Independent direct rule checker, tiny oracle solver, and formal certificate verifier.

pub mod direct_checker;
pub mod proof_checker;
pub mod tiny_solver;

pub use direct_checker::{DirectCheckResult, DirectChecker, DirectViolation};
pub use proof_checker::{CertificateVerifier, VerificationVerdict};
pub use tiny_solver::{TinyOracleResult, TinyOracleSolver};
