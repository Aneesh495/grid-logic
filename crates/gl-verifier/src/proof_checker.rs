//! Independent certificate and proof-trace verifier.
//!
//! Rejects hash tampering, puzzle-input mismatches, invalid solutions, forged UNSAT/uniqueness
//! proofs, missed alternative solutions, and unsound candidate eliminations.

use crate::direct_checker::DirectChecker;
use crate::tiny_solver::TinyOracleSolver;
use gl_core::{
    CheckpointLabel, CountCertificate, ExistenceCertificate, ProofTrace, PuzzleSpec,
    TypedCertificate, UniquenessCertificate, UnsatisfiabilityCertificate, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Verdict returned by [`CertificateVerifier`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationVerdict {
    pub accepted: bool,
    pub reason: String,
    pub checked_oracle_replay: bool,
    pub errors: Vec<String>,
}

impl VerificationVerdict {
    fn pass(reason: impl Into<String>, checked_oracle_replay: bool) -> Self {
        Self {
            accepted: true,
            reason: reason.into(),
            checked_oracle_replay,
            errors: Vec::new(),
        }
    }

    fn reject(errors: Vec<String>) -> Self {
        let reason = errors
            .first()
            .cloned()
            .unwrap_or_else(|| "verification rejected".into());
        Self {
            accepted: false,
            reason,
            checked_oracle_replay: false,
            errors,
        }
    }
}

/// Independent formal verifier for internal and externally supplied certificates.
pub struct CertificateVerifier;

impl CertificateVerifier {
    /// Verifies any [`TypedCertificate`] against `spec`.
    pub fn verify(
        spec: &PuzzleSpec,
        cert: &TypedCertificate,
        oracle_node_budget: u64,
    ) -> VerificationVerdict {
        match cert {
            TypedCertificate::Existence(c) => Self::verify_existence(spec, c),
            TypedCertificate::Count(c) => Self::verify_count(spec, c, oracle_node_budget),
            TypedCertificate::Uniqueness(c) => Self::verify_uniqueness(spec, c, oracle_node_budget),
            TypedCertificate::Unsat(c) => Self::verify_unsat(spec, c, oracle_node_budget),
            TypedCertificate::Unresolved(r) => {
                let mut errors = Vec::new();
                let expected_hash = spec.content_hash();
                if r.puzzle_hash != expected_hash {
                    errors.push(format!(
                        "unresolved report puzzle_hash {} != spec hash {expected_hash}",
                        r.puzzle_hash
                    ));
                }
                for w in &r.partial_witnesses {
                    let check = DirectChecker::check_solution(spec, w);
                    if !check.valid {
                        errors.push("partial witness in unresolved report failed direct check".into());
                    }
                }
                if errors.is_empty() {
                    VerificationVerdict::pass(
                        "unresolved report verified as valid partial status",
                        false,
                    )
                } else {
                    VerificationVerdict::reject(errors)
                }
            }
        }
    }

    /// Parses and verifies an externally supplied JSON certificate; rejects unless all checks pass.
    pub fn verify_external_json(
        spec: &PuzzleSpec,
        json_str: &str,
        oracle_node_budget: u64,
    ) -> VerificationVerdict {
        let cert: TypedCertificate = match serde_json::from_str(json_str) {
            Ok(c) => c,
            Err(e) => {
                return VerificationVerdict::reject(vec![format!(
                    "malformed external certificate JSON: {e}"
                )]);
            }
        };
        Self::verify(spec, &cert, oracle_node_budget)
    }

    /// Verifies an [`ExistenceCertificate`].
    pub fn verify_existence(spec: &PuzzleSpec, cert: &ExistenceCertificate) -> VerificationVerdict {
        let mut errors = Vec::new();
        if cert.schema_version != SCHEMA_VERSION {
            errors.push(format!("unsupported schema_version '{}'", cert.schema_version));
        }
        let expected_puzzle = spec.content_hash();
        if cert.puzzle_hash != expected_puzzle {
            errors.push(format!(
                "puzzle_hash mismatch: cert has {}, spec has {expected_puzzle}",
                cert.puzzle_hash
            ));
        }
        let expected_cert_hash = cert.compute_hash();
        if cert.cert_hash != expected_cert_hash {
            errors.push(format!(
                "cert_hash mismatch: cert has {}, computed {expected_cert_hash}",
                cert.cert_hash
            ));
        }
        let direct = DirectChecker::check_solution(spec, &cert.solution);
        if !direct.valid {
            for v in direct.violations {
                errors.push(format!("direct rule violation [{}]: {}", v.rule, v.detail));
            }
        }
        if errors.is_empty() {
            VerificationVerdict::pass("existence certificate solution verified directly", false)
        } else {
            VerificationVerdict::reject(errors)
        }
    }

    /// Verifies a [`CountCertificate`].
    pub fn verify_count(
        spec: &PuzzleSpec,
        cert: &CountCertificate,
        oracle_node_budget: u64,
    ) -> VerificationVerdict {
        let mut errors = Vec::new();
        if cert.schema_version != SCHEMA_VERSION {
            errors.push(format!("unsupported schema_version '{}'", cert.schema_version));
        }
        let expected_puzzle = spec.content_hash();
        if cert.puzzle_hash != expected_puzzle {
            errors.push(format!(
                "puzzle_hash mismatch: cert has {}, spec has {expected_puzzle}",
                cert.puzzle_hash
            ));
        }
        if cert.cert_hash != cert.compute_hash() {
            errors.push("count cert_hash integrity mismatch".into());
        }
        if cert.witnesses.len() != cert.count {
            errors.push(format!(
                "count claim {} does not match {} witness(es)",
                cert.count,
                cert.witnesses.len()
            ));
        }
        let mut unique_witnesses = HashSet::new();
        for (i, w) in cert.witnesses.iter().enumerate() {
            if !unique_witnesses.insert(w.clone()) {
                errors.push(format!("duplicate witness at index {i}"));
            }
            let direct = DirectChecker::check_solution(spec, w);
            if !direct.valid {
                errors.push(format!("witness #{i} failed direct rule check"));
            }
        }

        let mut replayed = false;
        if cert.exhaustive {
            match &cert.exhaustion_trace {
                None => errors.push("exhaustive count certificate missing exhaustion_trace".into()),
                Some(trace) => {
                    Self::check_trace_structure(spec, trace, &mut errors);
                    if trace.coverage.exhausted_branches == 0 && trace.coverage.conflict_points == 0 {
                        errors.push(
                            "exhaustion trace claims completeness with zero conflict or exhausted branch checkpoints"
                                .into(),
                        );
                    }
                }
            }
            if errors.is_empty() && spec.dims.size <= 12 && oracle_node_budget > 0 {
                if let Ok(oracle) =
                    TinyOracleSolver::solve(spec, cert.count.saturating_add(1), &[], oracle_node_budget)
                {
                    // More witnesses than claimed falsify an exact count even when
                    // the independent search stopped at its witness cap.
                    if oracle.solutions.len() > cert.count
                        || (oracle.exhaustive && oracle.solutions.len() != cert.count)
                    {
                        errors.push(format!(
                            "missed or spurious solution: independent tiny oracle found {} solution(s), certificate claims {}",
                            oracle.solutions.len(),
                            cert.count
                        ));
                    } else if oracle.exhaustive {
                        replayed = true;
                    }
                }
            }
        }

        if errors.is_empty() {
            VerificationVerdict::pass("count certificate verified", replayed)
        } else {
            VerificationVerdict::reject(errors)
        }
    }

    /// Verifies a [`UniquenessCertificate`].
    pub fn verify_uniqueness(
        spec: &PuzzleSpec,
        cert: &UniquenessCertificate,
        oracle_node_budget: u64,
    ) -> VerificationVerdict {
        let mut errors = Vec::new();
        if cert.schema_version != SCHEMA_VERSION {
            errors.push(format!("unsupported schema_version '{}'", cert.schema_version));
        }
        let expected_puzzle = spec.content_hash();
        if cert.puzzle_hash != expected_puzzle {
            errors.push(format!(
                "puzzle_hash mismatch: cert has {}, spec has {expected_puzzle}",
                cert.puzzle_hash
            ));
        }
        if cert.cert_hash != cert.compute_hash() {
            errors.push("uniqueness cert_hash integrity mismatch".into());
        }

        // 1. Direct check of primary witness
        let direct = DirectChecker::check_solution(spec, &cert.solution);
        if !direct.valid {
            for v in direct.violations {
                errors.push(format!("witness failed direct rule [{}]: {}", v.rule, v.detail));
            }
        }

        // 2. Check blocked-solution proof trace integrity and semantic coverage
        Self::check_trace_structure(spec, &cert.blocked_search_trace, &mut errors);
        if !cert
            .blocked_search_trace
            .blocked_solutions
            .iter()
            .any(|b| b == &cert.solution)
        {
            errors.push("blocked_search_trace does not block the certified witness solution".into());
        }
        if cert.blocked_search_trace.coverage.exhausted_branches == 0
            && cert.blocked_search_trace.coverage.conflict_points == 0
            && !cert
                .blocked_search_trace
                .checkpoints
                .iter()
                .any(|cp| cp.label == CheckpointLabel::BlockedWitness)
        {
            errors.push(
                "blocked_search_trace shows neither blocked witness exclusion nor exhausted/conflict checkpoints"
                    .into(),
            );
        }

        // 3. Independent replay check against TinyOracleSolver blocking the certified solution
        let mut replayed = false;
        // The independent oracle also handles dense larger peer-only
        // boards. Keep a tighter bounded budget for these probes; a stopped
        // replay remains structural-only rather than a uniqueness proof.
        let size = spec.dims.size;
        let dense_large = size > 16 && size <= 36
            && spec.givens.iter().filter(|&&v| v != 0).count() >= size * size / 2
            && spec.killer_cages.is_empty() && spec.thermometers.is_empty() && spec.arrows.is_empty();
        if (size <= 16 || dense_large) && oracle_node_budget > 0 {
            let budget = if dense_large { oracle_node_budget.min(10_000) } else { oracle_node_budget };
            if let Ok(oracle) = TinyOracleSolver::solve(
                spec,
                1,
                std::slice::from_ref(&cert.solution),
                budget,
            ) {
                if !oracle.solutions.is_empty() {
                    errors.push(
                        "uniqueness falsified: independent tiny oracle found an alternative solution"
                            .into(),
                    );
                } else if oracle.exhaustive {
                    replayed = true;
                }
            }
        }

        if errors.is_empty() {
            VerificationVerdict::pass("uniqueness certificate verified", replayed)
        } else {
            VerificationVerdict::reject(errors)
        }
    }

    /// Verifies an [`UnsatisfiabilityCertificate`].
    pub fn verify_unsat(
        spec: &PuzzleSpec,
        cert: &UnsatisfiabilityCertificate,
        oracle_node_budget: u64,
    ) -> VerificationVerdict {
        let mut errors = Vec::new();
        if cert.schema_version != SCHEMA_VERSION {
            errors.push(format!("unsupported schema_version '{}'", cert.schema_version));
        }
        let expected_puzzle = spec.content_hash();
        if cert.puzzle_hash != expected_puzzle {
            errors.push(format!(
                "puzzle_hash mismatch: cert has {}, spec has {expected_puzzle}",
                cert.puzzle_hash
            ));
        }
        if cert.cert_hash != cert.compute_hash() {
            errors.push("unsat cert_hash integrity mismatch".into());
        }
        Self::check_trace_structure(spec, &cert.unsat_trace, &mut errors);
        if cert.unsat_trace.coverage.exhausted_branches == 0
            && cert.unsat_trace.coverage.conflict_points == 0
        {
            errors.push(
                "unsat trace lacks conflict and exhausted-branch evidence".into(),
            );
        }
        if cert
            .unsat_trace
            .checkpoints
            .iter()
            .any(|cp| cp.label == CheckpointLabel::SolutionWitness)
        {
            errors.push("unsat trace contains a SolutionWitness checkpoint".into());
        }

        let mut replayed = false;
        if spec.dims.size <= 16 && oracle_node_budget > 0 {
            if let Ok(oracle) = TinyOracleSolver::solve(spec, 1, &[], oracle_node_budget) {
                if !oracle.solutions.is_empty() {
                    errors.push(
                        "unsat claim falsified: independent tiny oracle found a valid solution"
                            .into(),
                    );
                } else if oracle.exhaustive {
                    replayed = true;
                }
            }
        }

        if errors.is_empty() {
            VerificationVerdict::pass("unsatisfiability certificate verified", replayed)
        } else {
            VerificationVerdict::reject(errors)
        }
    }

    /// Independently verifies that eliminating `(cell, symbol)` does not remove any valid solution.
    pub fn verify_elimination_soundness(
        spec: &PuzzleSpec,
        cell: usize,
        eliminated_symbol: u16,
        oracle_node_budget: u64,
    ) -> Result<bool, String> {
        let mut probe = spec.clone();
        if cell >= probe.givens.len() {
            return Err("cell index out of bounds".into());
        }
        if probe.givens[cell] != 0 {
            return Ok(probe.givens[cell] != eliminated_symbol);
        }
        probe.givens[cell] = eliminated_symbol;
        probe.id = None;
        let res = TinyOracleSolver::solve(&probe, 1, &[], oracle_node_budget);
        match res {
            Ok(r) if r.exhaustive => Ok(r.solutions.is_empty()),
            Ok(r) if !r.solutions.is_empty() => Ok(false),
            Ok(_) => Err("tiny oracle exceeded node budget while checking elimination".into()),
            Err(_) => Ok(true), // invalid given contradicts static spec directly
        }
    }

    fn check_trace_structure(spec: &PuzzleSpec, trace: &ProofTrace, errors: &mut Vec<String>) {
        if trace.schema_version != SCHEMA_VERSION {
            errors.push(format!("unsupported trace schema '{}'", trace.schema_version));
        }
        let expected_puzzle = spec.content_hash();
        if trace.puzzle_hash != expected_puzzle {
            errors.push(format!(
                "trace puzzle_hash mismatch: trace has {}, spec has {expected_puzzle}",
                trace.puzzle_hash
            ));
        }
        if trace.trace_hash != trace.compute_hash() {
            errors.push("trace_hash integrity mismatch".into());
        }
        if !trace.coverage.truncated && trace.checkpoints.len() as u64 != trace.coverage.total_checkpoints {
            errors.push(format!(
                "trace checkpoint count {} disagrees with coverage.total_checkpoints {}",
                trace.checkpoints.len(),
                trace.coverage.total_checkpoints
            ));
        }
        for cp in &trace.checkpoints {
            if cp.label == CheckpointLabel::BudgetStop {
                errors.push("complete proof trace contains BudgetStop checkpoint".into());
                break;
            }
        }
    }
}
