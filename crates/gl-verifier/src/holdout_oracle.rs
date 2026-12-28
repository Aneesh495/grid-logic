//! Independent holdout evaluation. Keep decisive replay distinct from structural acceptance.

use crate::proof_checker::CertificateVerifier;
use gl_core::{PuzzleSpec, SolveStatus, TerminationReason, TypedCertificate, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldoutExpectedStatus {
    Unique,
    Multiple,
    Unsat,
    UnsupportedOrBudget,
}

/// The strongest independently checked evidence for the requested disposition.
/// Structural trace checking is intentionally not independent exhaustion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldoutEvidence {
    #[default]
    Unclassified,
    OracleExhaustive,
    DistinctWitnesses,
    StructuralOnly,
    BoundedReport,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldoutCheckRecord {
    pub case_id: String,
    pub expected: HoldoutExpectedStatus,
    pub observed_status: SolveStatus,
    pub certificate_accepted: bool,
    /// Legacy field: expected disposition is supported at the stated evidence level.
    /// This is not a claim of exhaustive independent replay; see evidence.
    pub oracle_agreed: bool,
    #[serde(default)]
    pub evidence: HoldoutEvidence,
    pub detail: String,
}

/// Check typed certificates, then classify what the independent checker really established.
pub fn evaluate_holdout_case(
    case_id: &str,
    spec: &PuzzleSpec,
    expected: HoldoutExpectedStatus,
    observed_status: SolveStatus,
    certificates: &[TypedCertificate],
    oracle_budget: u64,
) -> HoldoutCheckRecord {
    use HoldoutEvidence as E;
    use TypedCertificate as C;
    let verdicts: Vec<_> = certificates.iter()
        .map(|c| CertificateVerifier::verify(spec, c, oracle_budget)).collect();
    let all_certs_ok = !verdicts.is_empty() && verdicts.iter().all(|v| v.accepted);
    let matched = match expected {
        HoldoutExpectedStatus::Unique => observed_status == SolveStatus::Unique,
        HoldoutExpectedStatus::Multiple => observed_status == SolveStatus::Multiple,
        HoldoutExpectedStatus::Unsat => observed_status == SolveStatus::Unsat,
        HoldoutExpectedStatus::UnsupportedOrBudget => matches!(
            observed_status, SolveStatus::BudgetExceeded | SolveStatus::Cancelled),
    };

    let (evidence, detail) = if !matched || !all_certs_ok {
        (E::Rejected, format!("expected {:?}, observed {:?}; certificates accepted={all_certs_ok}", expected, observed_status))
    } else {
        match expected {
            HoldoutExpectedStatus::Unique => {
                let primary = certificates.iter().find_map(|c| match c {
                    C::Uniqueness(u) => Some(&u.solution), _ => None,
                });
                if let Some(solution) = primary {
                    let consistent = certificates.iter().all(|c| match c {
                        C::Existence(e) => &e.solution == solution,
                        C::Uniqueness(u) => &u.solution == solution,
                        C::Count(n) => n.count == 1 && n.witnesses.first() == Some(solution),
                        _ => false,
                    });
                    if !consistent {
                        (E::Rejected, "inconsistent uniqueness witnesses or certificate types".into())
                    } else if certificates.iter().zip(&verdicts).any(|(c, v)| matches!(c, C::Uniqueness(_)) && v.checked_oracle_replay) {
                        (E::OracleExhaustive, "independent blocked-witness search exhausted".into())
                    } else {
                        (E::StructuralOnly, "unique witness and trace structure checked; independent exhaustion not established".into())
                    }
                } else {
                    (E::Rejected, "missing typed uniqueness certificate".into())
                }
            }
            HoldoutExpectedStatus::Multiple => {
                let multiple = certificates.iter().any(|c| matches!(c, C::Count(n) if n.count >= 2));
                let consistent = certificates.iter().all(|c| matches!(c, C::Existence(_) | C::Count(_)));
                if multiple && consistent {
                    // The count verifier independently checks every witness and rejects duplicates.
                    (E::DistinctWitnesses, "two or more distinct solutions independently checked".into())
                } else {
                    (E::Rejected, "missing distinct witness count or inconsistent certificate types".into())
                }
            }
            HoldoutExpectedStatus::Unsat => {
                let has_unsat = certificates.iter().any(|c| matches!(c, C::Unsat(_)));
                let consistent = certificates.iter().all(|c| match c {
                    C::Unsat(_) => true,
                    C::Count(n) => n.count == 0 && n.exhaustive,
                    _ => false,
                });
                if !has_unsat || !consistent {
                    (E::Rejected, "missing typed UNSAT proof or inconsistent certificate types".into())
                } else if certificates.iter().zip(&verdicts).any(|(c, v)| matches!(c, C::Unsat(_)) && v.checked_oracle_replay) {
                    (E::OracleExhaustive, "independent search exhausted with no solution".into())
                } else {
                    (E::StructuralOnly, "UNSAT trace structure checked; independent exhaustion not established".into())
                }
            }
            HoldoutExpectedStatus::UnsupportedOrBudget => {
                let matches_reason = |reason: TerminationReason| match observed_status {
                    SolveStatus::Cancelled => reason == TerminationReason::Cancelled,
                    SolveStatus::BudgetExceeded => matches!(reason,
                        TerminationReason::BudgetNodesExceeded | TerminationReason::BudgetConflictsExceeded
                        | TerminationReason::BudgetTimeExceeded | TerminationReason::MemoryCapExceeded),
                    _ => false,
                };
                let has_report = certificates.iter().any(|c| matches!(c, C::Unresolved(_)));
                let consistent = certificates.iter().all(|c| match c {
                    C::Unresolved(r) => r.schema_version == SCHEMA_VERSION
                        && matches_reason(r.reason) && r.stats.termination == Some(r.reason)
                        && r.partial_witnesses.len() <= 1,
                    C::Existence(_) => true,
                    _ => false,
                });
                if has_report && consistent {
                    (E::BoundedReport, format!("validated bounded report: {:?}", observed_status))
                } else {
                    (E::Rejected, "missing or inconsistent bounded report".into())
                }
            }
        }
    };
    let supported = evidence != E::Rejected;
    HoldoutCheckRecord {
        case_id: case_id.to_string(),
        expected,
        observed_status,
        certificate_accepted: all_certs_ok && supported,
        oracle_agreed: supported,
        evidence,
        detail,
    }
}
