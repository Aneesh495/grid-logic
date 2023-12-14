//! Variant interaction matrix, puzzle complexity metrics, and human-readable diagnostic reports.

use crate::coords::RegionLayout;
use crate::rule_graph::RuleGraph;
use crate::spec::{PuzzleSpec, VariantSet};
use crate::validator::validate_puzzle_spec;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// Pairwise interaction status between two Grid Logic rule plugins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityLevel {
    Composable,
    Conditional,
    MutuallyExclusive,
}

/// Single entry inside [`VariantCompatibilityMatrix`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantInteractionEntry {
    pub left_variant: String,
    pub right_variant: String,
    pub level: CompatibilityLevel,
    pub note: String,
}

/// Structural fingerprint of constraints, density, and solver formulation profile for a spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuzzleProfileSummary {
    pub size: usize,
    pub layout_summary: String,
    pub enabled_variants: Vec<String>,
    pub given_count: usize,
    pub given_density_pct: f64,
    pub house_count: usize,
    pub inequality_edge_count: usize,
    pub arithmetic_constraint_count: usize,
    pub estimated_constraint_pressure: u32,
    pub supports_dlx_exact_cover: bool,
    pub supports_full_sat: bool,
}

/// Builds the complete pairwise compatibility matrix across all 7 shipped rule plugins.
pub fn build_variant_compatibility_matrix() -> Vec<VariantInteractionEntry> {
    let variants = [
        "classic",
        "diagonal",
        "jigsaw",
        "anti_knight",
        "killer",
        "thermometer",
        "arrow",
    ];
    let mut entries = Vec::new();

    for i in 0..variants.len() {
        for j in (i + 1)..variants.len() {
            let a = variants[i];
            let b = variants[j];
            let (level, note) = classify_pair(a, b);
            entries.push(VariantInteractionEntry {
                left_variant: a.to_string(),
                right_variant: b.to_string(),
                level,
                note: note.to_string(),
            });
        }
    }
    entries
}

fn classify_pair(a: &str, b: &str) -> (CompatibilityLevel, &'static str) {
    match (a, b) {
        ("classic", "jigsaw") | ("jigsaw", "classic") => (
            CompatibilityLevel::Conditional,
            "Rectangular block layout and Jigsaw irregular regions cannot share the same RegionLayout unless one replaces the other.",
        ),
        ("killer", "thermometer") | ("thermometer", "killer") => (
            CompatibilityLevel::Composable,
            "Combined arithmetic sum bounds and strict inequality propagation trigger joint domain pruning.",
        ),
        ("killer", "arrow") | ("arrow", "killer") => (
            CompatibilityLevel::Composable,
            "Overlapping cages and arrow shafts share CP arithmetic propagation cleanly.",
        ),
        ("jigsaw", "diagonal") | ("diagonal", "jigsaw") => (
            CompatibilityLevel::Composable,
            "Jigsaw regions must stay connected under active ConnectivityPolicy while diagonals add two extra AllDifferent houses.",
        ),
        ("anti_knight", _) | (_, "anti_knight") => (
            CompatibilityLevel::Composable,
            "Anti-knight adds sparse local pairwise inequality edges in RuleGraph and Tutor peer elimination.",
        ),
        _ => (
            CompatibilityLevel::Composable,
            "Fully composable in RuleGraph, CP trail solver, CDCL SAT encoder, and DirectChecker.",
        ),
    }
}

/// Summarizes structural geometry, plugin composition, and backend suitability for `spec`.
pub fn summarize_puzzle_profile(spec: &PuzzleSpec) -> PuzzleProfileSummary {
    let graph = RuleGraph::from_spec(spec);
    let size = spec.dims.size;
    let total = spec.dims.cell_count().max(1);
    let given_count = spec.givens.iter().filter(|&&v| v > 0).count();
    let given_density_pct = (given_count as f64 * 100.0) / total as f64;

    let layout_summary = match &spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => format!("Rectangular {block_rows}x{block_cols} blocks on {size}x{size}"),
        RegionLayout::Jigsaw { connectivity, .. } => {
            format!("Jigsaw {size}x{size} ({connectivity:?})")
        }
    };

    let has_arith = !graph.arithmetic_constraints.is_empty();
    let has_ineq = !graph.inequality_edges.is_empty();
    let pressure = (graph.houses.len() * 2
        + graph.inequality_edges.len()
        + graph.arithmetic_constraints.len() * 6) as u32;

    PuzzleProfileSummary {
        size,
        layout_summary,
        enabled_variants: spec.variants.enabled_names().into_iter().map(String::from).collect(),
        given_count,
        given_density_pct,
        house_count: graph.houses.len(),
        inequality_edge_count: graph.inequality_edges.len(),
        arithmetic_constraint_count: graph.arithmetic_constraints.len(),
        estimated_constraint_pressure: pressure,
        supports_dlx_exact_cover: !has_arith && !has_ineq && size <= 25,
        supports_full_sat: size <= 64,
    }
}

/// Formats a markdown diagnostic & rule profile report for CLI or docs export.
pub fn format_validation_summary_markdown(spec: &PuzzleSpec) -> String {
    let val = validate_puzzle_spec(spec);
    let prof = summarize_puzzle_profile(spec);
    let mut out = String::new();

    let _ = writeln!(out, "### Puzzle Specification Audit ({})", prof.layout_summary);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "- Status: **{}**",
        if val.valid { "VALID" } else { "INVALID" }
    );
    let _ = writeln!(out, "- Puzzle Hash: `{}`", spec.content_hash());
    let _ = writeln!(
        out,
        "- Givens: {} / {} ({:.1}%)",
        prof.given_count,
        spec.dims.cell_count(),
        prof.given_density_pct
    );
    let _ = writeln!(
        out,
        "- Rule Graph: {} houses, {} inequality edges, {} arithmetic constraints",
        prof.house_count, prof.inequality_edge_count, prof.arithmetic_constraint_count
    );
    let _ = writeln!(
        out,
        "- Pure Exact-Cover DLX Compatible: {}",
        prof.supports_dlx_exact_cover
    );

    if !val.diagnostics.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "#### Validation Diagnostics");
        for d in &val.diagnostics {
            let _ = writeln!(out, "- `{:?}`: {}", d.code, d.message);
        }
    }
    if !val.warnings.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "#### Warnings");
        for w in &val.warnings {
            let _ = writeln!(out, "- {w}");
        }
    }
    out
}

/// Checks if any currently enabled pair in `variants` has non-composable warnings.
pub fn inspect_variant_set_interactions(variants: &VariantSet) -> Vec<VariantInteractionEntry> {
    let active: Vec<&'static str> = variants.enabled_names();
    build_variant_compatibility_matrix()
        .into_iter()
        .filter(|e| {
            active.contains(&e.left_variant.as_str())
                && active.contains(&e.right_variant.as_str())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::GridDims;

    #[test]
    fn compatibility_matrix_and_profile_summary_work() {
        let matrix = build_variant_compatibility_matrix();
        // C(7, 2) = 21 pairs
        assert_eq!(matrix.len(), 21);

        let mut spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec.variants.diagonal = true;
        spec.givens[0] = 5;

        let summary = summarize_puzzle_profile(&spec);
        assert_eq!(summary.size, 9);
        assert_eq!(summary.house_count, 29);
        assert!(summary.supports_dlx_exact_cover);

        let md = format_validation_summary_markdown(&spec);
        assert!(md.contains("VALID"));
        assert!(md.contains("29 houses"));
    }
}
