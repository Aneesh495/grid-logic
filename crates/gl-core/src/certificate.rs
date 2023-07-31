//! Typed proof traces and separate certificates for existence, count, uniqueness, and UNSAT.

use crate::budget::TerminationReason;
use crate::spec::{hex_encode, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Coarse outcome classification reported by solvers and verified by `gl-verifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolveStatus {
    Unique,
    Multiple,
    Unsat,
    BudgetExceeded,
    Cancelled,
    InvalidSpec,
}

/// Solver backend identifier recorded in certificates and benchmarks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolverBackend {
    ExactCoverDlx,
    CdclSat,
    CpTrail,
    TinyOracle,
    External,
}

/// Typed checkpoint labels inside a solver proof trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointLabel {
    InitPropagation,
    PropagateFixpoint,
    BranchSelect,
    BranchStep,
    Conflict,
    Backtrack,
    Restart,
    SolutionWitness,
    BlockedWitness,
    BranchExhausted,
    BudgetStop,
}

/// Single step recorded in a solver proof trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceCheckpoint {
    pub step_id: u64,
    pub depth: u32,
    pub label: CheckpointLabel,
    pub cell: Option<usize>,
    pub value: Option<u16>,
    pub detail: String,
    pub state_digest: String,
}

/// Coverage summary for conflict and branch points in a proof trace.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProofCoverage {
    pub total_checkpoints: u64,
    pub branch_points: u64,
    pub conflict_points: u64,
    pub exhausted_branches: u64,
    pub max_depth: u32,
    pub truncated: bool,
}

/// Replayable proof trace emitted for uniqueness, count-exhaustion, and UNSAT proofs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofTrace {
    pub schema_version: String,
    pub puzzle_hash: String,
    pub backend: SolverBackend,
    pub blocked_solutions: Vec<Vec<u16>>,
    pub checkpoints: Vec<TraceCheckpoint>,
    pub coverage: ProofCoverage,
    pub trace_hash: String,
}

impl ProofTrace {
    /// Finalizes `trace_hash` over the trace contents.
    pub fn seal(&mut self) {
        self.trace_hash = String::new();
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        self.trace_hash = hex_encode(&hasher.finalize());
    }

    /// Recomputes the expected `trace_hash` without mutating `self`.
    pub fn compute_hash(&self) -> String {
        let mut copy = self.clone();
        copy.trace_hash = String::new();
        let bytes = serde_json::to_vec(&copy).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex_encode(&hasher.finalize())
    }
}

/// Execution telemetry recorded with every solver run.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SolveStats {
    pub backend: Option<SolverBackend>,
    pub elapsed_ms: u64,
    pub nodes: u64,
    pub conflicts: u64,
    pub propagations: u64,
    pub peak_estimated_bytes: usize,
    pub termination: Option<TerminationReason>,
}

/// Certificate proving that at least one valid solution exists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExistenceCertificate {
    pub schema_version: String,
    pub puzzle_hash: String,
    pub backend: SolverBackend,
    pub solution: Vec<u16>,
    pub stats: SolveStats,
    pub cert_hash: String,
}

impl ExistenceCertificate {
    pub fn new(
        puzzle_hash: String,
        backend: SolverBackend,
        solution: Vec<u16>,
        stats: SolveStats,
    ) -> Self {
        let mut cert = Self {
            schema_version: SCHEMA_VERSION.to_string(),
            puzzle_hash,
            backend,
            solution,
            stats,
            cert_hash: String::new(),
        };
        cert.cert_hash = cert.compute_hash();
        cert
    }

    pub fn compute_hash(&self) -> String {
        let mut copy = self.clone();
        copy.cert_hash = String::new();
        let bytes = serde_json::to_vec(&copy).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex_encode(&hasher.finalize())
    }
}

/// Certificate proving either exact count (`exhaustive == true`) or lower bound up to `limit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountCertificate {
    pub schema_version: String,
    pub puzzle_hash: String,
    pub backend: SolverBackend,
    pub limit: usize,
    pub count: usize,
    pub exhaustive: bool,
    pub witnesses: Vec<Vec<u16>>,
    pub exhaustion_trace: Option<ProofTrace>,
    pub stats: SolveStats,
    pub cert_hash: String,
}

impl CountCertificate {
    pub fn compute_hash(&self) -> String {
        let mut copy = self.clone();
        copy.cert_hash = String::new();
        let bytes = serde_json::to_vec(&copy).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex_encode(&hasher.finalize())
    }
}

/// Certificate proving a puzzle has a unique solution via witness + blocked-solution UNSAT proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniquenessCertificate {
    pub schema_version: String,
    pub puzzle_hash: String,
    pub backend: SolverBackend,
    pub solution: Vec<u16>,
    pub blocked_search_trace: ProofTrace,
    pub stats: SolveStats,
    pub cert_hash: String,
}

impl UniquenessCertificate {
    pub fn compute_hash(&self) -> String {
        let mut copy = self.clone();
        copy.cert_hash = String::new();
        let bytes = serde_json::to_vec(&copy).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex_encode(&hasher.finalize())
    }
}

/// Certificate proving a puzzle specification has zero valid solutions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsatisfiabilityCertificate {
    pub schema_version: String,
    pub puzzle_hash: String,
    pub backend: SolverBackend,
    pub unsat_trace: ProofTrace,
    pub stats: SolveStats,
    pub cert_hash: String,
}

impl UnsatisfiabilityCertificate {
    pub fn compute_hash(&self) -> String {
        let mut copy = self.clone();
        copy.cert_hash = String::new();
        let bytes = serde_json::to_vec(&copy).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex_encode(&hasher.finalize())
    }
}

/// Explicit report emitted when bounded search stops before proving uniqueness or UNSAT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnresolvedReport {
    pub schema_version: String,
    pub puzzle_hash: String,
    pub reason: TerminationReason,
    pub partial_witnesses: Vec<Vec<u16>>,
    pub stats: SolveStats,
    pub message: String,
}

/// Unified typed certificate envelope accepted by `gl-verifier` and CLI export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "certificate_kind", rename_all = "snake_case")]
pub enum TypedCertificate {
    Existence(ExistenceCertificate),
    Count(CountCertificate),
    Uniqueness(UniquenessCertificate),
    Unsat(UnsatisfiabilityCertificate),
    Unresolved(UnresolvedReport),
}
