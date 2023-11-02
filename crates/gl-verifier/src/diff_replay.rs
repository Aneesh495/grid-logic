//! Multi-certificate cross-consistency checker verifying that Existence, Count, Uniqueness,
//! and Unsatisfiability certificates for the same puzzle never contradict one another.

use crate::proof_checker::CertificateVerifier;
use gl_core::{PuzzleSpec, TypedCertificate};
use serde::{Deserialize, Serialize};

/// Cross-consistency report across a slice of certificates for a single [`PuzzleSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiCertificateConsistency {
    pub consistent: bool,
    pub certificates_checked: usize,
    pub issues: Vec<String>,
}

/// Verifies every certificate individually AND checks pairwise semantic consistency:
/// - No `Unsat` certificate coexists with any `Existence`, `Uniqueness`, or positive `Count`.
/// - `Uniqueness` witness matches `Existence` witness and `Count(1, exhaustive=true)`.
/// - All certificates share the same `puzzle_hash`.
pub fn check_multi_certificate_consistency(
    spec: &PuzzleSpec,
    certs: &[TypedCertificate],
    oracle_budget: u64,
) -> MultiCertificateConsistency {
    let mut issues = Vec::new();
    let expected_hash = spec.content_hash();

    let mut has_unsat = false;
    let mut unique_sol: Option<Vec<u16>> = None;
    let mut exist_sols: Vec<Vec<u16>> = Vec::new();
    let mut count_claims: Vec<(usize, bool, Vec<Vec<u16>>)> = Vec::new();

    for (idx, cert) in certs.iter().enumerate() {
        let verdict = CertificateVerifier::verify(spec, cert, oracle_budget);
        if !verdict.accepted {
            issues.push(format!("certificate #{idx} failed verifier: {}", verdict.reason));
        }

        match cert {
            TypedCertificate::Existence(e) => {
                if e.puzzle_hash != expected_hash {
                    issues.push(format!("existence cert #{idx} puzzle_hash mismatch"));
                }
                exist_sols.push(e.solution.clone());
            }
            TypedCertificate::Uniqueness(u) => {
                if u.puzzle_hash != expected_hash {
                    issues.push(format!("uniqueness cert #{idx} puzzle_hash mismatch"));
                }
                if let Some(ref prev) = unique_sol {
                    if prev != &u.solution {
                        issues.push("two UniquenessCertificates disagree on witness solution".into());
                    }
                } else {
                    unique_sol = Some(u.solution.clone());
                }
            }
            TypedCertificate::Count(c) => {
                if c.puzzle_hash != expected_hash {
                    issues.push(format!("count cert #{idx} puzzle_hash mismatch"));
                }
                count_claims.push((c.count, c.exhaustive, c.witnesses.clone()));
            }
            TypedCertificate::Unsat(u) => {
                if u.puzzle_hash != expected_hash {
                    issues.push(format!("unsat cert #{idx} puzzle_hash mismatch"));
                }
                has_unsat = true;
            }
            TypedCertificate::Unresolved(_) => {}
        }
    }

    if has_unsat {
        if !exist_sols.is_empty() || unique_sol.is_some() {
            issues.push("Unsat certificate conflicts with Existence/Uniqueness witness".into());
        }
        for (cnt, _, _) in &count_claims {
            if *cnt > 0 {
                issues.push(format!("Unsat certificate conflicts with Count({cnt})"));
            }
        }
    }

    if let Some(ref usol) = unique_sol {
        for es in &exist_sols {
            if es != usol {
                issues.push("Existence witness differs from Uniqueness solution".into());
            }
        }
        for (cnt, exh, witnesses) in &count_claims {
            if *exh && *cnt != 1 {
                issues.push(format!("Uniqueness conflicts with exhaustive Count({cnt})"));
            }
            if !witnesses.is_empty() && !witnesses.contains(usol) {
                issues.push("Count witnesses do not include Uniqueness witness".into());
            }
        }
    }

    MultiCertificateConsistency {
        consistent: issues.is_empty(),
        certificates_checked: certs.len(),
        issues,
    }
}
