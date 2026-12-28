//! Acceptance workload runner generating the complete evidence bundle across all gates.

use crate::adversarial::run_adversarial_gate;
use crate::bundle::*;
use crate::perf_bench::run_perf_benchmarks;
use gl_core::{
    validate_puzzle_spec, write_atomic_json, CancellationToken, ConnectivityPolicy, GridDims,
    KillerCage, ProfileConfig, PuzzleSpec, RegionLayout, SolveStatus, SolverBudget, Thermometer,
    ValidationCode, SCHEMA_VERSION,
};
use gl_generator::{
    curated_holdout_fixtures, default_5000_corpus_plan, generate_verified_corpus,
    synthesize_crosscheck_board, FixtureExpectation,
};
use gl_ocr::{recognize_grid, render_grid_image, LumaImage};
use gl_server::presets::integrated_diagonal_killer_demo_spec;
use gl_solver::{EngineResponse, SolverEngine, SolverStrategy};
use gl_solver::portfolio::{compare_backend_responses, cross_validate_backends_with};
use gl_tutor::{HumanTutor, TutorBoard};
use gl_verifier::{
    evaluate_holdout_case, CertificateVerifier, HoldoutExpectedStatus, TinyOracleSolver,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

pub fn run_acceptance(
    out_dir: &Path,
    seed: u64,
    crosscheck_count: usize,
    full_corpus: bool,
) -> Result<BundleManifest, String> {
    let run_started = Instant::now();
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let run_id = format!("gl-run-{seed}");

    let mut gates = Vec::new();

    // Gate 1: Exhaustive small-case variant semantics & invalid-combination validation
    let g1_t = Instant::now();
    let (g1_attempted, g1_passed, g1_failed) = run_small_exhaustive_and_invalid_gate(out_dir)?;
    gates.push(GateRollup {
        gate_id: "variant_semantics_and_validation".into(),
        attempted: g1_attempted,
        completed: g1_attempted,
        passed: g1_passed,
        failed: g1_failed,
        elapsed_ms: g1_t.elapsed().as_millis() as u64,
        status: if g1_failed == 0 { "passed" } else { "failed" }.into(),
    });

    // Gate 2: 10,000-board cross-check + large grid & cancellation checks
    let g2_t = Instant::now();
    let cc_summary = run_crosscheck_gate(out_dir, seed, crosscheck_count)?;
    gates.push(GateRollup {
        gate_id: "crosscheck_10k_and_large_cancel".into(),
        attempted: cc_summary.total_attempted,
        completed: cc_summary.total_completed,
        passed: cc_summary.agreed,
        failed: cc_summary.disagreed,
        elapsed_ms: g2_t.elapsed().as_millis() as u64,
        status: if cc_summary.disagreed == 0
            && cc_summary.total_completed == cc_summary.total_attempted
            && cc_summary.agreed == cc_summary.total_attempted
        {
            "passed"
        } else {
            "failed"
        }
        .into(),
    });

    // Gate 3: Holdout oracle match across Unique, Multiple, Unsat, and BudgetOrLarge
    let g3_t = Instant::now();
    let holdouts = run_holdout_gate(out_dir)?;
    let g3_passed = holdouts
        .iter()
        .filter(|h| h.check_record.oracle_agreed && h.check_record.certificate_accepted)
        .count();
    let g3_failed = holdouts.len() - g3_passed;
    gates.push(GateRollup {
        gate_id: "holdout_oracle_match".into(),
        attempted: holdouts.len(),
        completed: holdouts.len(),
        passed: g3_passed,
        failed: g3_failed,
        elapsed_ms: g3_t.elapsed().as_millis() as u64,
        status: if g3_failed == 0 { "passed" } else { "failed" }.into(),
    });

    // Gate 4: 5,000+ seeded verified puzzle corpus
    let g4_t = Instant::now();
    let corpus_dir = out_dir.join("corpus");
    let plan = if full_corpus {
        gl_generator::corpus::diverse_full_corpus_plan()
    } else {
        // Fast CI profile scales down while preserving every slice
        default_5000_corpus_plan()
            .into_iter()
            .map(|mut s| {
                s.count = (s.count / 100).max(1);
                s
            })
            .collect()
    };
    let manifest = generate_verified_corpus(seed, &plan, &corpus_dir)?;
    let g4_failed = manifest.total_requested.saturating_sub(manifest.total_verified);
    let diverse = !full_corpus || manifest.diversity.as_ref().is_some_and(|d| d.total.distinct_d4_symbols >= gl_generator::corpus::DIVERSE_FULL_MINIMUM);
    gates.push(GateRollup {
        gate_id: "seeded_verified_corpus".into(),
        attempted: manifest.total_requested,
        completed: manifest.total_verified,
        passed: manifest.total_verified,
        failed: g4_failed,
        elapsed_ms: g4_t.elapsed().as_millis() as u64,
        status: if g4_failed == 0 && diverse { "passed" } else { "failed" }.into(),
    });

    // Gate 5: Integrated Diagonal Killer Demo + OCR roundtrip gate
    let g5_t = Instant::now();
    let (demo_ok, ocr_ok) = run_demo_and_ocr_gate(out_dir)?;
    let _perf = run_perf_benchmarks(out_dir)?;
    let g5_passed = (demo_ok as usize) + (ocr_ok as usize);
    let g5_failed = 2 - g5_passed;
    gates.push(GateRollup {
        gate_id: "integrated_demo_and_ocr".into(),
        attempted: 2,
        completed: 2,
        passed: g5_passed,
        failed: g5_failed,
        elapsed_ms: g5_t.elapsed().as_millis() as u64,
        status: if g5_failed == 0 { "passed" } else { "failed" }.into(),
    });

    // Gate 6: Adversarial boundary dimensions, cancellation, validation, and malformed certificate rejections
    let g6_t = Instant::now();
    let (g6_attempted, g6_passed, g6_failed) = run_adversarial_gate(out_dir)?;
    gates.push(GateRollup {
        gate_id: "adversarial_boundaries_and_certificates".into(),
        attempted: g6_attempted,
        completed: g6_attempted,
        passed: g6_passed,
        failed: g6_failed,
        elapsed_ms: g6_t.elapsed().as_millis() as u64,
        status: if g6_failed == 0 { "passed" } else { "failed" }.into(),
    });

    let files = build_file_entries(
        out_dir,
        &[
            "variant_exhaustive_report.json",
            "crosscheck_summary.json",
            "holdout_results.json",
            "corpus/manifest.json",
            "corpus/corpus.jsonl",
            "demo_bundle.json",
            "ocr_check.json",
            "perf_metrics.json",
            "adversarial_report.json",
        ],
    )?;

    let bundle_manifest = BundleManifest {
        schema_version: SCHEMA_VERSION.to_string(),
        run_id,
        seed,
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        cpu_threads: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        total_elapsed_ms: run_started.elapsed().as_millis() as u64,
        gates,
        files,
    };

    write_atomic_json(&out_dir.join("bundle_manifest.json"), &bundle_manifest)
        .map_err(|e| e.to_string())?;
    Ok(bundle_manifest)
}

fn run_small_exhaustive_and_invalid_gate(out_dir: &Path) -> Result<(usize, usize, usize), String> {
    let mut records = Vec::new();
    let mut passed = 0usize;
    let mut failed = 0usize;

    // Exhaustive 4x4 enumeration across Classic, Diagonal, Anti-Knight, Jigsaw, Killer, Thermo, Arrow
    let mut classic4 = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    classic4.givens[0] = 1;
    let mut diag4 = classic4.clone();
    diag4.variants.diagonal = true;

    let mut jig4 = PuzzleSpec::new_classic(GridDims {
        size: 4,
        layout: RegionLayout::jigsaw(
            vec![0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 3, 3, 2, 2, 3, 3],
            ConnectivityPolicy::Orthogonal4,
        ),
    });
    jig4.variants.classic = false;
    jig4.variants.jigsaw = true;
    jig4.givens[0] = 1;

    let mut killer4 = classic4.clone();
    killer4.variants.killer = true;
    killer4.killer_cages.push(KillerCage {
        id: "K1".into(),
        cells: vec![0, 1],
        target: 3,
        distinct: true,
    });

    let mut thermo4 = classic4.clone();
    thermo4.variants.thermometer = true;
    thermo4.thermometers.push(Thermometer {
        id: "T1".into(),
        cells: vec![0, 1, 2, 3],
    });

    let mut arrow4 = classic4.clone();
    arrow4.variants.arrow = true;
    arrow4.arrows.push(gl_core::ArrowConstraint {
        id: "A1".into(),
        bulb_cells: vec![1],
        shaft_cells: vec![0, 4],
        base_size_pill: false,
    });
    let mut knight4 = classic4.clone();
    knight4.variants.anti_knight = true;
    let mut mixed4 = arrow4.clone();
    mixed4.variants.anti_knight = true;

    let cases = [
        ("exhaustive_arrow_4x4", arrow4),
        ("exhaustive_anti_knight_4x4", knight4),
        ("exhaustive_arrow_anti_knight_4x4", mixed4),
        ("exhaustive_classic_4x4", classic4),
        ("exhaustive_diagonal_4x4", diag4),
        ("exhaustive_jigsaw_4x4", jig4),
        ("exhaustive_killer_4x4", killer4),
        ("exhaustive_thermo_4x4", thermo4),
    ];

    for (name, spec) in cases {
        let oracle = TinyOracleSolver::solve(&spec, 500, &[], 500_000)?;
        let cp = SolverEngine::count_with_certificates(
            &spec,
            500,
            SolverStrategy::CpTrail,
            SolverBudget::default(),
            CancellationToken::new(),
        );
        let sat = SolverEngine::count_with_certificates(
            &spec,
            500,
            SolverStrategy::Sat,
            SolverBudget::default(),
            CancellationToken::new(),
        );
        let count = |certs: &[gl_core::TypedCertificate]| {
            certs.iter().find_map(|c| match c {
                gl_core::TypedCertificate::Count(cc) if cc.exhaustive => Some(cc.count),
                _ => None,
            })
        };
        let cp_count = count(&cp.certificates);
        let sat_count = count(&sat.certificates);
        let ok = oracle.exhaustive
            && cp_count == Some(oracle.solutions.len())
            && cp_count == sat_count;
        if ok {
            passed += 1;
        } else {
            failed += 1;
        }
        records.push(serde_json::json!({
            "case": name,
            "oracle_count": oracle.solutions.len(),
            "cp_count": cp_count,
            "sat_count": sat_count,
            "ok": ok
        }));
    }

    // Invalid dimension / variant combination / symbol checks
    let mut bad_dim = PuzzleSpec::new_classic(GridDims {
        size: 5,
        layout: RegionLayout::Rectangular {
            block_rows: 2,
            block_cols: 2,
        },
    });
    bad_dim.givens = vec![0; 25];
    let r_dim = validate_puzzle_spec(&bad_dim);
    let ok_dim = !r_dim.valid
        && r_dim
            .diagnostics
            .iter()
            .any(|d| d.code == ValidationCode::BlockProductMismatch);

    let mut bad_sym = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    bad_sym.givens[0] = 9;
    let r_sym = validate_puzzle_spec(&bad_sym);
    let ok_sym = !r_sym.valid
        && r_sym
            .diagnostics
            .iter()
            .any(|d| d.code == ValidationCode::IllegalSymbol);

    let mut bad_combo = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    bad_combo.variants.jigsaw = true;
    let r_combo = validate_puzzle_spec(&bad_combo);
    let ok_combo = !r_combo.valid
        && r_combo
            .diagnostics
            .iter()
            .any(|d| d.code == ValidationCode::IncompatibleVariantCombination);

    for (name, ok) in [
        ("invalid_block_product", ok_dim),
        ("illegal_symbol", ok_sym),
        ("incompatible_classic_jigsaw", ok_combo),
    ] {
        if ok {
            passed += 1;
        } else {
            failed += 1;
        }
        records.push(serde_json::json!({ "case": name, "ok": ok }));
    }

    write_atomic_json(&out_dir.join("variant_exhaustive_report.json"), &records)
        .map_err(|e| e.to_string())?;
    Ok((passed + failed, passed, failed))
}

// A decisive outcome must carry evidence of that exact outcome, not simply
// an empty list for which all() returns true. The verifier checks every
// provided witness; the independent bounded oracle is accounted separately.
fn response_evidence_valid(spec: &PuzzleSpec, response: &EngineResponse) -> bool {
    use gl_core::TypedCertificate as Cert;
    let required = match response.status {
        SolveStatus::Unique => response.certificates.iter().any(|c| matches!(c, Cert::Uniqueness(_))),
        SolveStatus::Multiple => response.certificates.iter().any(|c| matches!(c, Cert::Count(n) if n.count >= 2)),
        SolveStatus::Unsat => response.certificates.iter().any(|c| matches!(c, Cert::Unsat(_))),
        SolveStatus::BudgetExceeded | SolveStatus::Cancelled => response.certificates.iter().any(|c| matches!(c, Cert::Unresolved(_))),
        SolveStatus::InvalidSpec => false,
    };
    if !required {
        eprintln!("cross-check missing outcome evidence: {} {:?} {:?}", spec.content_hash(), response.stats.backend, response.status);
        return false;
    }
    for cert in &response.certificates {
        let verdict = CertificateVerifier::verify(spec, cert, 0);
        if !verdict.accepted {
            eprintln!("cross-check certificate rejected: {} {:?} {:?}: {}", spec.content_hash(), response.stats.backend, response.status, verdict.reason);
            return false;
        }
    }
    true
}

fn run_crosscheck_gate(
    out_dir: &Path,
    seed: u64,
    count: usize,
) -> Result<CrossCheckSummary, String> {
    let t0 = Instant::now();
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(count.max(1));

    let indices: Vec<usize> = (0..count).collect();
    let chunk_size = count.div_ceil(workers).max(1);

    // category, noncontradiction, independent agreement, deep sample, oracle result
    let mut partial_results: Vec<(String, bool, bool, bool, Option<bool>)> = Vec::with_capacity(count);
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for chunk in indices.chunks(chunk_size) {
            handles.push(s.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for &idx in chunk {
                    let (cat, spec) = synthesize_crosscheck_board(seed, idx);
                    let budget = SolverBudget {
                        max_nodes: Some(50_000),
                        max_conflicts: Some(15_000),
                        max_time_ms: Some(1_000),
                        max_solutions: 2,
                        memory_cap_bytes: Some(64 * 1024 * 1024),
                    };
                    // Generator categories repeat every 16 indices. Select complete
                    // blocks, not every tenth index (which aliases only even phases).
                    let deep = (idx / 16) % 10 == 0;
                    let mut oracle_conclusive = None;
                    let (ok, independent) = if deep {
                        let mut evidence_valid = true;
                        let b = cross_validate_backends_with(&spec, 2, budget, |r| {
                            evidence_valid &= response_evidence_valid(&spec, r);
                        });
                        let mut ok = b.agreed && evidence_valid;
                        if spec.dims.size <= 6 {
                            oracle_conclusive = Some(false);
                            if let Ok(o) = TinyOracleSolver::solve(&spec, 2, &[], 50_000) {
                                let decisive = o.exhaustive || o.solutions.len() >= 2;
                                oracle_conclusive = Some(decisive);
                                let expected = match o.solutions.len() {
                                    0 => SolveStatus::Unsat,
                                    1 => SolveStatus::Unique,
                                    _ => SolveStatus::Multiple,
                                };
                                if decisive && matches!(b.status, SolveStatus::Unique | SolveStatus::Multiple | SolveStatus::Unsat) && b.status != expected {
                                    ok = false;
                                }
                            }
                        }
                        if !ok {
                            eprintln!("cross-check deep disagreement: index {idx}, {cat}, {:?}", b.details);
                        }
                        (ok, ok && b.independently_agreed())
                    } else {
                        let cp = SolverEngine::count_with_certificates(
                            &spec, 2, SolverStrategy::CpTrail, budget, CancellationToken::new(),
                        );
                        let alt_strat = if !spec.variants.killer
                            && !spec.variants.thermometer
                            && !spec.variants.arrow
                        {
                            SolverStrategy::Dlx
                        } else {
                            SolverStrategy::Sat
                        };
                        let alt = SolverEngine::count_with_certificates(
                            &spec, 2, alt_strat, budget, CancellationToken::new(),
                        );
                        let responses = [cp, alt];
                        let b = compare_backend_responses(&responses);
                        let ok = b.agreed && responses.iter().all(|r| response_evidence_valid(&spec, r));
                        if !ok { eprintln!("cross-check fast disagreement: index {idx}, {cat}, {:?}", b.details); }
                        (ok, ok && b.independently_agreed())
                    };
                    local.push((cat, ok, independent, deep, oracle_conclusive));
                }
                local
            }));
        }
        for h in handles {
            if let Ok(v) = h.join() {
                partial_results.extend(v);
            }
        }
    });

    let completed_boards = partial_results.len();
    let mut agreed = 0usize;
    let mut disagreed = 0usize;
    let mut unresolved = 0usize;
    let mut by_category: BTreeMap<String, usize> = BTreeMap::new();
    let mut deep_by_category = BTreeMap::new();
    let mut independent_agreement = 0usize;
    let mut oracle_attempted = 0usize;
    let mut oracle_conclusive = 0usize;
    let mut oracle_inconclusive = 0usize;
    for (cat, ok, independent, deep, oracle) in partial_results {
        *by_category.entry(cat.clone()).or_insert(0) += 1;
        if deep { *deep_by_category.entry(cat).or_insert(0) += 1; }
        if independent { independent_agreement += 1; }
        if let Some(conclusive) = oracle {
            oracle_attempted += 1;
            if conclusive { oracle_conclusive += 1; } else { oracle_inconclusive += 1; }
        }
        if ok {
            agreed += 1;
        } else {
            disagreed += 1;
        }
        if ok && !independent {
            unresolved += 1;
        }
    }

    let board_disagreements = disagreed;
    // Very large input (25x25, 36x36) + cancellation checks
    let mut large_checks = Vec::new();
    let mut s25 = PuzzleSpec::new_classic(GridDims::rectangular(5, 5));
    s25.ensure_id();
    let r25 = SolverEngine::solve_existence(
        &s25,
        SolverStrategy::CpTrail,
        SolverBudget::interactive(),
        CancellationToken::new(),
    );
    large_checks.push(LargeCheckRecord {
        label: "large_25x25_existence".into(),
        size: 25,
        status: r25.status,
        elapsed_ms: r25.stats.elapsed_ms,
        nodes: r25.stats.nodes,
    });
    if r25.status == SolveStatus::Unique {
        agreed += 1;
    } else {
        disagreed += 1;
    }

    let mut s36 = PuzzleSpec::new_classic(GridDims::rectangular(6, 6));
    s36.profile = ProfileConfig::extended();
    s36.ensure_id();
    let tok = CancellationToken::new();
    tok.cancel();
    let r36_cancel = SolverEngine::solve_and_prove_uniqueness(
        &s36,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        tok,
    );
    large_checks.push(LargeCheckRecord {
        label: "extended_36x36_cancellation".into(),
        size: 36,
        status: r36_cancel.status,
        elapsed_ms: r36_cancel.stats.elapsed_ms,
        nodes: r36_cancel.stats.nodes,
    });
    if r36_cancel.status == SolveStatus::Cancelled {
        agreed += 1;
    } else {
        disagreed += 1;
    }

    let summary = CrossCheckSummary {
        total_attempted: count + large_checks.len(),
        total_completed: completed_boards + large_checks.len(),
        agreed,
        disagreed,
        unresolved_or_cancelled: unresolved + usize::from(r36_cancel.status == SolveStatus::Cancelled),
        elapsed_ms: t0.elapsed().as_millis() as u64,
        by_category,
        deep_by_category,
        independent_agreement,
        inconclusive_boards: unresolved,
        board_disagreements,
        oracle_attempted,
        oracle_conclusive,
        oracle_inconclusive,
        large_and_cancellation_checks: large_checks,
    };
    write_atomic_json(&out_dir.join("crosscheck_summary.json"), &summary)
        .map_err(|e| e.to_string())?;
    Ok(summary)
}

fn run_holdout_gate(out_dir: &Path) -> Result<Vec<HoldoutArtifactItem>, String> {
    let fixtures = curated_holdout_fixtures();
    let mut items = Vec::with_capacity(fixtures.len());

    for f in fixtures {
        let budget = if f.expectation == FixtureExpectation::BudgetOrLarge {
            SolverBudget {
                max_nodes: Some(50),
                max_conflicts: Some(25),
                max_time_ms: Some(150),
                max_solutions: 2,
                memory_cap_bytes: Some(64 * 1024 * 1024),
            }
        } else {
            SolverBudget::batch()
        };
        let strategy = if f.spec.dims.size <= 9
            && !f.spec.variants.killer
            && !f.spec.variants.thermometer
            && !f.spec.variants.arrow
        {
            SolverStrategy::Dlx
        } else {
            SolverStrategy::CpTrail
        };
        let resp = SolverEngine::count_with_certificates(
            &f.spec,
            2,
            strategy,
            budget,
            CancellationToken::new(),
        );
        let expected_h = match f.expectation {
            FixtureExpectation::Unique => HoldoutExpectedStatus::Unique,
            FixtureExpectation::Multiple => HoldoutExpectedStatus::Multiple,
            FixtureExpectation::Unsat => HoldoutExpectedStatus::Unsat,
            FixtureExpectation::BudgetOrLarge => HoldoutExpectedStatus::UnsupportedOrBudget,
        };
        let check_record = evaluate_holdout_case(
            &f.id,
            &f.spec,
            expected_h,
            resp.status,
            &resp.certificates,
            150_000,
        );
        items.push(HoldoutArtifactItem {
            id: f.id,
            title: f.title,
            attribution: f.attribution,
            spec: f.spec,
            status: resp.status,
            certificates: resp.certificates,
            check_record,
        });
    }

    write_atomic_json(&out_dir.join("holdout_results.json"), &items)
        .map_err(|e| e.to_string())?;
    Ok(items)
}

fn run_demo_and_ocr_gate(out_dir: &Path) -> Result<(bool, bool), String> {
    let spec = integrated_diagonal_killer_demo_spec();
    let graph = gl_core::RuleGraph::from_spec(&spec);
    let mut board = TutorBoard::from_spec(&spec, &graph)?;
    let mut deductions = Vec::new();
    for idx in 1..=2 {
        if let Some(step) = HumanTutor::next_step(&board, &graph, idx) {
            board.apply_step(&graph, &step)?;
            deductions.push(step);
        }
    }
    let resp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::CpTrail,
        SolverBudget::batch(),
        CancellationToken::new(),
    );
    let demo_ok = deductions.len() == 2
        && resp.status == SolveStatus::Unique
        && resp
            .certificates
            .iter()
            .all(|c| CertificateVerifier::verify(&spec, c, 150_000).accepted);

    let bundle = DemoArtifactBundle {
        spec: spec.clone(),
        deductions,
        solve_status: resp.status,
        certificates: resp.certificates,
    };
    write_atomic_json(&out_dir.join("demo_bundle.json"), &bundle).map_err(|e| e.to_string())?;

    // OCR check on rendered PNG
    let img = render_grid_image(&spec.givens, 9, 44);
    let png = img.encode_png().map_err(|e| e.to_string())?;
    let decoded = LumaImage::decode_bytes(&png).map_err(|e| e.to_string())?;
    let ocr = recognize_grid(&decoded, 9, 0.70)?;
    let matches = ocr
        .cells
        .iter()
        .enumerate()
        .filter(|(i, c)| c.predicted_symbol == spec.givens[*i])
        .count();
    let ocr_ok = matches == 81;
    write_atomic_json(
        &out_dir.join("ocr_check.json"),
        &serde_json::json!({ "cells": ocr.cells.len(), "exact_matches": matches, "ok": ocr_ok }),
    )
    .map_err(|e| e.to_string())?;

    Ok((demo_ok, ocr_ok))
}
