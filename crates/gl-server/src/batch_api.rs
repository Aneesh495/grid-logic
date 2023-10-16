//! Batch puzzle solving and curated holdout listing API handlers.

use crate::api::{handle_solve, AppState, SolveRequest};
use gl_core::{PuzzleSpec, SolveStatus, SolverBudget};
use gl_generator::{curated_holdout_fixtures, HoldoutFixture};
use gl_solver::SolverStrategy;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct BatchSolveItem {
    pub id: String,
    pub spec: PuzzleSpec,
    #[serde(default)]
    pub strategy: SolverStrategy,
}

#[derive(Debug, Deserialize)]
pub struct BatchSolveRequest {
    pub items: Vec<BatchSolveItem>,
    pub max_time_ms_per_item: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct BatchSolveResultItem {
    pub id: String,
    pub status: SolveStatus,
    pub elapsed_ms: u64,
    pub nodes: u64,
    pub conflicts: u64,
    pub all_verified: bool,
    pub solution: Option<Vec<u16>>,
}

#[derive(Debug, Serialize)]
pub struct BatchSolveResponse {
    pub total: usize,
    pub results: Vec<BatchSolveResultItem>,
}

#[derive(Debug, Serialize)]
pub struct HoldoutListResponse {
    pub fixtures: Vec<HoldoutFixture>,
}

/// Returns all curated benchmark and diagnostic holdout fixtures.
pub fn handle_list_holdouts() -> HoldoutListResponse {
    HoldoutListResponse {
        fixtures: curated_holdout_fixtures(),
    }
}

/// Solves and independently verifies a bounded batch of up to 32 puzzle specifications.
pub fn handle_batch_solve(state: &AppState, req: BatchSolveRequest) -> Result<BatchSolveResponse, String> {
    if req.items.len() > 32 {
        return Err("batch size capped at 32 puzzles per request".into());
    }
    let per_item_ms = req.max_time_ms_per_item.unwrap_or(2_500).min(10_000);
    let mut results = Vec::with_capacity(req.items.len());

    for item in req.items {
        let budget = SolverBudget {
            max_time_ms: Some(per_item_ms),
            ..SolverBudget::interactive()
        };
        let resp = handle_solve(
            state,
            SolveRequest {
                spec: item.spec,
                strategy: item.strategy,
                limit: 2,
                budget: Some(budget),
                request_id: None,
            },
        );
        let solution = resp
            .certificates
            .iter()
            .find_map(|c| match c {
                gl_core::TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
                gl_core::TypedCertificate::Existence(e) => Some(e.solution.clone()),
                _ => None,
            });
        let all_verified =
            !resp.verifier_verdicts.is_empty() && resp.verifier_verdicts.iter().all(|v| v.accepted);
        results.push(BatchSolveResultItem {
            id: item.id,
            status: resp.status,
            elapsed_ms: resp.elapsed_ms,
            nodes: resp.nodes,
            conflicts: resp.conflicts,
            all_verified,
            solution,
        });
    }

    Ok(BatchSolveResponse {
        total: results.len(),
        results,
    })
}
