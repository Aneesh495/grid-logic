//! Parallel solver portfolio racing DLX, CP Trail, and CDCL SAT with shared cancellation,
//! plus cross-backend agreement verification.

use crate::engine::{EngineResponse, SolverEngine, SolverStrategy};
use gl_core::{
    CancellationToken, PuzzleSpec, SolveStatus, SolverBackend, SolverBudget, TypedCertificate,
};
use serde::{Deserialize, Serialize};
use std::sync::mpsc;

/// Result of running multiple solver backends in parallel until the first decisive finish.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioOutcome {
    pub winning_backend: SolverBackend,
    pub response: EngineResponse,
    pub participated_backends: Vec<SolverBackend>,
}

/// Cross-backend consistency check report comparing DLX, CDCL SAT, and CP Trail.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossBackendAgreement {
    pub agreed: bool,
    pub status: SolveStatus,
    pub details: Vec<String>,
    pub per_backend: Vec<(SolverBackend, SolveStatus, u64)>,
}

impl CrossBackendAgreement {
    /// A lack of contradictions is not a second independent decisive answer.
    pub fn independently_agreed(&self) -> bool {
        if !self.agreed { return false; }
        let decisive: std::collections::HashSet<_> = self.per_backend.iter()
            .filter(|(_, status, _)| matches!(status,
                SolveStatus::Unique | SolveStatus::Multiple | SolveStatus::Unsat))
            .map(|(backend, _, _)| *backend)
            .collect();
        decisive.len() >= 2
    }
}

/// Runs enabled backends in parallel threads with a shared [`CancellationToken`].
/// As soon as any thread finishes with a decisive result (`Unique`, `Multiple`, `Unsat`),
/// the sibling threads are cancelled cleanly via the shared token.
pub fn solve_portfolio(
    spec: &PuzzleSpec,
    limit: usize,
    budget: SolverBudget,
    parent_token: CancellationToken,
) -> PortfolioOutcome {
    let mut strategies = vec![SolverStrategy::CpTrail];
    if !spec.variants.killer && !spec.variants.thermometer && !spec.variants.arrow && spec.dims.size <= 16 {
        strategies.push(SolverStrategy::Dlx);
    }
    if spec.dims.size <= 12 {
        strategies.push(SolverStrategy::Sat);
    }

    let participated_backends: Vec<SolverBackend> = strategies
        .iter()
        .map(|s| match s {
            SolverStrategy::Dlx => SolverBackend::ExactCoverDlx,
            SolverStrategy::Sat => SolverBackend::CdclSat,
            _ => SolverBackend::CpTrail,
        })
        .collect();

    let (tx, rx) = mpsc::channel::<EngineResponse>();
    let race_token = CancellationToken::new();

    std::thread::scope(|scope| {
        // Watchdog propagating parent_token cancellation into race_token
        let watch_parent = parent_token.clone();
        let watch_race = race_token.clone();
        let done_flag = CancellationToken::new();
        let done_clone = done_flag.clone();
        scope.spawn(move || {
            while !done_clone.is_cancelled() {
                if watch_parent.is_cancelled() {
                    watch_race.cancel();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });

        for strat in strategies {
            let tx_c = tx.clone();
            let tok = race_token.clone();
            scope.spawn(move || {
                let resp = SolverEngine::count_with_certificates(spec, limit, strat, budget, tok);
                let _ = tx_c.send(resp);
            });
        }
        drop(tx);

        let mut best: Option<EngineResponse> = None;
        while let Ok(resp) = rx.recv() {
            let decisive = matches!(
                resp.status,
                SolveStatus::Unique | SolveStatus::Multiple | SolveStatus::Unsat | SolveStatus::InvalidSpec
            );
            if decisive {
                race_token.cancel();
                best = Some(resp);
                break;
            }
            if best.is_none() {
                best = Some(resp);
            }
        }
        done_flag.cancel();

        let final_resp = best.unwrap_or_else(|| {
            SolverEngine::count_with_certificates(
                spec,
                limit,
                SolverStrategy::CpTrail,
                budget,
                parent_token,
            )
        });
        let winning_backend = final_resp
            .stats
            .backend
            .unwrap_or(SolverBackend::CpTrail);

        PortfolioOutcome {
            winning_backend,
            response: final_resp,
            participated_backends,
        }
    })
}

/// Runs every applicable backend independently and checks that all decisive results agree.
pub fn cross_validate_backends(
    spec: &PuzzleSpec,
    limit: usize,
    budget: SolverBudget,
) -> CrossBackendAgreement {
    cross_validate_backends_with(spec, limit, budget, |_| {})
}

/// Also exposes each actual response to an independent caller-side certificate checker.
pub fn cross_validate_backends_with(
    spec: &PuzzleSpec,
    limit: usize,
    budget: SolverBudget,
    mut observe: impl FnMut(&EngineResponse),
) -> CrossBackendAgreement {
    let mut strategies = vec![SolverStrategy::CpTrail];
    if !spec.variants.killer && !spec.variants.thermometer && !spec.variants.arrow {
        strategies.push(SolverStrategy::Dlx);
    }
    if spec.dims.size <= 16 {
        strategies.push(SolverStrategy::Sat);
    }

    let responses: Vec<_> = strategies.into_iter().map(|strat| {
        let resp = SolverEngine::count_with_certificates(
            spec, limit, strat, budget, CancellationToken::new(),
        );
        observe(&resp);
        resp
    }).collect();
    compare_backend_responses(&responses)
}

/// Compare recorded actual backend identities, not the requested strategies.
pub fn compare_backend_responses(responses: &[EngineResponse]) -> CrossBackendAgreement {
    let mut per_backend = Vec::new();
    let mut decisive_statuses = Vec::new();
    let mut unique_solutions = Vec::new();
    let mut details = Vec::new();

    for resp in responses {
        let Some(backend) = resp.stats.backend else {
            details.push(format!("response {:?} has no backend identity", resp.status));
            continue;
        };
        per_backend.push((backend, resp.status, resp.stats.elapsed_ms));
        if matches!(
            resp.status,
            SolveStatus::Unique | SolveStatus::Multiple | SolveStatus::Unsat
        ) {
            decisive_statuses.push((backend, resp.status));
            if resp.status == SolveStatus::Unique {
                if let Some(sol) = resp.certificates.iter().find_map(|c| match c {
                    TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
                    TypedCertificate::Existence(e) => Some(e.solution.clone()),
                    _ => None,
                }) {
                    unique_solutions.push((backend, sol));
                }
            }
        }
    }

    let mut agreed = true;
    if let Some((first_b, first_st)) = decisive_statuses.first().copied() {
        for &(b, st) in &decisive_statuses[1..] {
            if st != first_st {
                agreed = false;
                details.push(format!(
                    "status disagreement: {:?}={:?} vs {:?}={:?}",
                    first_b, first_st, b, st
                ));
            }
        }
        if let Some((sb, first_sol)) = unique_solutions.first() {
            for (b, sol) in &unique_solutions[1..] {
                if sol != first_sol {
                    agreed = false;
                    details.push(format!(
                        "unique solution mismatch between {:?} and {:?}",
                        sb, b
                    ));
                }
            }
        }
        CrossBackendAgreement {
            agreed,
            status: first_st,
            details,
            per_backend,
        }
    } else {
        CrossBackendAgreement {
            agreed: true,
            status: SolveStatus::BudgetExceeded,
            details: vec!["no backend finished within budget".into()],
            per_backend,
        }
    }
}
