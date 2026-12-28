//! Additional CLI commands for SVG export, formulation cost estimation, rule-graph audit,
//! and multi-backend cross-checking.

use crate::commands::load_puzzle_input;
use gl_core::{
    audit_rule_graph, estimate_formulation_cost, render_puzzle_svg, validate_puzzle_spec,
    RuleGraph, SolverBudget, SvgRenderOptions,
};
use gl_generator::synthesize_crosscheck_board;
use gl_solver::cross_validate_backends;
use std::fs;
use std::path::Path;

pub fn cmd_export_svg(
    input: &str,
    block_rows: usize,
    block_cols: usize,
    out_svg: &Path,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let svg = render_puzzle_svg(&spec, &SvgRenderOptions::default());
    if let Some(parent) = out_svg.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    fs::write(out_svg, &svg).map_err(|e| e.to_string())?;
    println!("Wrote SVG board ({} bytes) to {}", svg.len(), out_svg.display());
    Ok(0)
}

pub fn cmd_cost_estimate(
    input: &str,
    block_rows: usize,
    block_cols: usize,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let est = estimate_formulation_cost(&spec);
    println!("{}", serde_json::to_string_pretty(&est).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_audit_spec(
    input: &str,
    block_rows: usize,
    block_cols: usize,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let validation = validate_puzzle_spec(&spec);
    let graph = RuleGraph::from_spec(&spec);
    let audit = audit_rule_graph(&graph);
    let payload = serde_json::json!({
        "puzzle_hash": spec.content_hash(),
        "validation": validation,
        "rule_graph_audit": audit,
    });
    println!("{}", serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?);
    Ok(if validation.valid && audit.valid { 0 } else { 1 })
}

pub fn cmd_cross_check(seed: u64, count: usize) -> Result<i32, String> {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut inconclusive = 0usize;
    let budget = SolverBudget::interactive();
    for i in 0..count {
        let (_cat, spec) = synthesize_crosscheck_board(seed, i);
        let res = cross_validate_backends(&spec, 2, budget);
        if res.independently_agreed() {
            passed += 1;
        } else if res.agreed {
            inconclusive += 1;
        } else {
            failed += 1;
        }
    }
    let summary = serde_json::json!({
        "seed": seed,
        "attempted": count,
        "agreed": passed,
        "inconclusive": inconclusive,
        "disagreed": failed
    });
    println!("{}", serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?);
    Ok(if failed == 0 { 0 } else { 1 })
}

pub fn cmd_render_board(
    input: &str,
    block_rows: usize,
    block_cols: usize,
    with_tutor: bool,
    with_solve: bool,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    println!("{}", crate::tui_render::format_spec_header(&spec));
    println!("{}", crate::tui_render::render_unicode_board(&spec, &spec.givens));
    if with_tutor {
        let rep = gl_tutor::HumanTutor::solve_human(&spec, 200)?;
        println!("{}", crate::tui_render::format_tutor_trace_summary(&rep, 12));
        if let Some(first) = rep.steps.first() {
            println!("{}", crate::tui_render::format_single_step_detail(first, spec.dims.size));
        }
    }
    if with_solve {
        let resp = gl_solver::SolverEngine::solve_and_prove_uniqueness(
            &spec,
            gl_solver::SolverStrategy::Auto,
            SolverBudget::interactive(),
            gl_core::CancellationToken::new(),
        );
        let verdicts: Vec<_> = resp
            .certificates
            .iter()
            .map(|c| gl_verifier::CertificateVerifier::verify(&spec, c, 100_000))
            .collect();
        println!(
            "{}",
            crate::tui_render::format_solve_outcome_summary(
                resp.status,
                &resp.stats,
                &resp.certificates,
                &verdicts,
            )
        );
        if let Some(sol) = resp.certificates.iter().find_map(|c| match c {
            gl_core::TypedCertificate::Uniqueness(u) => Some(&u.solution),
            gl_core::TypedCertificate::Existence(e) => Some(&e.solution),
            _ => None,
        }) {
            let direct = gl_verifier::DirectChecker::check_solution(&spec, sol);
            println!("{}", crate::tui_render::format_direct_check_report(&direct));
        }
        let rows = gl_solver::SolverEngine::compare_heuristics(&spec, SolverBudget::interactive());
        println!("{}", crate::tui_render::format_heuristic_table(&rows));
    }
    Ok(0)
}
