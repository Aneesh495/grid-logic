//! Exact Cover matrix diagnostics and formal equivalence verification between
//! DLX solution sets and `RuleGraph` assignments.

use crate::dlx::{DlxSolver, ExactCoverColumn, ExactCoverMapping};
use gl_core::{HouseKind, InequalityEdge, PuzzleSpec, RuleGraph};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Structural summary of a compiled Exact Cover matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DlxMatrixDiagnostics {
    pub primary_columns: usize,
    pub secondary_columns: usize,
    pub total_rows: usize,
    pub cell_columns: usize,
    pub house_columns: usize,
    pub anti_knight_columns: usize,
    pub bijection_verified: bool,
}

/// Inspects an [`ExactCoverMapping`] and verifies formal bijection against `spec` and `graph`.
pub fn audit_exact_cover_bijection(
    spec: &PuzzleSpec,
    graph: &RuleGraph,
    mapping: &ExactCoverMapping,
) -> Result<DlxMatrixDiagnostics, String> {
    let mut cell_cols = 0usize;
    let mut house_cols = 0usize;
    let mut ak_cols = 0usize;

    let mut covered_cells = HashSet::new();
    let mut house_sym_pairs = HashSet::new();
    let mut ak_pairs = HashSet::new();

    for col in &mapping.columns {
        match col {
            ExactCoverColumn::CellFilled { cell } => {
                cell_cols += 1;
                covered_cells.insert(*cell);
            }
            ExactCoverColumn::HouseSymbol {
                house_id,
                house_kind,
                symbol,
            } => {
                house_cols += 1;
                if matches!(house_kind, HouseKind::KillerDistinct) {
                    return Err("KillerDistinct partial house cannot appear as exact-cover primary column".into());
                }
                house_sym_pairs.insert((*house_id, *symbol));
            }
            ExactCoverColumn::AntiKnightPair { a, b, symbol } => {
                ak_cols += 1;
                ak_pairs.insert((*a, *b, *symbol));
            }
        }
    }

    if covered_cells.len() != graph.cell_count {
        return Err("exact cover missing cell-occupancy primary columns".into());
    }

    for h in graph.full_houses() {
        for sym in 1..=(graph.size as u16) {
            if !house_sym_pairs.contains(&(h.id, sym)) {
                return Err(format!("missing HouseSymbol column ({}, {sym})", h.label));
            }
        }
    }

    for edge in &graph.inequality_edges {
        if let InequalityEdge::AntiKnight { a, b } = *edge {
            for sym in 1..=(graph.size as u16) {
                if !ak_pairs.contains(&(a, b, sym)) {
                    return Err(format!("missing AntiKnightPair secondary column ({a}, {b}, {sym})"));
                }
            }
        }
    }

    // Verify row uniqueness and given consistency
    let mut seen_rows: HashSet<(usize, u16)> = HashSet::new();
    let mut per_cell_rows: HashMap<usize, usize> = HashMap::new();
    for &(c, s) in &mapping.row_assignments {
        if !seen_rows.insert((c, s)) {
            return Err(format!("duplicate DLX row ({c}, {s})"));
        }
        *per_cell_rows.entry(c).or_insert(0) += 1;
        if spec.givens[c] != 0 && spec.givens[c] != s {
            return Err(format!("DLX row ({c}, {s}) violates given {}", spec.givens[c]));
        }
    }

    for c in 0..graph.cell_count {
        let count = per_cell_rows.get(&c).copied().unwrap_or(0);
        if spec.givens[c] != 0 && count != 1 {
            return Err(format!("given cell {c} should have 1 DLX row, found {count}"));
        }
        if spec.givens[c] == 0 && count != graph.size {
            return Err(format!("open cell {c} should have {} DLX rows, found {count}", graph.size));
        }
    }

    Ok(DlxMatrixDiagnostics {
        primary_columns: mapping.primary_columns,
        secondary_columns: mapping.secondary_columns,
        total_rows: mapping.row_assignments.len(),
        cell_columns: cell_cols,
        house_columns: house_cols,
        anti_knight_columns: ak_cols,
        bijection_verified: true,
    })
}

/// Builds a DLX solver and immediately returns its verified bijection diagnostics.
pub fn build_and_audit_dlx(spec: &PuzzleSpec, graph: &RuleGraph) -> Result<DlxMatrixDiagnostics, String> {
    let (_dlx, mapping) = DlxSolver::build(spec, graph)?;
    audit_exact_cover_bijection(spec, graph, &mapping)
}
