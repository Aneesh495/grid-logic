//! Markdown and CSV acceptance summary formatters generated directly from verified bundles.

use crate::bundle::BundleManifest;
use crate::perf_bench::PerfBenchmarkReport;
use crate::verifier::BundleVerificationReport;
use std::fmt::Write;

/// Formats a GitHub-flavored Markdown acceptance gate summary directly from `manifest` and `verification`.
pub fn format_acceptance_markdown(
    manifest: &BundleManifest,
    verification: &BundleVerificationReport,
    perf: Option<&PerfBenchmarkReport>,
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "## Acceptance Verification Summary (`{}`)", manifest.run_id);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "- Platform: `{}/{}` ({} CPU threads)",
        manifest.os, manifest.arch, manifest.cpu_threads
    );
    let _ = writeln!(out, "- Deterministic Seed: `{}`", manifest.seed);
    let _ = writeln!(out, "- Schema Version: `{}`", manifest.schema_version);
    let _ = writeln!(out, "- Total Bundle Time: `{} ms`", manifest.total_elapsed_ms);
    let _ = writeln!(
        out,
        "- Strict Independent Verdict: **{}** (`{}` files checked, `{}` holdouts replayed, `{}` corpus records replayed)",
        if verification.accepted { "ACCEPTED" } else { "REJECTED" },
        verification.files_checked,
        verification.holdouts_replayed,
        verification.corpus_records_replayed
    );
    let _ = writeln!(out,
        "- Holdout evidence: `{}` independent exhaustive replays, `{}` distinct-witness checks, `{}` structural-only checks, `{}` bounded reports",
        verification.holdout_oracle_exhaustive,
        verification.holdout_distinct_witnesses,
        verification.holdout_structural_only,
        verification.holdout_bounded_reports
    );
    let _ = writeln!(out,
        "- Corpus uniqueness certificates: `{}` accepted (`{}` independent oracle replays, `{}` structural-only checks)",
        verification.corpus_certificates_verified,
        verification.corpus_oracle_replayed,
        verification.corpus_structural_only
    );
    if !verification.corpus_replay_by_slice.is_empty() {
        let _ = writeln!(out, "\n| Corpus slice | Independent oracle | Structural only |");
        let _ = writeln!(out, "| --- | ---: | ---: |");
        for (slice, coverage) in &verification.corpus_replay_by_slice {
            let _ = writeln!(out, "| `{}` | {} | {} |", slice, coverage.oracle_replayed, coverage.structural_only);
        }
    }
    if !verification.corpus_profile.is_empty() {
        let counts = &verification.corpus_diversity.total;
        let _ = writeln!(out,
            "- Corpus profile: `{}`; `{}` distinct literal puzzles, `{}` D4/symbol classes, `{}` distinct proof hashes",
            verification.corpus_profile, counts.distinct_literal, counts.distinct_d4_symbols,
            counts.distinct_proof_hashes);
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "### Gate Rollup");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Gate ID | Attempted | Completed | Passed | Failed | Elapsed (ms) | Status |");
    let _ = writeln!(out, "| --- | ---: | ---: | ---: | ---: | ---: | --- |");
    for g in &manifest.gates {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} | {} | {} | **{}** |",
            g.gate_id, g.attempted, g.completed, g.passed, g.failed, g.elapsed_ms, g.status
        );
    }

    if !verification.negative_controls.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "### Semantic Negative Controls (Tampered Re-Hashed Claims)");
        let _ = writeln!(out);
        let _ = writeln!(out, "| Control ID | Rejected as Expected | Verifier Reason |");
        let _ = writeln!(out, "| --- | --- | --- |");
        for nc in &verification.negative_controls {
            let _ = writeln!(
                out,
                "| `{}` | `{}` | {} |",
                nc.control_id, nc.rejected_as_expected, nc.verifier_reason
            );
        }
    }

    if let Some(p) = perf {
        let _ = writeln!(out);
        let _ = writeln!(out, "### Measured Benchmark Summary");
        let _ = writeln!(out);
        if let Some(rss) = p.process_rss_kb {
            let _ = writeln!(out, "- Process RSS: `{rss} KB`");
        }
        if let Some(ref cpu) = p.process_cpu_time_raw {
            let _ = writeln!(out, "- Process CPU Time: `{cpu}`");
        }
        let _ = writeln!(out, "- Interactive Tutor Step: `{} us`", p.interactive_tutor_step_us);
        let _ = writeln!(out, "- Integrated Demo Solve+Verify: `{} ms`", p.interactive_solve_demo_ms);
        let _ = writeln!(out, "- Independent Proof Verify: `{} us`", p.proof_verify_us);
        let _ = writeln!(out, "- Hard 9x9 DLX: `{} us` | CP: `{} us` | SAT: `{} ms`", p.hard_9x9_dlx_us, p.hard_9x9_cp_us, p.hard_9x9_sat_ms);
        let _ = writeln!(out, "- Large Grid Existence: 16x16 `{}` ms | 25x25 `{}` ms", p.size_16x16_ms, p.size_25x25_ms);
    }

    out
}

/// Formats gate rollups into CSV rows for spreadsheet or regression ingestion.
pub fn format_acceptance_csv(manifest: &BundleManifest) -> String {
    let mut out = String::from("gate_id,attempted,completed,passed,failed,elapsed_ms,status\n");
    for g in &manifest.gates {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{}",
            g.gate_id, g.attempted, g.completed, g.passed, g.failed, g.elapsed_ms, g.status
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::GateRollup;

    #[test]
    fn formats_markdown_and_csv_cleanly() {
        let manifest = BundleManifest {
            schema_version: "grid-logic/v1".into(),
            run_id: "gl-run-test".into(),
            seed: 42,
            os: "macos".into(),
            arch: "aarch64".into(),
            cpu_threads: 8,
            total_elapsed_ms: 123,
            gates: vec![GateRollup {
                gate_id: "variant_semantics_and_validation".into(),
                attempted: 8,
                completed: 8,
                passed: 8,
                failed: 0,
                elapsed_ms: 10,
                status: "passed".into(),
            }],
            files: Vec::new(),
        };
        let ver = BundleVerificationReport {
            accepted: true,
            manifest_run_id: "gl-run-test".into(),
            files_checked: 1,
            holdouts_replayed: 12,
            holdout_oracle_exhaustive: 7,
            holdout_distinct_witnesses: 2,
            holdout_structural_only: 2,
            holdout_bounded_reports: 1,
            corpus_records_replayed: 50,
            corpus_certificates_verified: 50,
            corpus_oracle_replayed: 35,
            corpus_structural_only: 15,
            corpus_replay_by_slice: Default::default(),
            corpus_profile: "pilot".into(),
            corpus_diversity: gl_generator::corpus::CorpusDiversity {
                total: gl_generator::corpus::DiversityCounts {
                    records: 50, distinct_literal: 48, distinct_d4_symbols: 40, distinct_proof_hashes: 50,
                },
                by_slice: Default::default(),
            },
            negative_controls: Vec::new(),
            errors: Vec::new(),
        };
        let md = format_acceptance_markdown(&manifest, &ver, None);
        assert!(md.contains("ACCEPTED"));
        assert!(md.contains("`7` independent exhaustive replays, `2` distinct-witness checks, `2` structural-only checks, `1` bounded reports"));
        assert!(md.contains("`35` independent oracle replays, `15` structural-only checks"));
        assert!(md.contains("`48` distinct literal puzzles, `40` D4/symbol classes, `50` distinct proof hashes"));
        assert!(md.contains("variant_semantics_and_validation"));
        let csv = format_acceptance_csv(&manifest);
        assert!(csv.contains("gate_id,attempted"));
    }
}
