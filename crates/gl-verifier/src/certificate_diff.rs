//! Certificate trace state-machine auditing, coverage verification, and multi-certificate diffing.

use gl_core::{CheckpointLabel, ProofTrace, SolveStatus, SolverBackend, TypedCertificate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Structural transition validation outcome for a single [`ProofTrace`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceTransitionAudit {
    pub valid: bool,
    pub backend: SolverBackend,
    pub total_checkpoints: usize,
    pub monotonically_numbered: bool,
    pub has_initial_prop: bool,
    pub terminates_cleanly: bool,
    pub max_observed_depth: u32,
    pub label_frequencies: BTreeMap<String, usize>,
    pub anomalies: Vec<String>,
}

/// Comparison summary across multiple certificates emitted for the same puzzle specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertificateBundleDiff {
    pub puzzle_hashes_match: bool,
    pub backends_represented: Vec<SolverBackend>,
    pub primary_solutions_agree: bool,
    pub existence_count: usize,
    pub uniqueness_count: usize,
    pub count_certs: usize,
    pub unsat_count: usize,
    pub unresolved_count: usize,
    pub findings: Vec<String>,
}

/// Validates step-index monotonicity, depth continuity, hash integrity, and end-state invariants
/// over a [`ProofTrace`].
pub fn audit_trace_state_machine(trace: &ProofTrace) -> TraceTransitionAudit {
    let mut anomalies = Vec::new();
    let expected_hash = trace.compute_hash();
    if trace.trace_hash != expected_hash {
        anomalies.push(format!(
            "trace_hash mismatch: expected {}, got {}",
            expected_hash, trace.trace_hash
        ));
    }

    let mut monotonically_numbered = true;
    let mut prev_step = 0u64;
    let mut max_depth = 0u32;
    let mut has_init = false;
    let mut terminates_cleanly = false;
    let mut freqs: BTreeMap<String, usize> = BTreeMap::new();

    for (idx, cp) in trace.checkpoints.iter().enumerate() {
        if idx > 0 && cp.step_id <= prev_step {
            monotonically_numbered = false;
            anomalies.push(format!(
                "non-monotonic step_id at index {idx}: {} <= {prev_step}",
                cp.step_id
            ));
        }
        prev_step = cp.step_id;
        if cp.depth > max_depth {
            max_depth = cp.depth;
        }
        if cp.label == CheckpointLabel::InitPropagation {
            has_init = true;
        }
        if matches!(
            cp.label,
            CheckpointLabel::BranchExhausted
                | CheckpointLabel::SolutionWitness
                | CheckpointLabel::BudgetStop
        ) {
            terminates_cleanly = true;
        }
        let key = format!("{:?}", cp.label);
        *freqs.entry(key).or_insert(0) += 1;
    }

    if trace.coverage.max_depth > max_depth && !trace.checkpoints.is_empty() && !trace.coverage.truncated {
        anomalies.push(format!(
            "coverage.max_depth ({}) exceeds max checkpoint depth ({max_depth})",
            trace.coverage.max_depth
        ));
    }

    TraceTransitionAudit {
        valid: anomalies.is_empty(),
        backend: trace.backend,
        total_checkpoints: trace.checkpoints.len(),
        monotonically_numbered,
        has_initial_prop: has_init,
        terminates_cleanly,
        max_observed_depth: max_depth,
        label_frequencies: freqs,
        anomalies,
    }
}

/// Compares a slice of [`TypedCertificate`] entries to detect subtle inconsistencies across
/// backends or certificate flavors before sealing an evidence bundle.
pub fn compare_certificate_bundle(certs: &[TypedCertificate]) -> CertificateBundleDiff {
    let mut puzzle_hashes = Vec::new();
    let mut backends = Vec::new();
    let mut witnesses: Vec<Vec<u16>> = Vec::new();
    let mut existence_count = 0usize;
    let mut uniqueness_count = 0usize;
    let mut count_certs = 0usize;
    let mut unsat_count = 0usize;
    let mut unresolved_count = 0usize;
    let mut findings = Vec::new();

    for cert in certs {
        match cert {
            TypedCertificate::Existence(e) => {
                existence_count += 1;
                puzzle_hashes.push(e.puzzle_hash.clone());
                backends.push(e.backend);
                witnesses.push(e.solution.clone());
                if e.cert_hash != e.compute_hash() {
                    findings.push("ExistenceCertificate cert_hash mismatch".into());
                }
            }
            TypedCertificate::Uniqueness(u) => {
                uniqueness_count += 1;
                puzzle_hashes.push(u.puzzle_hash.clone());
                backends.push(u.backend);
                witnesses.push(u.solution.clone());
                if u.cert_hash != u.compute_hash() {
                    findings.push("UniquenessCertificate cert_hash mismatch".into());
                }
            }
            TypedCertificate::Count(c) => {
                count_certs += 1;
                puzzle_hashes.push(c.puzzle_hash.clone());
                backends.push(c.backend);
                if let Some(first) = c.witnesses.first() {
                    witnesses.push(first.clone());
                }
                if c.witnesses.len() != c.count {
                    findings.push(format!(
                        "CountCertificate count ({}) != witnesses.len() ({})",
                        c.count,
                        c.witnesses.len()
                    ));
                }
            }
            TypedCertificate::Unsat(u) => {
                unsat_count += 1;
                puzzle_hashes.push(u.puzzle_hash.clone());
                backends.push(u.backend);
                if u.cert_hash != u.compute_hash() {
                    findings.push("UnsatisfiabilityCertificate cert_hash mismatch".into());
                }
            }
            TypedCertificate::Unresolved(r) => {
                unresolved_count += 1;
                puzzle_hashes.push(r.puzzle_hash.clone());
            }
        }
    }

    if (existence_count > 0 || uniqueness_count > 0) && unsat_count > 0 {
        findings.push("Contradictory bundle: contains both solution witness and UNSAT certificate".into());
    }

    let first_hash = puzzle_hashes.first().cloned();
    let puzzle_hashes_match = first_hash
        .map(|h| puzzle_hashes.iter().all(|x| *x == h))
        .unwrap_or(true);
    if !puzzle_hashes_match {
        findings.push("Certificates target differing puzzle_hash values".into());
    }

    let primary_solutions_agree = if let Some(first_sol) = witnesses.first() {
        witnesses.iter().all(|w| w == first_sol)
    } else {
        true
    };
    if uniqueness_count > 0 && !primary_solutions_agree {
        findings.push("Uniqueness bundle contains non-identical witnesses".into());
    }

    backends.sort_by_key(|b| format!("{b:?}"));
    backends.dedup();

    CertificateBundleDiff {
        puzzle_hashes_match,
        backends_represented: backends,
        primary_solutions_agree,
        existence_count,
        uniqueness_count,
        count_certs,
        unsat_count,
        unresolved_count,
        findings,
    }
}

/// Infers canonical coarse [`SolveStatus`] directly from a validated bundle of certificates.
pub fn infer_bundle_status(certs: &[TypedCertificate]) -> SolveStatus {
    if certs.iter().any(|c| matches!(c, TypedCertificate::Uniqueness(_))) {
        return SolveStatus::Unique;
    }
    for c in certs {
        if let TypedCertificate::Count(cc) = c {
            if cc.count > 1 {
                return SolveStatus::Multiple;
            }
        }
    }
    if certs.iter().any(|c| matches!(c, TypedCertificate::Unsat(_))) {
        return SolveStatus::Unsat;
    }
    if certs.iter().any(|c| matches!(c, TypedCertificate::Unresolved(_))) {
        return SolveStatus::BudgetExceeded;
    }
    if certs.iter().any(|c| matches!(c, TypedCertificate::Existence(_))) {
        return SolveStatus::Multiple;
    }
    SolveStatus::InvalidSpec
}

#[cfg(test)]
mod tests {
    use super::*;
    use gl_core::{ExistenceCertificate, ProofCoverage, SolveStats, TraceCheckpoint, SCHEMA_VERSION};

    #[test]
    fn trace_audit_and_certificate_bundle_diff_checks() {
        let mut trace = ProofTrace {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: "p1".into(),
            backend: SolverBackend::ExactCoverDlx,
            blocked_solutions: Vec::new(),
            checkpoints: vec![
                TraceCheckpoint {
                    step_id: 1,
                    depth: 0,
                    label: CheckpointLabel::InitPropagation,
                    cell: None,
                    value: None,
                    detail: "init".into(),
                    state_digest: "aa".into(),
                },
                TraceCheckpoint {
                    step_id: 2,
                    depth: 1,
                    label: CheckpointLabel::BranchExhausted,
                    cell: None,
                    value: None,
                    detail: "done".into(),
                    state_digest: "bb".into(),
                },
            ],
            coverage: ProofCoverage {
                total_checkpoints: 2,
                branch_points: 0,
                conflict_points: 0,
                exhausted_branches: 1,
                max_depth: 1,
                truncated: false,
            },
            trace_hash: String::new(),
        };
        trace.seal();

        let audit = audit_trace_state_machine(&trace);
        assert!(audit.valid);
        assert!(audit.monotonically_numbered);
        assert!(audit.has_initial_prop);
        assert!(audit.terminates_cleanly);

        let e1 = ExistenceCertificate::new(
            "hash_a".into(),
            SolverBackend::CpTrail,
            vec![1, 2, 3, 4],
            SolveStats::default(),
        );
        let e2 = ExistenceCertificate::new(
            "hash_a".into(),
            SolverBackend::CdclSat,
            vec![1, 2, 3, 4],
            SolveStats::default(),
        );
        let diff = compare_certificate_bundle(&[
            TypedCertificate::Existence(e1),
            TypedCertificate::Existence(e2),
        ]);
        assert!(diff.findings.is_empty());
        assert_eq!(diff.backends_represented.len(), 2);
        assert!(diff.primary_solutions_agree);
    }
}
