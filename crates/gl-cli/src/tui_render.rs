//! Structured terminal table, Unicode box-grid, tutor trace, and verification formatters.

use gl_core::{
    ConnectivityPolicy, PuzzleSpec, RegionLayout, SolveStats, SolveStatus, TypedCertificate,
};
use gl_solver::HeuristicComparisonRow;
use gl_tutor::{DeductionStep, TutorReport};
use gl_verifier::{DirectCheckResult, VerificationVerdict};
use std::fmt::Write;

/// Formats a symbol in base-36 style (`1..=9`, `A..=Z`) or numeric bracket for grids > 35.
pub fn format_symbol(sym: u16, size: usize) -> String {
    if sym == 0 {
        return ".".to_string();
    }
    if size <= 9 || sym <= 9 {
        return sym.to_string();
    }
    if sym <= 35 {
        let ch = ((sym as u8) - 10 + b'A') as char;
        return ch.to_string();
    }
    sym.to_string()
}

/// Renders a Unicode box-drawing board highlighting region boundaries and givens/entries.
pub fn render_unicode_board(spec: &PuzzleSpec, values: &[u16]) -> String {
    let size = spec.dims.size;
    let cell_w = if size > 35 { 3 } else { 2 };
    let mut out = String::new();

    let (br, bc) = match spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => (block_rows, block_cols),
        RegionLayout::Jigsaw { .. } => (size, size),
    };

    let draw_horiz = |out: &mut String, left: &str, mid: &str, right: &str, fill: &str| {
        out.push_str(left);
        for c in 0..size {
            for _ in 0..(cell_w + 1) {
                out.push_str(fill);
            }
            if c + 1 < size {
                let block_border = spec.dims.layout.kind_is_rect() && ((c + 1) % bc == 0);
                out.push_str(if block_border { mid } else { fill });
            }
        }
        out.push_str(right);
        out.push('\n');
    };

    let is_rect = matches!(spec.dims.layout, RegionLayout::Rectangular { .. });
    if is_rect {
        draw_horiz(&mut out, "┌", "┬", "┐", "─");
    }

    for r in 0..size {
        if r > 0 && is_rect && (r % br == 0) {
            draw_horiz(&mut out, "├", "┼", "┤", "─");
        }
        if is_rect {
            out.push('│');
        }
        for c in 0..size {
            let idx = r * size + c;
            let sym = values.get(idx).copied().unwrap_or(0);
            let txt = format_symbol(sym, size);
            let _ = write!(out, " {:>w$}", txt, w = cell_w - 1);
            if c + 1 < size {
                let right_diff_reg = spec.dims.region_of(r, c) != spec.dims.region_of(r, c + 1);
                if right_diff_reg {
                    out.push('│');
                } else {
                    out.push(' ');
                }
            }
        }
        if is_rect {
            out.push('│');
        }
        out.push('\n');
    }

    if is_rect {
        draw_horiz(&mut out, "└", "┴", "┘", "─");
    }
    out
}

trait LayoutHelper {
    fn kind_is_rect(&self) -> bool;
}

impl LayoutHelper for RegionLayout {
    fn kind_is_rect(&self) -> bool {
        matches!(self, RegionLayout::Rectangular { .. })
    }
}

/// Formats a concise variant and geometry header summarizing `spec`.
pub fn format_spec_header(spec: &PuzzleSpec) -> String {
    let size = spec.dims.size;
    let given_cnt = spec.givens.iter().filter(|&&v| v > 0).count();
    let layout_str = match &spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => format!("Rectangular({block_rows}x{block_cols})"),
        RegionLayout::Jigsaw { connectivity, .. } => match connectivity {
            ConnectivityPolicy::Orthogonal4 => "Jigsaw(Orthogonal4)".to_string(),
            ConnectivityPolicy::Diagonal8 => "Jigsaw(Diagonal8)".to_string(),
            ConnectivityPolicy::Unconstrained => "Jigsaw(Unconstrained)".to_string(),
        },
    };
    let variants = spec.variants.enabled_names().join(",");
    format!(
        "Grid={}x{} Layout={} Givens={}/{} Variants=[{}] KillerCages={} Thermos={} Arrows={}",
        size,
        size,
        layout_str,
        given_cnt,
        size * size,
        variants,
        spec.killer_cages.len(),
        spec.thermometers.len(),
        spec.arrows.len(),
    )
}

/// Renders an ASCII table comparing heuristic configurations cleanly.
pub fn format_heuristic_table(rows: &[HeuristicComparisonRow]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<24} {:<16} {:<10} {:>8} {:>9} {:>9}",
        "Profile", "Backend", "Status", "Time(ms)", "Nodes", "Conflicts"
    );
    let _ = writeln!(out, "{}", "-".repeat(82));
    for r in rows {
        let _ = writeln!(
            out,
            "{:<24} {:<16?} {:<10?} {:>8} {:>9} {:>9}",
            r.label, r.backend, r.status, r.elapsed_ms, r.nodes, r.conflicts
        );
    }
    out
}

/// Renders a readable deduction trace log from [`TutorReport`].
pub fn format_tutor_trace_summary(report: &TutorReport, max_steps_to_print: usize) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Tutor Status: {:?} | Max Tier: {:?} | Steps: {} | Remaining: {} | Total Weight: {}",
        report.status,
        report.max_tier,
        report.steps.len(),
        report.remaining_unassigned,
        report.total_weight
    );
    for step in report.steps.iter().take(max_steps_to_print) {
        let _ = writeln!(
            out,
            "  #{:>3} [{:?}] {}: {}",
            step.step_index,
            step.tier,
            step.technique.display_name(),
            step.explanation
        );
    }
    if report.steps.len() > max_steps_to_print {
        let _ = writeln!(
            out,
            "  ... {} additional step(s) omitted ...",
            report.steps.len() - max_steps_to_print
        );
    }
    if let Some(ref bif) = report.bifurcation {
        let _ = writeln!(
            out,
            "Bifurcation Advice: {} ({:?}) -> {}",
            bif.cell_label, bif.candidates, bif.reason
        );
    }
    out
}

/// Renders a crisp status + verification digest across emitted certificates and stats.
pub fn format_solve_outcome_summary(
    status: SolveStatus,
    stats: &SolveStats,
    certs: &[TypedCertificate],
    verdicts: &[VerificationVerdict],
) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Solve Outcome: {:?} | Backend: {:?} | Elapsed: {} ms | Nodes: {} | Conflicts: {} | Propagations: {}",
        status,
        stats.backend,
        stats.elapsed_ms,
        stats.nodes,
        stats.conflicts,
        stats.propagations
    );
    for (idx, cert) in certs.iter().enumerate() {
        let kind = match cert {
            TypedCertificate::Existence(e) => format!("Existence (hash={})", &e.cert_hash[..12.min(e.cert_hash.len())]),
            TypedCertificate::Count(c) => format!(
                "Count (count={}, exhaustive={}, hash={})",
                c.count,
                c.exhaustive,
                &c.cert_hash[..12.min(c.cert_hash.len())]
            ),
            TypedCertificate::Uniqueness(u) => format!("Uniqueness (hash={})", &u.cert_hash[..12.min(u.cert_hash.len())]),
            TypedCertificate::Unsat(u) => format!("Unsat (hash={})", &u.cert_hash[..12.min(u.cert_hash.len())]),
            TypedCertificate::Unresolved(r) => format!("Unresolved ({:?})", r.reason),
        };
        let verdict_str = verdicts
            .get(idx)
            .map(|v| if v.accepted { "VERIFIED" } else { "REJECTED" })
            .unwrap_or("UNCHECKED");
        let _ = writeln!(out, "  Certificate #{}: {} -> {}", idx + 1, kind, verdict_str);
    }
    out
}

/// Formats direct solution rule-check violations cleanly for CLI stderr output.
pub fn format_direct_check_report(res: &DirectCheckResult) -> String {
    if res.valid {
        return "DirectChecker: VALID (all active constraints satisfied)".to_string();
    }
    let mut out = format!("DirectChecker: INVALID ({} violation(s))\n", res.violations.len());
    for v in &res.violations {
        let _ = writeln!(out, "  - {}: {}", v.rule, v.detail);
    }
    out
}

/// Formats a single tutor deduction step into a multi-line inspection block.
pub fn format_single_step_detail(step: &DeductionStep, size: usize) -> String {
    let mut out = format!(
        "[Step {}] {} ({:?}, weight={})\n  Explanation: {}\n",
        step.step_index,
        step.technique.display_name(),
        step.tier,
        step.weight,
        step.explanation
    );
    if !step.placements.is_empty() {
        let items: Vec<String> = step
            .placements
            .iter()
            .map(|p| format!("R{}C{}={}", p.cell / size + 1, p.cell % size + 1, format_symbol(p.symbol, size)))
            .collect();
        let _ = writeln!(out, "  Placements: {}", items.join(", "));
    }
    if !step.eliminations.is_empty() {
        let items: Vec<String> = step
            .eliminations
            .iter()
            .map(|e| format!("R{}C{}!={}", e.cell / size + 1, e.cell % size + 1, format_symbol(e.symbol, size)))
            .collect();
        let _ = writeln!(out, "  Eliminations: {}", items.join(", "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gl_core::GridDims;

    #[test]
    fn unicode_board_and_summary_formatting() {
        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
        spec.givens[0] = 1;
        spec.givens[5] = 4;
        let rendered = render_unicode_board(&spec, &spec.givens);
        assert!(rendered.contains('┌'));
        assert!(rendered.contains('1'));
        assert!(rendered.contains('4'));

        let header = format_spec_header(&spec);
        assert!(header.contains("Grid=4x4"));
        assert!(header.contains("Givens=2/16"));
    }
}
