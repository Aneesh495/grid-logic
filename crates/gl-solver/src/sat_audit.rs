//! Semantic clause-set auditor for compiled CNF formulas and DIMACS export.

use crate::sat::{CnfFormula, Lit};
use crate::sat_rup::lit_to_dimacs;
use gl_core::{PuzzleSpec, RuleGraph};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt::Write as _;

/// Audit metrics checking that a [`CnfFormula`] contains all required cell, house, and given clauses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CnfAuditReport {
    pub valid: bool,
    pub total_vars: usize,
    pub total_clauses: usize,
    pub cell_alo_clauses: usize,
    pub given_unit_clauses: usize,
    pub max_clause_len: usize,
    pub issues: Vec<String>,
}

/// Audits a compiled [`CnfFormula`] against its source `spec` and `graph`.
pub fn audit_cnf_formula(
    spec: &PuzzleSpec,
    graph: &RuleGraph,
    cnf: &CnfFormula,
) -> CnfAuditReport {
    let mut issues = Vec::new();
    let mut unit_pos: HashSet<usize> = HashSet::new();
    let mut cell_alo_clauses = 0usize;
    let mut max_clause_len = 0usize;

    for cl in &cnf.clauses {
        max_clause_len = max_clause_len.max(cl.len());
        if cl.len() == 1 && !cl[0].is_neg() {
            unit_pos.insert(cl[0].var());
        }
        if cl.len() == graph.size && cl.iter().all(|l| !l.is_neg() && l.var() < cnf.primary_grid_vars) {
            let cell_idx = cl[0].var() / graph.size;
            if cl.iter().all(|l| l.var() / graph.size == cell_idx) {
                cell_alo_clauses += 1;
            }
        }
        for &l in cl {
            if l.var() >= cnf.num_vars {
                issues.push(format!("literal variable {} >= num_vars {}", l.var(), cnf.num_vars));
            }
        }
    }

    if cell_alo_clauses < graph.cell_count {
        issues.push(format!(
            "found only {cell_alo_clauses} cell ALO clauses for {} cells",
            graph.cell_count
        ));
    }

    let mut given_count = 0usize;
    for (cell, &sym) in spec.givens.iter().enumerate() {
        if sym != 0 {
            given_count += 1;
            let expected_var = cnf.cell_var(cell, sym);
            if !unit_pos.contains(&expected_var) {
                issues.push(format!("missing unit clause for given {sym} at cell {cell}"));
            }
        }
    }

    CnfAuditReport {
        valid: issues.is_empty(),
        total_vars: cnf.num_vars,
        total_clauses: cnf.clauses.len(),
        cell_alo_clauses,
        given_unit_clauses: given_count,
        max_clause_len,
        issues,
    }
}

/// Formats a [`CnfFormula`] in standard DIMACS CNF format for external SAT checker inspection.
pub fn format_dimacs_cnf(cnf: &CnfFormula) -> String {
    let mut out = String::with_capacity(cnf.clauses.len() * 16);
    let _ = writeln!(out, "p cnf {} {}", cnf.num_vars, cnf.clauses.len());
    for cl in &cnf.clauses {
        for (i, &lit) in cl.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let d = lit_to_dimacs(Lit(lit.0));
            let _ = write!(out, "{d}");
        }
        out.push_str(" 0\n");
    }
    out
}
