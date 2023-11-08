//! Adversarial boundary-size, budget/cancellation, spec-validation, and corrupt-certificate tests.

use gl_core::{
    validate_puzzle_spec, write_atomic_json, ArrowConstraint, CancellationToken, CheckpointLabel,
    ConnectivityPolicy, CountCertificate, GridDims, KillerCage, ProfileConfig, ProofCoverage,
    ProofTrace, PuzzleSpec, RegionLayout, SolveStats, SolveStatus, SolverBackend, SolverBudget,
    Thermometer, TraceCheckpoint, TypedCertificate, UnsatisfiabilityCertificate, ValidationCode,
    SCHEMA_VERSION,
};
use gl_solver::{SolverEngine, SolverStrategy};
use gl_verifier::CertificateVerifier;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Single named check outcome inside the adversarial acceptance gate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdversarialCheckItem {
    pub check_id: String,
    pub category: String,
    pub passed: bool,
    pub detail: String,
}

/// Complete report emitted by [`run_adversarial_gate`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdversarialGateReport {
    pub attempted: usize,
    pub passed: usize,
    pub failed: usize,
    pub items: Vec<AdversarialCheckItem>,
}

/// Runs boundary-size, cancellation, invalid-spec, and corrupt-certificate checks,
/// writing `adversarial_report.json` under `out_dir`.
pub fn run_adversarial_gate(out_dir: &Path) -> Result<(usize, usize, usize), String> {
    let mut items = Vec::new();

    run_boundary_size_checks(&mut items);
    run_cancellation_and_budget_checks(&mut items);
    run_static_validation_adversarial_checks(&mut items);
    run_malformed_certificate_checks(&mut items);

    let attempted = items.len();
    let passed = items.iter().filter(|i| i.passed).count();
    let failed = attempted - passed;

    let report = AdversarialGateReport {
        attempted,
        passed,
        failed,
        items,
    };
    write_atomic_json(&out_dir.join("adversarial_report.json"), &report)
        .map_err(|e| e.to_string())?;

    Ok((attempted, passed, failed))
}

fn push_item(items: &mut Vec<AdversarialCheckItem>, id: &str, category: &str, ok: bool, detail: String) {
    items.push(AdversarialCheckItem {
        check_id: id.to_string(),
        category: category.to_string(),
        passed: ok,
        detail,
    });
}

/// Builds a deterministic valid Latin square solved grid with rectangular block pattern for `br x bc`.
fn construct_canonical_rectangular_grid(br: usize, bc: usize) -> Vec<u16> {
    let n = br * bc;
    let mut grid = vec![0u16; n * n];
    for r in 0..n {
        let band_shift = (r / br) + (r % br) * bc;
        for c in 0..n {
            grid[r * n + c] = (((band_shift + c) % n) + 1) as u16;
        }
    }
    grid
}

fn run_boundary_size_checks(items: &mut Vec<AdversarialCheckItem>) {
    let cases: &[(usize, usize, ProfileConfig, bool)] = &[
        (2, 2, ProfileConfig::standard(), true),
        (2, 3, ProfileConfig::standard(), true),
        (3, 4, ProfileConfig::standard(), true),
        (4, 4, ProfileConfig::standard(), true),
        (5, 5, ProfileConfig::standard(), false),
        (6, 6, ProfileConfig::extended(), false),
    ];

    for &(br, bc, profile, solve_uniqueness) in cases {
        let size = br * bc;
        let solved = construct_canonical_rectangular_grid(br, bc);

        // Leave a tiny diagonal-stripe of blanks on solved boards so all boundary dims validate & solve cleanly.
        let mut givens = solved.clone();
        if size <= 16 {
            for r in 0..size {
                givens[r * size + r] = 0;
            }
        } else {
            // For 25x25 and 36x36, carve 12 deterministic cells so existence + verification finishes quickly.
            for k in 0..size.min(12) {
                givens[k * size + ((k * 3) % size)] = 0;
            }
        }

        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(br, bc));
        spec.profile = profile;
        spec.givens = givens;

        let val = validate_puzzle_spec(&spec);
        if !val.valid {
            push_item(
                items,
                &format!("boundary_{br}x{bc}"),
                "boundary_size",
                false,
                format!("validation failed unexpectedly: {:?}", val.diagnostics),
            );
            continue;
        }

        let token = CancellationToken::new();
        let budget = SolverBudget {
            max_nodes: Some(150_000),
            max_conflicts: Some(50_000),
            max_time_ms: Some(1_500),
            max_solutions: if solve_uniqueness { 2 } else { 1 },
            memory_cap_bytes: Some(256 * 1024 * 1024),
        };
        let resp = if solve_uniqueness {
            SolverEngine::solve_and_prove_uniqueness(&spec, SolverStrategy::CpTrail, budget, token)
        } else {
            SolverEngine::solve_existence(&spec, SolverStrategy::CpTrail, budget, token)
        };

        let cert_ok = !resp.certificates.is_empty()
            && resp
                .certificates
                .iter()
                .all(|c| CertificateVerifier::verify(&spec, c, 200_000).accepted);

        let final_ok = if solve_uniqueness {
            resp.status == SolveStatus::Unique && cert_ok
        } else {
            matches!(resp.status, SolveStatus::Unique | SolveStatus::Multiple) && cert_ok
        };

        push_item(
            items,
            &format!("boundary_{br}x{bc}"),
            "boundary_size",
            final_ok,
            format!(
                "size={size}x{size}, status={:?}, certs={}, elapsed_ms={}",
                resp.status,
                resp.certificates.len(),
                resp.stats.elapsed_ms
            ),
        );
    }
}

fn run_cancellation_and_budget_checks(items: &mut Vec<AdversarialCheckItem>) {
    // 1. Immediate pre-cancelled token on 9x9 empty puzzle across strategies.
    let empty_9x9 = PuzzleSpec::new_classic(GridDims::classic_9x9());
    for (label, strategy) in [
        ("cancel_9x9_cp", SolverStrategy::CpTrail),
        ("cancel_9x9_dlx", SolverStrategy::Dlx),
        ("cancel_9x9_sat", SolverStrategy::Sat),
    ] {
        let token = CancellationToken::new();
        token.cancel();
        let resp = SolverEngine::solve_and_prove_uniqueness(
            &empty_9x9,
            strategy,
            SolverBudget::interactive(),
            token,
        );
        let has_unresolved = resp
            .certificates
            .iter()
            .any(|c| matches!(c, TypedCertificate::Unresolved(_)));
        push_item(
            items,
            label,
            "cancellation",
            resp.status == SolveStatus::Cancelled && has_unresolved,
            format!("status={:?}, certs={}", resp.status, resp.certificates.len()),
        );
    }

    // 2. Micro node/time budget on pathological empty 16x16 and 25x25 boards.
    for (label, dims, profile) in [
        ("tight_budget_16x16", GridDims::rectangular(4, 4), ProfileConfig::standard()),
        ("tight_budget_25x25", GridDims::rectangular(5, 5), ProfileConfig::standard()),
    ] {
        let mut spec = PuzzleSpec::new_classic(dims);
        spec.profile = profile;
        let tight = SolverBudget {
            max_nodes: Some(25),
            max_conflicts: Some(15),
            max_time_ms: Some(50),
            max_solutions: 2,
            memory_cap_bytes: Some(128 * 1024 * 1024),
        };
        let resp = SolverEngine::solve_and_prove_uniqueness(
            &spec,
            SolverStrategy::CpTrail,
            tight,
            CancellationToken::new(),
        );
        let ok = resp.status == SolveStatus::BudgetExceeded
            && resp
                .certificates
                .iter()
                .all(|c| CertificateVerifier::verify(&spec, c, 10_000).accepted);
        push_item(
            items,
            label,
            "budget_bound",
            ok,
            format!("status={:?}, nodes={}", resp.status, resp.stats.nodes),
        );
    }
}

fn run_static_validation_adversarial_checks(items: &mut Vec<AdversarialCheckItem>) {
    // 1. Standard25 rejects 36x36 when profile is standard
    {
        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(6, 6));
        spec.profile = ProfileConfig::standard();
        let val = validate_puzzle_spec(&spec);
        let has_code = val
            .diagnostics
            .iter()
            .any(|d| d.code == ValidationCode::ProfileLimitExceeded);
        push_item(
            items,
            "invalid_36x36_in_standard25",
            "static_validation",
            !val.valid && has_code,
            format!("valid={}, codes={}", val.valid, val.diagnostics.len()),
        );
    }

    // 2. Overlapping killer cages rejected when allow_overlapping_cages == false
    {
        let mut spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec.variants.killer = true;
        spec.allow_overlapping_cages = false;
        spec.killer_cages = vec![
            KillerCage {
                id: "k1".into(),
                cells: vec![0, 1],
                target: 7,
                distinct: true,
            },
            KillerCage {
                id: "k2".into(),
                cells: vec![1, 2],
                target: 8,
                distinct: true,
            },
        ];
        let val = validate_puzzle_spec(&spec);
        let ok = !val.valid
            && val
                .diagnostics
                .iter()
                .any(|d| d.code == ValidationCode::KillerOverlappingCages);
        push_item(
            items,
            "invalid_overlapping_cages",
            "static_validation",
            ok,
            format!("valid={}, diags={:?}", val.valid, val.diagnostics),
        );
    }

    // 3. Impossible killer cage sum (2 distinct cells in 9x9 cannot sum to 18)
    {
        let mut spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec.variants.killer = true;
        spec.killer_cages = vec![KillerCage {
            id: "impossible_sum".into(),
            cells: vec![0, 1],
            target: 18,
            distinct: true,
        }];
        let val = validate_puzzle_spec(&spec);
        let ok = !val.valid
            && val
                .diagnostics
                .iter()
                .any(|d| d.code == ValidationCode::KillerImpossibleSum);
        push_item(
            items,
            "invalid_impossible_killer_sum",
            "static_validation",
            ok,
            format!("valid={}, diags={:?}", val.valid, val.diagnostics),
        );
    }

    // 4. Disconnected Jigsaw region under Orthogonal4
    {
        let mut regions = vec![0u16; 16];
        for r in 0..4 {
            for c in 0..4 {
                regions[r * 4 + c] = r as u16;
            }
        }
        // Swap (0,0) and (3,3) so regions 0 and 3 become disconnected
        regions.swap(0, 15);
        let dims = GridDims {
            size: 4,
            layout: RegionLayout::Jigsaw {
                regions,
                connectivity: ConnectivityPolicy::Orthogonal4,
            },
        };
        let mut spec = PuzzleSpec::new_classic(dims);
        spec.variants.classic = false;
        spec.variants.jigsaw = true;
        let val = validate_puzzle_spec(&spec);
        let ok = !val.valid
            && val
                .diagnostics
                .iter()
                .any(|d| d.code == ValidationCode::JigsawDisconnected);
        push_item(
            items,
            "invalid_disconnected_jigsaw_ortho4",
            "static_validation",
            ok,
            format!("valid={}, diags={:?}", val.valid, val.diagnostics),
        );
    }

    // 5. Same jigsaw swap passes under Unconstrained connectivity
    {
        let mut regions = vec![0u16; 16];
        for r in 0..4 {
            for c in 0..4 {
                regions[r * 4 + c] = r as u16;
            }
        }
        regions.swap(0, 15);
        let dims = GridDims {
            size: 4,
            layout: RegionLayout::Jigsaw {
                regions,
                connectivity: ConnectivityPolicy::Unconstrained,
            },
        };
        let mut spec = PuzzleSpec::new_classic(dims);
        spec.variants.classic = false;
        spec.variants.jigsaw = true;
        let val = validate_puzzle_spec(&spec);
        push_item(
            items,
            "valid_disconnected_jigsaw_unconstrained",
            "static_validation",
            val.valid,
            format!("valid={}, diags={:?}", val.valid, val.diagnostics),
        );
    }

    // 6. Conflicting givens under anti-knight
    {
        let mut spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec.variants.anti_knight = true;
        spec.givens[0] = 7;
        spec.givens[2 * 9 + 1] = 7;
        let val = validate_puzzle_spec(&spec);
        let ok = !val.valid
            && val
                .diagnostics
                .iter()
                .any(|d| d.code == ValidationCode::DuplicateGivenAntiKnight);
        push_item(
            items,
            "invalid_anti_knight_given_conflict",
            "static_validation",
            ok,
            format!("valid={}, diags={:?}", val.valid, val.diagnostics),
        );
    }

    // 7. Short thermometer (< 2 cells) and overlapping arrow bulb/shaft or invalid length
    {
        let mut spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec.variants.thermometer = true;
        spec.variants.arrow = true;
        spec.thermometers = vec![Thermometer {
            id: "t1".into(),
            cells: vec![4],
        }];
        spec.arrows = vec![ArrowConstraint {
            id: "a1".into(),
            bulb_cells: vec![0, 1, 2],
            shaft_cells: vec![3, 4],
            base_size_pill: false,
        }];
        let val = validate_puzzle_spec(&spec);
        push_item(
            items,
            "invalid_thermo_and_arrow_shape",
            "static_validation",
            !val.valid && val.diagnostics.len() >= 2,
            format!("valid={}, diag_count={}", val.valid, val.diagnostics.len()),
        );
    }
}

fn run_malformed_certificate_checks(items: &mut Vec<AdversarialCheckItem>) {
    // Prepare a real 4x4 unique puzzle and obtain genuine certificates to mutate cleanly.
    let mut unique_spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    unique_spec.givens = construct_canonical_rectangular_grid(2, 2);
    for i in 0..4 {
        unique_spec.givens[i * 4 + i] = 0;
    }
    let unique_resp = SolverEngine::solve_and_prove_uniqueness(
        &unique_spec,
        SolverStrategy::CpTrail,
        SolverBudget::interactive(),
        CancellationToken::new(),
    );
    let unique_cert = unique_resp
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u.clone()),
            _ => None,
        });
    let exist_cert = unique_resp
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Existence(e) => Some(e.clone()),
            _ => None,
        });

    if let (Some(u_base), Some(e_base)) = (unique_cert, exist_cert) {
        // Check 1: Wrong cert_hash
        let mut c1 = e_base.clone();
        c1.cert_hash = "0000deadbeef".into();
        let v1 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Existence(c1), 10_000);
        push_item(items, "corrupt_cert_hash", "malformed_cert", !v1.accepted, v1.reason);

        // Check 2: Mismatched puzzle_hash with recomputed cert_hash
        let mut c2 = e_base.clone();
        c2.puzzle_hash = "wrong_puzzle_hash".into();
        c2.cert_hash = c2.compute_hash();
        let v2 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Existence(c2), 10_000);
        push_item(items, "corrupt_puzzle_hash", "malformed_cert", !v2.accepted, v2.reason);

        // Check 3: Out-of-range digit in Existence witness with recomputed hash
        let mut c3 = e_base.clone();
        c3.solution[1] = 9;
        c3.cert_hash = c3.compute_hash();
        let v3 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Existence(c3), 10_000);
        push_item(items, "corrupt_existence_digit", "malformed_cert", !v3.accepted, v3.reason);

        // Check 4: Existence witness violates given cell
        let mut c4 = e_base.clone();
        c4.solution[0] = 2; // given[0] is 1
        c4.cert_hash = c4.compute_hash();
        let v4 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Existence(c4), 10_000);
        push_item(items, "corrupt_given_mismatch", "malformed_cert", !v4.accepted, v4.reason);

        // Check 5: Tampered schema version on Uniqueness cert with recomputed hash
        let mut u5 = u_base.clone();
        u5.schema_version = "grid-logic/v99".into();
        u5.cert_hash = u5.compute_hash();
        let v5 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Uniqueness(u5), 10_000);
        push_item(items, "corrupt_schema_version", "malformed_cert", !v5.accepted, v5.reason);

        // Check 6: ProofTrace tampered checkpoint with stale trace_hash
        let mut u6 = u_base.clone();
        if let Some(cp) = u6.blocked_search_trace.checkpoints.first_mut() {
            cp.detail = "tampered checkpoint".into();
        }
        u6.cert_hash = u6.compute_hash();
        let v6 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Uniqueness(u6), 10_000);
        push_item(items, "corrupt_trace_hash", "malformed_cert", !v6.accepted, v6.reason);

        // Check 7: Blocked solution missing from Uniqueness trace with recomputed hashes
        let mut u7 = u_base.clone();
        u7.blocked_search_trace.blocked_solutions.clear();
        u7.blocked_search_trace.seal();
        u7.cert_hash = u7.compute_hash();
        let v7 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Uniqueness(u7), 10_000);
        push_item(items, "corrupt_missing_blocked_solution", "malformed_cert", !v7.accepted, v7.reason);

        // Check 8: Missing BranchExhausted checkpoint in Uniqueness trace with recomputed hashes
        let mut u8 = u_base.clone();
        u8.blocked_search_trace
            .checkpoints
            .retain(|cp| cp.label != CheckpointLabel::BranchExhausted);
        u8.blocked_search_trace.seal();
        u8.cert_hash = u8.compute_hash();
        let v8 = CertificateVerifier::verify(&unique_spec, &TypedCertificate::Uniqueness(u8), 10_000);
        push_item(items, "corrupt_missing_branch_exhausted", "malformed_cert", !v8.accepted, v8.reason);

        // Check 9: Uniqueness claim on a multiple-solution 4x4 puzzle (re-hashed cleanly)
        let mut multi_spec = unique_spec.clone();
        multi_spec.givens = vec![0; 16];
        multi_spec.givens[0] = 1;
        let mut u9 = u_base.clone();
        u9.puzzle_hash = multi_spec.content_hash();
        u9.blocked_search_trace.puzzle_hash = multi_spec.content_hash();
        u9.blocked_search_trace.seal();
        u9.cert_hash = u9.compute_hash();
        let v9 = CertificateVerifier::verify(&multi_spec, &TypedCertificate::Uniqueness(u9), 20_000);
        push_item(items, "corrupt_uniqueness_on_multi", "malformed_cert", !v9.accepted, v9.reason);

        // Check 10: CountCertificate claiming exhaustive=true but empty exhaustion trace & inflated count
        let mut count_cert = CountCertificate {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: unique_spec.content_hash(),
            backend: SolverBackend::CpTrail,
            limit: 5,
            count: 2,
            exhaustive: true,
            witnesses: vec![e_base.solution.clone()],
            exhaustion_trace: None,
            stats: SolveStats::default(),
            cert_hash: String::new(),
        };
        count_cert.cert_hash = count_cert.compute_hash();
        let v10 = CertificateVerifier::verify(
            &unique_spec,
            &TypedCertificate::Count(count_cert),
            10_000,
        );
        push_item(items, "corrupt_count_witness_mismatch", "malformed_cert", !v10.accepted, v10.reason);

        // Check 11: Duplicate witness inside CountCertificate
        let mut dup_count = CountCertificate {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: unique_spec.content_hash(),
            backend: SolverBackend::CpTrail,
            limit: 5,
            count: 2,
            exhaustive: false,
            witnesses: vec![e_base.solution.clone(), e_base.solution.clone()],
            exhaustion_trace: None,
            stats: SolveStats::default(),
            cert_hash: String::new(),
        };
        dup_count.cert_hash = dup_count.compute_hash();
        let v11 = CertificateVerifier::verify(
            &unique_spec,
            &TypedCertificate::Count(dup_count),
            10_000,
        );
        push_item(items, "corrupt_count_duplicate_witness", "malformed_cert", !v11.accepted, v11.reason);
    } else {
        push_item(
            items,
            "corrupt_base_setup",
            "malformed_cert",
            false,
            "failed to solve base 4x4 puzzle for negative certificate checks".into(),
        );
    }

    // Check 12: Fabricated UNSAT certificate on a satisfiable puzzle with empty trace checkpoints
    let empty_4x4 = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    let mut trace = ProofTrace {
        schema_version: SCHEMA_VERSION.into(),
        puzzle_hash: empty_4x4.content_hash(),
        backend: SolverBackend::CpTrail,
        blocked_solutions: Vec::new(),
        checkpoints: vec![TraceCheckpoint {
            step_id: 1,
            depth: 0,
            label: CheckpointLabel::InitPropagation,
            cell: None,
            value: None,
            detail: "fake unsat".into(),
            state_digest: "deadbeef".into(),
        }],
        coverage: ProofCoverage::default(),
        trace_hash: String::new(),
    };
    trace.seal();
    let mut unsat_cert = UnsatisfiabilityCertificate {
        schema_version: SCHEMA_VERSION.into(),
        puzzle_hash: empty_4x4.content_hash(),
        backend: SolverBackend::CpTrail,
        unsat_trace: trace,
        stats: SolveStats::default(),
        cert_hash: String::new(),
    };
    unsat_cert.cert_hash = unsat_cert.compute_hash();
    let v12 = CertificateVerifier::verify(&empty_4x4, &TypedCertificate::Unsat(unsat_cert), 10_000);
    push_item(items, "corrupt_fabricated_unsat", "malformed_cert", !v12.accepted, v12.reason);
}
