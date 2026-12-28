use gl_core::*;
use gl_solver::*;
use gl_verifier::*;

#[test]
fn verifier_accepts_valid_certificates_and_matches_tiny_oracle() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let spec = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();

    let resp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::Dlx,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    assert_eq!(resp.status, SolveStatus::Unique);
    for cert in &resp.certificates {
        let verdict = CertificateVerifier::verify(&spec, cert, 200_000);
        assert!(verdict.accepted, "expected accepted: {:?}", verdict.errors);
    }

    let oracle = TinyOracleSolver::solve(&spec, 2, &[], 200_000).unwrap();
    assert!(oracle.exhaustive);
    assert_eq!(oracle.solutions.len(), 1);
}

#[test]
fn semantic_negative_controls_reject_even_with_recomputed_hashes() {
    // Puzzle with 2+ solutions (almost empty 4x4)
    let mut ambig = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    ambig.givens[0] = 1;
    ambig.givens[1] = 2;

    let resp_ambig = SolverEngine::count_with_certificates(
        &ambig,
        2,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    assert_eq!(resp_ambig.status, SolveStatus::Multiple);
    let count_cert = resp_ambig
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Count(cc) => Some(cc.clone()),
            _ => None,
        })
        .unwrap();
    let sol1 = count_cert.witnesses[0].clone();

    // 1. Mutated solution in ExistenceCertificate with recomputed cert_hash
    let mut bad_sol = sol1.clone();
    bad_sol.swap(2, 3);
    let forged_exist = ExistenceCertificate::new(
        ambig.content_hash(),
        SolverBackend::External,
        bad_sol,
        SolveStats::default(),
    );
    let v1 = CertificateVerifier::verify(&ambig, &TypedCertificate::Existence(forged_exist), 50_000);
    assert!(!v1.accepted);

    // 2. Tampered UniquenessCertificate claiming uniqueness for an ambiguous puzzle (missed alternative),
    // with valid trace_hash and cert_hash
    let mut forged_trace = ProofTrace {
        schema_version: SCHEMA_VERSION.into(),
        puzzle_hash: ambig.content_hash(),
        backend: SolverBackend::External,
        blocked_solutions: vec![sol1.clone()],
        checkpoints: vec![TraceCheckpoint {
            step_id: 1,
            depth: 0,
            label: CheckpointLabel::BranchExhausted,
            cell: None,
            value: None,
            detail: "forged exhaustion".into(),
            state_digest: "deadbeef".into(),
        }],
        coverage: ProofCoverage {
            total_checkpoints: 1,
            branch_points: 0,
            conflict_points: 0,
            exhausted_branches: 1,
            max_depth: 0,
            truncated: false,
        },
        trace_hash: String::new(),
    };
    forged_trace.seal();

    let mut forged_unique = UniquenessCertificate {
        schema_version: SCHEMA_VERSION.into(),
        puzzle_hash: ambig.content_hash(),
        backend: SolverBackend::External,
        solution: sol1.clone(),
        blocked_search_trace: forged_trace.clone(),
        stats: SolveStats::default(),
        cert_hash: String::new(),
    };
    forged_unique.cert_hash = forged_unique.compute_hash();
    let v2 = CertificateVerifier::verify(
        &ambig,
        &TypedCertificate::Uniqueness(forged_unique),
        50_000,
    );
    assert!(!v2.accepted);
    assert!(v2.reason.contains("alternative solution"));

    // 3. Forged UnsatisfiabilityCertificate on solvable puzzle with recomputed hashes
    let mut forged_unsat = UnsatisfiabilityCertificate {
        schema_version: SCHEMA_VERSION.into(),
        puzzle_hash: ambig.content_hash(),
        backend: SolverBackend::External,
        unsat_trace: forged_trace,
        stats: SolveStats::default(),
        cert_hash: String::new(),
    };
    forged_unsat.cert_hash = forged_unsat.compute_hash();
    let v3 = CertificateVerifier::verify(&ambig, &TypedCertificate::Unsat(forged_unsat), 50_000);
    assert!(!v3.accepted);
    assert!(v3.reason.contains("unsat claim falsified"));

    // 4. External JSON certificate validation and puzzle mismatch check
    let unique_9x9 = parse_compact_grid(
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79",
        GridDims::classic_9x9(),
    )
    .unwrap();
    let valid_ext = ExistenceCertificate::new(
        ambig.content_hash(),
        SolverBackend::External,
        sol1.clone(),
        SolveStats::default(),
    );
    let ext_json = serde_json::to_string(&TypedCertificate::Existence(valid_ext)).unwrap();
    assert!(CertificateVerifier::verify_external_json(&ambig, &ext_json, 50_000).accepted);
    assert!(!CertificateVerifier::verify_external_json(&unique_9x9, &ext_json, 50_000).accepted);

    // 5. False elimination detection
    let true_val = sol1[2];
    let ok_elim = CertificateVerifier::verify_elimination_soundness(&ambig, 2, 1, 50_000).unwrap();
    assert!(ok_elim); // cell 2 cannot be 1 because cell 0 is 1 in same row
    let false_elim =
        CertificateVerifier::verify_elimination_soundness(&ambig, 2, true_val, 50_000).unwrap();
    assert!(!false_elim);
}

#[test]
fn trace_replay_and_holdout_evaluation_check_distinct_statuses() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let spec = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();
    let resp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let uniq = resp
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u),
            _ => None,
        })
        .unwrap();
    let replay = replay_trace_checkpoints(&spec, &uniq.blocked_search_trace);
    assert!(replay.errors.is_empty());

    let hold = evaluate_holdout_case(
        "classic_wiki",
        &spec,
        HoldoutExpectedStatus::Unique,
        resp.status,
        &resp.certificates,
        100_000,
    );
    assert!(hold.certificate_accepted && hold.oracle_agreed);
}

#[test]
fn capped_tiny_oracle_distinguishes_witnesses_from_exhaustion() {
    let spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    let full = TinyOracleSolver::solve(&spec, 289, &[], 100_000).unwrap();
    assert_eq!(full.solutions.len(), 288);
    assert!(full.exhaustive);
    for limit in [1, 2, 17] {
        let result = TinyOracleSolver::solve(&spec, limit, &[], 100_000).unwrap();
        assert_eq!(result.solutions, full.solutions[..limit]);
        assert!(!result.exhaustive, "capped count must not claim all 288 solutions");
    }
    let blocked = TinyOracleSolver::solve(&spec, 1, &full.solutions[..1], 100_000).unwrap();
    assert_eq!(blocked.solutions, full.solutions[1..2]);
    assert!(!blocked.exhaustive);
    let mut fixed = spec.clone();
    fixed.givens = full.solutions[0].clone();
    let exact = TinyOracleSolver::solve(&fixed, 1, &[], 100).unwrap();
    assert_eq!(exact.solutions, full.solutions[..1]);
    assert!(exact.exhaustive, "no unvisited branches in a fully given board");
    let no_alternative = TinyOracleSolver::solve(&fixed, 1, &exact.solutions, 100).unwrap();
    assert!(no_alternative.exhaustive && no_alternative.solutions.is_empty());
    let stopped = TinyOracleSolver::solve(&spec, 289, &[], 0).unwrap();
    assert!(!stopped.exhaustive && stopped.solutions.is_empty());
}

#[test]
fn forged_exhaustive_count_and_unique_holdout_rejected_on_capped_witnesses() {
    let spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    let oracle = TinyOracleSolver::solve(&spec, 2, &[], 100_000).unwrap();
    let mut trace = ProofTrace {
        schema_version: SCHEMA_VERSION.into(),
        puzzle_hash: spec.content_hash(),
        backend: SolverBackend::External,
        blocked_solutions: vec![],
        checkpoints: vec![TraceCheckpoint {
            step_id: 1, depth: 0, label: CheckpointLabel::BranchExhausted,
            cell: None, value: None, detail: "synthetic false count".into(),
            state_digest: "deadbeef".into(),
        }],
        coverage: ProofCoverage {
            total_checkpoints: 1, branch_points: 0, conflict_points: 0,
            exhausted_branches: 1, max_depth: 0, truncated: false,
        },
        trace_hash: String::new(),
    };
    trace.seal();
    let mut cert = CountCertificate {
        schema_version: SCHEMA_VERSION.into(), puzzle_hash: spec.content_hash(),
        backend: SolverBackend::External, limit: 1, count: 1, exhaustive: true,
        witnesses: vec![oracle.solutions[0].clone()], exhaustion_trace: Some(trace),
        stats: SolveStats::default(), cert_hash: String::new(),
    };
    cert.cert_hash = cert.compute_hash();
    let verdict = CertificateVerifier::verify_count(&spec, &cert, 100_000);
    assert!(!verdict.accepted);
    let existence = ExistenceCertificate::new(
        spec.content_hash(), SolverBackend::External, oracle.solutions[0].clone(), SolveStats::default(),
    );
    let holdout = evaluate_holdout_case(
        "ambiguous", &spec, HoldoutExpectedStatus::Unique, SolveStatus::Unique,
        &[TypedCertificate::Existence(existence)], 100_000,
    );
    assert!(!holdout.oracle_agreed, "two direct witnesses falsify unique regardless of exhaustion");
}

#[test]
fn holdout_evidence_distinguishes_exhaustion_structure_and_existence() {
    let spec = parse_compact_grid(
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79",
        GridDims::classic_9x9(),
    ).unwrap();
    let solved = SolverEngine::solve_and_prove_uniqueness(
        &spec, SolverStrategy::Dlx, SolverBudget::default(), CancellationToken::new());
    assert_eq!(solved.status, SolveStatus::Unique);
    let check = |certs: &[TypedCertificate], budget| evaluate_holdout_case(
        "literal_unique", &spec, HoldoutExpectedStatus::Unique, SolveStatus::Unique, certs, budget);
    assert_eq!(check(&solved.certificates, 200_000).evidence, HoldoutEvidence::OracleExhaustive);
    assert_eq!(check(&solved.certificates, 0).evidence, HoldoutEvidence::StructuralOnly);
    let existence = solved.certificates.iter().find(|c| matches!(c, TypedCertificate::Existence(_))).unwrap().clone();
    let missing = check(&[existence], 200_000);
    assert_eq!(missing.evidence, HoldoutEvidence::Rejected);
    assert!(!missing.certificate_accepted);
}


#[test]
fn dense_large_uniqueness_is_independently_replayed_with_a_bounded_budget() {
    for block in [5usize, 6] {
        let n = block * block;
        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(block, block));
        if n > 25 {
            spec.profile = ProfileConfig::extended();
        }
        for r in 0..n {
            for c in 0..n {
                spec.givens[r * n + c] = ((r * block + r / block + c) % n + 1) as u16;
            }
        }
        // Known single completion; removing one clue in each row still
        // leaves the missing symbol forced by its row.
        for r in 0..n {
            spec.givens[r * n + r] = 0;
        }
        spec.ensure_id();
        let solved = SolverEngine::solve_and_prove_uniqueness(
            &spec, SolverStrategy::CpTrail, SolverBudget::default(), CancellationToken::new(),
        );
        assert_eq!(solved.status, SolveStatus::Unique);
        let cert = solved.certificates.iter().find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u),
            _ => None,
        }).expect("retained uniqueness proof");
        let verdict = CertificateVerifier::verify_uniqueness(&spec, cert, 100_000);
        assert!(verdict.accepted, "{n}: {:?}", verdict.errors);
        assert!(verdict.checked_oracle_replay, "{n}: dense large proof must be independently exhausted");
        let zero_budget = CertificateVerifier::verify_uniqueness(&spec, cert, 0);
        assert!(zero_budget.accepted && !zero_budget.checked_oracle_replay);
    }
}


#[test]
fn independent_oracle_supports_the_full_extended_64_symbol_alphabet() {
    let n = 64usize;
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(8, 8));
    spec.profile = ProfileConfig::extended();
    for r in 0..n {
        for c in 0..n {
            spec.givens[r*n+c] = ((r*8 + r/8 + c) % n + 1) as u16;
        }
    }
    let witness = spec.givens.clone();
    spec.givens[63] = 0; // symbol 64 occupies the high bit of the native mask
    spec.ensure_id();
    let result = TinyOracleSolver::solve(&spec, 2, &[], 4).unwrap();
    assert!(result.exhaustive);
    assert_eq!(result.solutions, vec![witness]);
}

#[test]
fn independent_house_supports_exhaust_anti_knight_and_impossible_units() {
    let mut classic = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    classic.givens[4] = 3;
    classic.givens[8] = 2;
    classic.ensure_id();
    let reduced = TinyOracleSolver::solve(&classic, 25, &[], 181).unwrap();
    assert!(reduced.exhaustive, "hidden single must close the complete 24-witness search, nodes={}", reduced.nodes_visited);
    assert_eq!(reduced.solutions.len(), 24);
    let mut knight = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    knight.variants.anti_knight = true;
    knight.ensure_id();
    let reduced = TinyOracleSolver::solve(&knight, 25, &[], 257).unwrap();
    assert!(reduced.exhaustive, "anti-knight peers must constrain support without becoming houses, nodes={}", reduced.nodes_visited);
    assert_eq!(reduced.solutions.len(), 24);
    let distinct: std::collections::HashSet<_> = reduced.solutions.iter().collect();
    assert_eq!(distinct.len(), 24);
    knight.variants.diagonal = true;
    knight.ensure_id();
    let impossible = TinyOracleSolver::solve(&knight, 2, &[], 5).unwrap();
    assert!(impossible.exhaustive && impossible.solutions.is_empty());
    let mut diagonal = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    diagonal.variants.diagonal = true;
    diagonal.ensure_id();
    let diagonal_result = TinyOracleSolver::solve(&diagonal, 49, &[], 1000).unwrap();
    assert!(diagonal_result.exhaustive);
    assert_eq!(diagonal_result.solutions.len(), 48);
    let no_place = parse_compact_grid(
        "12345.... .....9... ........9 ......... ......... ......... ......... ......... ........."
            .replace(' ', "").as_str(), GridDims::classic_9x9()).unwrap();
    let impossible = TinyOracleSolver::solve(&no_place, 2, &[], 1).unwrap();
    assert!(impossible.exhaustive && impossible.solutions.is_empty());
    assert_eq!(impossible.nodes_visited, 1);
}
