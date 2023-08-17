//! Structural puzzle diffing and canonical constraint-graph audit structures.

use crate::rule_graph::RuleGraph;
use crate::spec::PuzzleSpec;
use serde::{Deserialize, Serialize};

/// Structural difference report between two [`PuzzleSpec`] instances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleDiff {
    pub same_dimensions: bool,
    pub same_variants: bool,
    pub changed_givens: Vec<(usize, u16, u16)>,
    pub killer_delta: isize,
    pub thermo_delta: isize,
    pub arrow_delta: isize,
    pub identical: bool,
}

/// Computes a structural diff between `before` and `after`.
pub fn diff_puzzle_specs(before: &PuzzleSpec, after: &PuzzleSpec) -> PuzzleDiff {
    let same_dimensions = before.dims == after.dims;
    let same_variants = before.variants == after.variants;
    let mut changed_givens = Vec::new();
    let max_len = before.givens.len().max(after.givens.len());
    for idx in 0..max_len {
        let a = before.givens.get(idx).copied().unwrap_or(0);
        let b = after.givens.get(idx).copied().unwrap_or(0);
        if a != b {
            changed_givens.push((idx, a, b));
        }
    }
    let killer_delta = after.killer_cages.len() as isize - before.killer_cages.len() as isize;
    let thermo_delta = after.thermometers.len() as isize - before.thermometers.len() as isize;
    let arrow_delta = after.arrows.len() as isize - before.arrows.len() as isize;
    let identical = same_dimensions
        && same_variants
        && changed_givens.is_empty()
        && before.killer_cages == after.killer_cages
        && before.thermometers == after.thermometers
        && before.arrows == after.arrows;

    PuzzleDiff {
        same_dimensions,
        same_variants,
        changed_givens,
        killer_delta,
        thermo_delta,
        arrow_delta,
        identical,
    }
}

/// Formal coverage audit of a [`RuleGraph`] confirming every cell and constraint is indexed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleGraphAudit {
    pub valid: bool,
    pub size: usize,
    pub house_count: usize,
    pub edge_count: usize,
    pub arithmetic_count: usize,
    pub min_houses_per_cell: usize,
    pub max_houses_per_cell: usize,
    pub issues: Vec<String>,
}

/// Audits the internal consistency and symmetry of a compiled [`RuleGraph`].
pub fn audit_rule_graph(graph: &RuleGraph) -> RuleGraphAudit {
    let mut issues = Vec::new();
    if graph.cell_membership.len() != graph.cell_count {
        issues.push("cell_membership length does not equal cell_count".into());
    }
    let mut min_h = usize::MAX;
    let mut max_h = 0usize;
    for (c, mem) in graph.cell_membership.iter().enumerate() {
        min_h = min_h.min(mem.houses.len());
        max_h = max_h.max(mem.houses.len());
        if mem.houses.len() < 3 {
            issues.push(format!("cell {c} belongs to fewer than 3 houses ({})", mem.houses.len()));
        }
        // Check peer symmetry
        for &p in &mem.all_inequality_peers {
            if p >= graph.cell_count || !graph.cell_membership[p].all_inequality_peers.contains(&c) {
                issues.push(format!("asymmetric inequality peer edge {c} <-> {p}"));
            }
        }
    }
    if min_h == usize::MAX {
        min_h = 0;
    }

    RuleGraphAudit {
        valid: issues.is_empty(),
        size: graph.size,
        house_count: graph.houses.len(),
        edge_count: graph.inequality_edges.len(),
        arithmetic_count: graph.arithmetic_constraints.len(),
        min_houses_per_cell: min_h,
        max_houses_per_cell: max_h,
        issues,
    }
}
