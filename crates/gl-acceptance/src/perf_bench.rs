//! Real CPU, RSS memory, proof verification latency, and interactive API latency measurements.

use gl_core::{
    parse_compact_grid, write_atomic_json, CancellationToken, GridDims, SolverBudget,
};
use gl_server::api::{handle_solve, handle_tutor_step, AppState, SolveRequest, TutorStepRequest};
use gl_server::presets::integrated_diagonal_killer_demo_spec;
use gl_solver::{SolverEngine, SolverStrategy};
use gl_verifier::CertificateVerifier;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// Observed performance and resource utilization profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfBenchmarkReport {
    pub process_rss_kb: Option<u64>,
    pub process_cpu_time_raw: Option<String>,
    pub interactive_tutor_step_us: u64,
    pub interactive_solve_demo_ms: u64,
    pub proof_verify_us: u64,
    pub hard_9x9_dlx_us: u64,
    pub hard_9x9_cp_us: u64,
    pub hard_9x9_sat_ms: u64,
    pub size_16x16_ms: u64,
    pub size_25x25_ms: u64,
}

/// Queries OS `ps` for the current process RSS (KB) and cumulative CPU time.
pub fn sample_process_resources() -> (Option<u64>, Option<String>) {
    let pid = std::process::id().to_string();
    let Ok(out) = Command::new("ps")
        .args(["-p", &pid, "-o", "rss=,time="])
        .output()
    else {
        return (None, None);
    };
    if !out.status.success() {
        return (None, None);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let parts: Vec<&str> = text.split_whitespace().collect();
    let rss = parts.first().and_then(|s| s.parse::<u64>().ok());
    let cpu = parts.get(1).map(|s| (*s).to_string());
    (rss, cpu)
}

/// Measures interactive latency, proof check latency, and solver backend timings.
pub fn run_perf_benchmarks(out_dir: &Path) -> Result<PerfBenchmarkReport, String> {
    let demo = integrated_diagonal_killer_demo_spec();
    let state = AppState::new(out_dir.join("_perf_sessions"));

    let t_tutor = Instant::now();
    let _ = handle_tutor_step(TutorStepRequest {
        spec: demo.clone(),
        current_grid: None,
        user_eliminations: None,
        step_index: Some(1),
    });
    let interactive_tutor_step_us = t_tutor.elapsed().as_micros() as u64;

    let t_demo_solve = Instant::now();
    let solve_res = handle_solve(
        &state,
        SolveRequest {
            spec: demo.clone(),
            strategy: SolverStrategy::CpTrail,
            limit: 2,
            budget: None,
            request_id: None,
        },
    );
    let interactive_solve_demo_ms = t_demo_solve.elapsed().as_millis() as u64;

    let t_verify = Instant::now();
    for c in &solve_res.certificates {
        let v = CertificateVerifier::verify(&demo, c, 150_000);
        if !v.accepted {
            return Err(format!("perf bench certificate rejected: {}", v.reason));
        }
    }
    let proof_verify_us = t_verify.elapsed().as_micros() as u64;

    let hard = parse_compact_grid(
        "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..",
        GridDims::classic_9x9(),
    )
    .map_err(|e| e.to_string())?;

    let t_dlx = Instant::now();
    let _ = SolverEngine::solve_and_prove_uniqueness(
        &hard,
        SolverStrategy::Dlx,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let hard_9x9_dlx_us = t_dlx.elapsed().as_micros() as u64;

    let t_cp = Instant::now();
    let _ = SolverEngine::solve_and_prove_uniqueness(
        &hard,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let hard_9x9_cp_us = t_cp.elapsed().as_micros() as u64;

    let t_sat = Instant::now();
    let _ = SolverEngine::solve_and_prove_uniqueness(
        &hard,
        SolverStrategy::Sat,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let hard_9x9_sat_ms = t_sat.elapsed().as_millis() as u64;

    let s16 = gl_core::PuzzleSpec::new_classic(GridDims::rectangular(4, 4));
    let t_16 = Instant::now();
    let _ = SolverEngine::solve_existence(
        &s16,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let size_16x16_ms = t_16.elapsed().as_millis() as u64;

    let s25 = gl_core::PuzzleSpec::new_classic(GridDims::rectangular(5, 5));
    let t_25 = Instant::now();
    let _ = SolverEngine::solve_existence(
        &s25,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let size_25x25_ms = t_25.elapsed().as_millis() as u64;

    let (process_rss_kb, process_cpu_time_raw) = sample_process_resources();
    let _ = std::fs::remove_dir_all(out_dir.join("_perf_sessions"));

    let report = PerfBenchmarkReport {
        process_rss_kb,
        process_cpu_time_raw,
        interactive_tutor_step_us,
        interactive_solve_demo_ms,
        proof_verify_us,
        hard_9x9_dlx_us,
        hard_9x9_cp_us,
        hard_9x9_sat_ms,
        size_16x16_ms,
        size_25x25_ms,
    };
    write_atomic_json(&out_dir.join("perf_metrics.json"), &report).map_err(|e| e.to_string())?;
    Ok(report)
}
