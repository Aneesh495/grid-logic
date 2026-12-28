//! Exhaustive small-case solution-set verification comparing external counts/sets against `TinyOracleSolver`.

use crate::direct_checker::DirectChecker;
use crate::tiny_solver::TinyOracleSolver;
use gl_core::PuzzleSpec;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Comparison report between an exhaustive oracle solution set and a solver's witness set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhaustiveComparisonReport {
    pub matched: bool,
    pub oracle_count: usize,
    pub candidate_count: usize,
    pub missing_from_candidate: usize,
    pub extra_in_candidate: usize,
    pub invalid_in_candidate: usize,
}

/// Verifies that `candidate_solutions` matches the exact exhaustive solution set of `spec`
/// produced independently by `TinyOracleSolver` (for small grids `size <= 6`).
pub fn verify_exhaustive_solution_set(
    spec: &PuzzleSpec,
    candidate_solutions: &[Vec<u16>],
    oracle_node_budget: u64,
) -> Result<ExhaustiveComparisonReport, String> {
    let oracle = TinyOracleSolver::solve(spec, 10_000, &[], oracle_node_budget)?;
    if !oracle.exhaustive {
        return Err("tiny oracle reached a node or solution limit during exhaustive comparison".into());
    }

    let oracle_set: BTreeSet<Vec<u16>> = oracle.solutions.into_iter().collect();
    let mut candidate_set = BTreeSet::new();
    let mut invalid_in_candidate = 0usize;

    for sol in candidate_solutions {
        if !DirectChecker::check_solution(spec, sol).valid {
            invalid_in_candidate += 1;
        }
        candidate_set.insert(sol.clone());
    }

    let missing_from_candidate = oracle_set.difference(&candidate_set).count();
    let extra_in_candidate = candidate_set.difference(&oracle_set).count();

    Ok(ExhaustiveComparisonReport {
        matched: missing_from_candidate == 0
            && extra_in_candidate == 0
            && invalid_in_candidate == 0
            && candidate_solutions.len() == candidate_set.len(),
        oracle_count: oracle_set.len(),
        candidate_count: candidate_solutions.len(),
        missing_from_candidate,
        extra_in_candidate,
        invalid_in_candidate,
    })
}
