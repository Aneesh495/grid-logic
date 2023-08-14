//! Command-line handlers for `grid-logic`.

use gl_core::{
    format_compact_grid, format_sdk_document, hex_encode, parse_compact_grid, parse_sdk_document,
    write_atomic_json, CancellationToken, ConnectivityPolicy, GridDims, PuzzleSpec, RuleGraph,
    SolveStatus, SolverBudget, SymmetryKind, TypedCertificate, VariantSet, SCHEMA_VERSION,
};
use gl_generator::{
    default_5000_corpus_plan, generate_puzzle, generate_verified_corpus, GenerateConfig,
};
use gl_ocr::{recognize_grid, LumaImage};
use gl_server::presets::integrated_diagonal_killer_demo_spec;
use gl_server::run_server;
use gl_solver::{SolverEngine, SolverStrategy};
use gl_tutor::{HumanTutor, TutorBoard};
use gl_verifier::CertificateVerifier;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Loads a [`PuzzleSpec`] from a file path (`.json` or `.sdk`) or inline compact grid string.
pub fn load_puzzle_input(input: &str, block_rows: usize, block_cols: usize) -> Result<PuzzleSpec, String> {
    let p = Path::new(input);
    if p.exists() && p.is_file() {
        let text = fs::read_to_string(p).map_err(|e| format!("failed to read {input}: {e}"))?;
        let trimmed = text.trim();
        if trimmed.starts_with('{') {
            let spec: PuzzleSpec =
                serde_json::from_str(trimmed).map_err(|e| format!("invalid JSON spec: {e}"))?;
            return Ok(spec);
        }
        if trimmed.starts_with('#') || trimmed.contains('\n') {
            return parse_sdk_document(trimmed).map_err(|e| e.to_string());
        }
        return parse_compact_grid(trimmed, GridDims::rectangular(block_rows, block_cols))
            .map_err(|e| e.to_string());
    }
    parse_compact_grid(input, GridDims::rectangular(block_rows, block_cols))
        .map_err(|e| e.to_string())
}

pub fn parse_strategy(s: &str) -> Result<SolverStrategy, String> {
    match s.to_ascii_lowercase().as_str() {
        "auto" => Ok(SolverStrategy::Auto),
        "dlx" => Ok(SolverStrategy::Dlx),
        "sat" => Ok(SolverStrategy::Sat),
        "cp" | "cp_trail" => Ok(SolverStrategy::CpTrail),
        other => Err(format!("unknown solver strategy '{other}'")),
    }
}

pub fn parse_variants(csv: &str) -> VariantSet {
    let mut v = VariantSet::default();
    for tok in csv.split(',').map(|x| x.trim().to_ascii_lowercase()) {
        match tok.as_str() {
            "classic" => v.classic = true,
            "diagonal" => v.diagonal = true,
            "jigsaw" => v.jigsaw = true,
            "anti_knight" | "antiknight" => v.anti_knight = true,
            "killer" => v.killer = true,
            "thermometer" | "thermo" => v.thermometer = true,
            "arrow" => v.arrow = true,
            _ => {}
        }
    }
    if !v.jigsaw && !v.classic {
        v.classic = true;
    }
    v
}

pub fn parse_symmetry(s: &str) -> SymmetryKind {
    match s.to_ascii_lowercase().as_str() {
        "none" => SymmetryKind::None,
        "rot90" | "rotational90" => SymmetryKind::Rotational90,
        "mirror_h" | "horizontal" => SymmetryKind::MirrorHorizontal,
        "mirror_v" | "vertical" => SymmetryKind::MirrorVertical,
        "diag" | "diagonal" => SymmetryKind::DiagonalMain,
        "anti_diag" => SymmetryKind::AntiDiagonal,
        _ => SymmetryKind::Rotational180,
    }
}

pub fn cmd_solve(
    input: &str,
    block_rows: usize,
    block_cols: usize,
    strategy_str: &str,
    max_time_ms: u64,
    max_nodes: u64,
    out_cert: Option<&Path>,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let strategy = parse_strategy(strategy_str)?;
    let budget = SolverBudget {
        max_nodes: Some(max_nodes),
        max_conflicts: Some(max_nodes),
        max_time_ms: Some(max_time_ms),
        max_solutions: 2,
        memory_cap_bytes: Some(512 * 1024 * 1024),
    };
    let resp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        strategy,
        budget,
        CancellationToken::new(),
    );
    if let Some(path) = out_cert {
        if let Some(cert) = resp.certificates.last() {
            write_atomic_json(path, cert).map_err(|e| e.to_string())?;
        }
    }
    println!("{}", serde_json::to_string_pretty(&resp).map_err(|e| e.to_string())?);
    Ok(if resp.status == SolveStatus::InvalidSpec { 2 } else { 0 })
}

pub fn cmd_count(
    input: &str,
    block_rows: usize,
    block_cols: usize,
    limit: usize,
    strategy_str: &str,
    max_time_ms: u64,
    out_cert: Option<&Path>,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let strategy = parse_strategy(strategy_str)?;
    let budget = SolverBudget {
        max_time_ms: Some(max_time_ms),
        max_solutions: limit,
        ..SolverBudget::default()
    };
    let resp = SolverEngine::count_with_certificates(
        &spec,
        limit,
        strategy,
        budget,
        CancellationToken::new(),
    );
    if let Some(path) = out_cert {
        if let Some(cert) = resp
            .certificates
            .iter()
            .find(|c| matches!(c, TypedCertificate::Count(_)))
        {
            write_atomic_json(path, cert).map_err(|e| e.to_string())?;
        }
    }
    println!("{}", serde_json::to_string_pretty(&resp).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_verify_proof(
    input: &str,
    block_rows: usize,
    block_cols: usize,
    cert_path: &Path,
    oracle_budget: u64,
) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let raw = fs::read_to_string(cert_path).map_err(|e| format!("failed to read cert: {e}"))?;

    // Accept either direct TypedCertificate JSON or IntegrityEnvelope<TypedCertificate>
    let cert: TypedCertificate = if let Ok(c) = serde_json::from_str::<TypedCertificate>(&raw) {
        c
    } else {
        let env: gl_core::IntegrityEnvelope<TypedCertificate> =
            serde_json::from_str(&raw).map_err(|e| format!("invalid certificate JSON: {e}"))?;
        env.payload
    };

    let verdict = CertificateVerifier::verify(&spec, &cert, oracle_budget);
    println!("{}", serde_json::to_string_pretty(&verdict).map_err(|e| e.to_string())?);
    Ok(if verdict.accepted { 0 } else { 1 })
}

pub fn cmd_generate(
    seed: u64,
    block_rows: usize,
    block_cols: usize,
    variants_csv: &str,
    symmetry_str: &str,
    out_path: Option<&Path>,
) -> Result<i32, String> {
    let cfg = GenerateConfig {
        seed,
        block_rows,
        block_cols,
        variants: parse_variants(variants_csv),
        symmetry: parse_symmetry(symmetry_str),
        target_difficulty: None,
        connectivity: ConnectivityPolicy::Orthogonal4,
        target_given_ratio: None,
        max_attempts: 4,
    };
    let generated = generate_puzzle(&cfg)?;
    if let Some(path) = out_path {
        write_atomic_json(path, &generated).map_err(|e| e.to_string())?;
    }
    println!("{}", serde_json::to_string_pretty(&generated).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_corpus(seed: u64, out_dir: &Path) -> Result<i32, String> {
    let plan = default_5000_corpus_plan();
    let manifest = generate_verified_corpus(seed, &plan, out_dir)?;
    println!("{}", serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_tutor(input: &str, block_rows: usize, block_cols: usize, max_steps: usize) -> Result<i32, String> {
    let spec = load_puzzle_input(input, block_rows, block_cols)?;
    let report = HumanTutor::solve_human(&spec, max_steps)?;
    println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    Ok(0)
}

/// Runs the integrated demonstration:
/// Import a diagonal killer puzzle, request two checked deductions, solve it,
/// verify whether its solution is unique, and save exact inputs and live outputs.
pub fn cmd_demo(out_dir: &Path) -> Result<i32, String> {
    let started = Instant::now();
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let spec = integrated_diagonal_killer_demo_spec();
    let sdk_text = format_sdk_document(&spec);
    fs::write(out_dir.join("input_puzzle.sdk"), &sdk_text).map_err(|e| e.to_string())?;
    write_atomic_json(&out_dir.join("input_puzzle.json"), &spec).map_err(|e| e.to_string())?;

    // Request two checked deductions using local human tutor and verify elimination soundness
    let graph = RuleGraph::from_spec(&spec);
    let mut board = TutorBoard::from_spec(&spec, &graph)?;
    let mut checked_deductions = Vec::new();
    for step_idx in 1..=2 {
        let Some(step) = HumanTutor::next_step(&board, &graph, step_idx) else {
            break;
        };
        for elim in &step.eliminations {
            let sound = CertificateVerifier::verify_elimination_soundness(
                &spec,
                elim.cell,
                elim.symbol,
                100_000,
            )?;
            if !sound {
                return Err(format!(
                    "deduction step {step_idx} emitted unsound elimination ({}, {})",
                    elim.cell, elim.symbol
                ));
            }
        }
        board.apply_step(&graph, &step)?;
        checked_deductions.push(step);
    }
    write_atomic_json(&out_dir.join("checked_deductions.json"), &checked_deductions)
        .map_err(|e| e.to_string())?;

    // Solve and verify uniqueness
    let solve_resp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::CpTrail,
        SolverBudget::batch(),
        CancellationToken::new(),
    );
    let verdicts: Vec<_> = solve_resp
        .certificates
        .iter()
        .map(|c| CertificateVerifier::verify(&spec, c, 200_000))
        .collect();

    if solve_resp.status != SolveStatus::Unique || !verdicts.iter().all(|v| v.accepted) {
        return Err("integrated diagonal killer demo failed uniqueness or verification".into());
    }

    let solution = solve_resp
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
            _ => None,
        })
        .unwrap();

    write_atomic_json(&out_dir.join("solve_response.json"), &solve_resp)
        .map_err(|e| e.to_string())?;
    write_atomic_json(&out_dir.join("verification_verdicts.json"), &verdicts)
        .map_err(|e| e.to_string())?;

    #[derive(Serialize)]
    struct DemoSummary {
        schema_version: &'static str,
        puzzle_id: String,
        puzzle_hash: String,
        variants: Vec<&'static str>,
        killer_cages: usize,
        givens_count: usize,
        checked_deductions_count: usize,
        deduction_techniques: Vec<String>,
        solve_status: SolveStatus,
        all_verdicts_accepted: bool,
        solution_compact: String,
        elapsed_ms: u64,
    }

    let summary = DemoSummary {
        schema_version: SCHEMA_VERSION,
        puzzle_id: spec.id.clone().unwrap_or_default(),
        puzzle_hash: spec.content_hash(),
        variants: spec.variants.enabled_names(),
        killer_cages: spec.killer_cages.len(),
        givens_count: spec.givens.iter().filter(|&&v| v != 0).count(),
        checked_deductions_count: checked_deductions.len(),
        deduction_techniques: checked_deductions
            .iter()
            .map(|d| d.technique.display_name().to_string())
            .collect(),
        solve_status: solve_resp.status,
        all_verdicts_accepted: verdicts.iter().all(|v| v.accepted),
        solution_compact: format_compact_grid(&solution, 9),
        elapsed_ms: started.elapsed().as_millis() as u64,
    };
    write_atomic_json(&out_dir.join("demo_summary.json"), &summary)
        .map_err(|e| e.to_string())?;

    println!("{}", serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_bench(out_dir: &Path) -> Result<i32, String> {
    let started = Instant::now();
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let hard_spec = parse_compact_grid(
        "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..",
        GridDims::classic_9x9(),
    )
    .map_err(|e| e.to_string())?;
    let heuristic_rows = SolverEngine::compare_heuristics(&hard_spec, SolverBudget::default());

    let demo_spec = integrated_diagonal_killer_demo_spec();
    let demo_rows = SolverEngine::compare_heuristics(&demo_spec, SolverBudget::default());

    // Size scaling benchmarks (4x4, 9x9, 16x16, 25x25, 36x36)
    #[derive(Serialize)]
    struct ScalingRow {
        size: usize,
        strategy: &'static str,
        status: SolveStatus,
        elapsed_ms: u64,
        nodes: u64,
        peak_estimated_bytes: usize,
        verify_ms: u64,
    }
    let mut scaling = Vec::new();
    for (br, bc) in [(2usize, 2usize), (3, 3), (4, 4), (5, 5), (6, 6)] {
        let mut s = PuzzleSpec::new_classic(GridDims::rectangular(br, bc));
        if br * bc > 25 {
            s.profile = gl_core::ProfileConfig::extended();
        }
        let resp = SolverEngine::solve_existence(
            &s,
            SolverStrategy::CpTrail,
            SolverBudget::default(),
            CancellationToken::new(),
        );
        let vt = Instant::now();
        let ok = resp
            .certificates
            .iter()
            .all(|c| CertificateVerifier::verify(&s, c, 0).accepted);
        let verify_ms = vt.elapsed().as_millis() as u64;
        assert!(ok);
        scaling.push(ScalingRow {
            size: br * bc,
            strategy: "cp_trail",
            status: resp.status,
            elapsed_ms: resp.stats.elapsed_ms,
            nodes: resp.stats.nodes,
            peak_estimated_bytes: resp.stats.peak_estimated_bytes,
            verify_ms,
        });
    }

    #[derive(Serialize)]
    struct BenchReport {
        schema_version: &'static str,
        os: &'static str,
        arch: &'static str,
        total_elapsed_ms: u64,
        hard_9x9_heuristics: Vec<gl_solver::HeuristicComparisonRow>,
        diagonal_killer_heuristics: Vec<gl_solver::HeuristicComparisonRow>,
        size_scaling: Vec<ScalingRow>,
        report_sha256: String,
    }

    let mut report = BenchReport {
        schema_version: SCHEMA_VERSION,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        total_elapsed_ms: started.elapsed().as_millis() as u64,
        hard_9x9_heuristics: heuristic_rows,
        diagonal_killer_heuristics: demo_rows,
        size_scaling: scaling,
        report_sha256: String::new(),
    };
    let raw = serde_json::to_vec(&report).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    hasher.update(&raw);
    report.report_sha256 = hex_encode(&hasher.finalize());

    write_atomic_json(&out_dir.join("benchmark_report.json"), &report)
        .map_err(|e| e.to_string())?;
    println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_ocr_import(
    image_path: &Path,
    size: usize,
    threshold: f32,
    out_path: Option<&Path>,
) -> Result<i32, String> {
    let bytes = fs::read(image_path).map_err(|e| format!("failed to read image: {e}"))?;
    let img = LumaImage::decode_bytes(&bytes).map_err(|e| e.to_string())?;
    let res = recognize_grid(&img, size, threshold)?;
    if let Some(p) = out_path {
        write_atomic_json(p, &res).map_err(|e| e.to_string())?;
    }
    println!("{}", serde_json::to_string_pretty(&res).map_err(|e| e.to_string())?);
    Ok(0)
}

pub fn cmd_serve(bind: &str, static_dir: PathBuf, session_dir: PathBuf) -> Result<i32, String> {
    eprintln!("Grid Logic server listening on http://{bind}");
    run_server(bind, static_dir, session_dir, CancellationToken::new())?;
    Ok(0)
}

pub fn cmd_doctor() -> Result<i32, String> {
    let info = serde_json::json!({
        "binary": "grid-logic",
        "version": env!("CARGO_PKG_VERSION"),
        "schema_version": SCHEMA_VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "cpu_threads": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
    });
    println!("{}", serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?);
    Ok(0)
}
