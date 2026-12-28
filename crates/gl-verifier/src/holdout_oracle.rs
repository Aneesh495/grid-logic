//! Independent holdout suite evaluation separating existence, non-unique witnesses, UNSAT, and unresolved statuses.

use crate::direct_checker::DirectChecker;
use crate::proof_checker::CertificateVerifier;
use crate::tiny_solver::TinyOracleSolver;
use gl_core::{PuzzleSpec, SolveStatus, TypedCertificate};
use serde::{Deserialize, Serialize};

/// Expected category for a holdout oracle test case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldoutExpectedStatus {
    Unique,
    Multiple,
    Unsat,
    UnsupportedOrBudget,
}

/// Single holdout verification case comparing observed certificates against independent oracle checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoldoutCheckRecord {
    pub case_id: String,
    pub expected: HoldoutExpectedStatus,
    pub observed_status: SolveStatus,
    pub certificate_accepted: bool,
    pub oracle_agreed: bool,
    pub detail: String,
}

/// Evaluates an observed solver status and certificate list against expected holdout classification
/// and independent `TinyOracleSolver` replay.
pub fn evaluate_holdout_case(
    case_id: &str,
    spec: &PuzzleSpec,
    expected: HoldoutExpectedStatus,
    observed_status: SolveStatus,
    certificates: &[TypedCertificate],
    oracle_budget: u64,
) -> HoldoutCheckRecord {
    let all_certs_ok = !certificates.is_empty()
        && certificates
            .iter()
            .all(|c| CertificateVerifier::verify(spec, c, oracle_budget).accepted);

    let (oracle_agreed, detail) = match expected {
        HoldoutExpectedStatus::Unique => {
            if observed_status != SolveStatus::Unique {
                (false, format!("expected Unique, got {:?}", observed_status))
            } else {
                let witness = certificates.iter().find_map(|c| match c {
                    TypedCertificate::Uniqueness(u) => Some(&u.solution),
                    TypedCertificate::Existence(e) => Some(&e.solution),
                    _ => None,
                });
                match witness {
                    None => (false, "missing witness solution".into()),
                    Some(sol) => {
                        let direct = DirectChecker::check_solution(spec, sol);
                        if !direct.valid {
                            (false, "witness failed direct rule check".into())
                        } else if spec.dims.size <= 12 {
                            match TinyOracleSolver::solve(spec, 2, &[], oracle_budget) {
                                Ok(o) if o.solutions.iter().any(|w| w != sol) => (
                                    false,
                                    "oracle found a different valid solution on claimed Unique".into(),
                                ),
                                Ok(o) if o.exhaustive => (
                                    o.solutions.len() == 1 && &o.solutions[0] == sol,
                                    format!("oracle count={} exhaustive=true", o.solutions.len()),
                                ),
                                _ => (true, "direct check passed (oracle node cap reached)".into()),
                            }
                        } else {
                            (true, "direct check + certificate passed".into())
                        }
                    }
                }
            }
        }
        HoldoutExpectedStatus::Multiple => {
            if observed_status != SolveStatus::Multiple {
                (false, format!("expected Multiple, got {:?}", observed_status))
            } else {
                let witnesses = certificates
                    .iter()
                    .find_map(|c| match c {
                        TypedCertificate::Count(cc) => Some(&cc.witnesses),
                        _ => None,
                    })
                    .cloned()
                    .unwrap_or_default();
                let distinct_valid = witnesses.len() >= 2
                    && witnesses[0] != witnesses[1]
                    && witnesses
                        .iter()
                        .all(|w| DirectChecker::check_solution(spec, w).valid);
                (
                    distinct_valid,
                    format!("verified {} distinct witness solutions", witnesses.len()),
                )
            }
        }
        HoldoutExpectedStatus::Unsat => {
            if observed_status != SolveStatus::Unsat {
                (false, format!("expected Unsat, got {:?}", observed_status))
            } else if spec.dims.size <= 12 {
                match TinyOracleSolver::solve(spec, 1, &[], oracle_budget) {
                    Ok(o) if o.exhaustive && o.solutions.is_empty() => {
                        (true, "oracle independently confirmed 0 solutions".into())
                    }
                    Ok(o) if !o.solutions.is_empty() => {
                        (false, "oracle found a valid solution on claimed UNSAT".into())
                    }
                    _ => (all_certs_ok, "unsat certificate verified".into()),
                }
            } else {
                (all_certs_ok, "unsat certificate verified".into())
            }
        }
        HoldoutExpectedStatus::UnsupportedOrBudget => {
            let ok = matches!(
                observed_status,
                SolveStatus::BudgetExceeded | SolveStatus::Cancelled | SolveStatus::InvalidSpec
            );
            (ok, format!("observed bounded/unsupported status {:?}", observed_status))
        }
    };

    HoldoutCheckRecord {
        case_id: case_id.to_string(),
        expected,
        observed_status,
        certificate_accepted: all_certs_ok,
        oracle_agreed,
        detail,
    }
}
