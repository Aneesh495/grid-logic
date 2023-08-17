//! Formulation resource estimator predicting memory footprint, clause counts, and search bounds.

use crate::coords::ProfileConfig;
use crate::rule_graph::{ArithmeticConstraint, RuleGraph};
use crate::spec::PuzzleSpec;
use serde::{Deserialize, Serialize};

/// Pre-solve resource complexity estimate for a compiled [`RuleGraph`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulationCostEstimate {
    pub grid_size: usize,
    pub cell_count: usize,
    pub open_cells: usize,
    pub full_houses: usize,
    pub inequality_edges: usize,
    pub arithmetic_constraints: usize,
    pub estimated_dlx_columns: usize,
    pub estimated_dlx_rows: usize,
    pub estimated_dlx_bytes: usize,
    pub estimated_sat_vars: usize,
    pub estimated_sat_clauses: usize,
    pub estimated_sat_bytes: usize,
    pub recommended_profile: ProfileConfig,
    pub exceeds_interactive_soft_limit: bool,
    pub advisory_notes: Vec<String>,
}

/// Estimates exact-cover, SAT, and CP resource costs before executing search.
pub fn estimate_formulation_cost(spec: &PuzzleSpec) -> FormulationCostEstimate {
    let graph = RuleGraph::from_spec(spec);
    let size = graph.size;
    let cell_count = graph.cell_count;
    let open_cells = spec.givens.iter().filter(|&&v| v == 0).count();
    let full_houses = graph.full_houses().count();

    let anti_knight_edges = graph
        .inequality_edges
        .iter()
        .filter(|e| matches!(e, crate::rule_graph::InequalityEdge::AntiKnight { .. }))
        .count();
    let strict_less_edges = graph.inequality_edges.len() - anti_knight_edges;

    // Exact Cover estimates
    let estimated_dlx_columns = cell_count + full_houses * size + anti_knight_edges * size;
    let estimated_dlx_rows = open_cells * size + (cell_count - open_cells);
    let estimated_dlx_bytes = estimated_dlx_columns * 48 + estimated_dlx_rows * 6 * 40;

    // SAT CNF estimates
    let primary_vars = cell_count * size;
    let mut aux_vars = 0usize;
    let mut arith_clauses = 0usize;
    for arith in &graph.arithmetic_constraints {
        match arith {
            ArithmeticConstraint::KillerSum { cells, target, .. } => {
                let k = cells.len();
                let states = (*target as usize).min(k * size);
                aux_vars += k * states * size;
                arith_clauses += k * states * size * 4;
            }
            ArithmeticConstraint::ArrowSum { shaft_cells, .. } => {
                let k = shaft_cells.len();
                let states = k * size;
                aux_vars += k * states * size;
                arith_clauses += k * states * size * 4;
            }
        }
    }

    let cell_clauses = cell_count * (1 + (size * size.saturating_sub(1)) / 2);
    let house_clauses = graph.houses.len() * size * (1 + (size * size.saturating_sub(1)) / 2);
    let edge_clauses =
        anti_knight_edges * size + strict_less_edges * (size * (size + 1) / 2);
    let estimated_sat_vars = primary_vars + aux_vars;
    let estimated_sat_clauses = cell_clauses + house_clauses + edge_clauses + arith_clauses;
    let estimated_sat_bytes = estimated_sat_vars * 40 + estimated_sat_clauses * 48;

    let recommended_profile = if size > 25 {
        ProfileConfig::extended()
    } else {
        ProfileConfig::standard()
    };

    let mut advisory_notes = Vec::new();
    if size > 16 && !graph.arithmetic_constraints.is_empty() {
        advisory_notes.push(
            "Large grids with arithmetic constraints incur high CNF auxiliary variable count; prefer CP trail."
                .into(),
        );
    }
    if size > 25 {
        advisory_notes.push(format!(
            "Grid size {size}x{size} uses Extended64 profile; bounded search budgets may report unresolved work."
        ));
    }

    let exceeds_interactive_soft_limit =
        estimated_sat_bytes > 128 * 1024 * 1024 || size >= 25;

    FormulationCostEstimate {
        grid_size: size,
        cell_count,
        open_cells,
        full_houses,
        inequality_edges: graph.inequality_edges.len(),
        arithmetic_constraints: graph.arithmetic_constraints.len(),
        estimated_dlx_columns,
        estimated_dlx_rows,
        estimated_dlx_bytes,
        estimated_sat_vars,
        estimated_sat_clauses,
        estimated_sat_bytes,
        recommended_profile,
        exceeds_interactive_soft_limit,
        advisory_notes,
    }
}
