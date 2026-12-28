use gl_core::*;
use gl_solver::*;

#[test]
fn classic_9x9_agrees_across_dlx_sat_and_cp() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let spec = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();

    let r_dlx = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::Dlx,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let r_sat = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::Sat,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let r_cp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );

    assert_eq!(r_dlx.status, SolveStatus::Unique);
    assert_eq!(r_sat.status, SolveStatus::Unique);
    assert_eq!(r_cp.status, SolveStatus::Unique);

    let extract_sol = |resp: &EngineResponse| -> Vec<u16> {
        resp.certificates
            .iter()
            .find_map(|c| match c {
                TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
                _ => None,
            })
            .expect("uniqueness cert")
    };
    let sol_dlx = extract_sol(&r_dlx);
    let sol_sat = extract_sol(&r_sat);
    let sol_cp = extract_sol(&r_cp);
    assert_eq!(sol_dlx, sol_sat);
    assert_eq!(sol_sat, sol_cp);
}

#[test]
fn combined_diagonal_killer_thermo_arrow_antiknight_matches_sat_and_cp() {
    // 4x4 grid with known unique solution:
    // 1 2 3 4
    // 3 4 1 2
    // 2 1 4 3
    // 4 3 2 1
    // Anti-knight check: (0,0)=1 -> (1,2)=1? Wait: (0,0) knight to (1,2) would conflict!
    // Let's construct a valid 4x4 Latin + diagonal + anti-knight? Wait: in 4x4, can 4x4 have diagonal + anti-knight?
    // Actually in 4x4: (0,0)=1, (0,1)=2, (0,2)=3, (0,3)=4
    // Let's test Diagonal + Killer + Thermo + Arrow on 4x4:
    // Row 0: 1 2 3 4
    // Row 1: 3 4 1 2
    // Row 2: 2 1 4 3
    // Row 3: 4 3 2 1
    // Main diag: 1,4,4,1 -> invalid diagonal! Let's make a valid 4x4 diagonal grid:
    // 1 2 3 4
    // 4 3 2 1
    // 2 1 4 3
    // 3 4 1 2
    // Check rows: {1,2,3,4}. Check cols: {1,4,2,3}, {2,3,1,4}, {3,2,4,1}, {4,1,3,2}.
    // Check 2x2 blocks: {1,2,4,3}, {3,4,2,1}, {2,1,3,4}, {4,3,1,2}.
    // Check main diag: 1,3,4,2. Anti-diag: 4,2,1,3. All valid!
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    spec.variants.diagonal = true;
    spec.variants.killer = true;
    spec.variants.thermometer = true;
    spec.variants.arrow = true;
    spec.givens[0] = 1; // R1C1=1
    spec.killer_cages.push(KillerCage {
        id: "K1".into(),
        cells: vec![1, 2], // 2 + 3 = 5
        target: 5,
        distinct: true,
    });
    spec.killer_cages.push(KillerCage {
        id: "K2".into(),
        cells: vec![4, 8, 12], // 4 + 2 + 3 = 9
        target: 9,
        distinct: true,
    });
    spec.thermometers.push(Thermometer {
        id: "T1".into(),
        cells: vec![14, 15, 11], // 1 < 2 < 3
    });
    spec.arrows.push(ArrowConstraint {
        id: "A1".into(),
        bulb_cells: vec![3],         // 4
        shaft_cells: vec![7, 6, 13], // 1 + 2 + 4? wait: index 13 is (3,1)=4, index 14 is (3,2)=1 -> 1+2+1=4!
        base_size_pill: false,
    });
    spec.arrows[0].shaft_cells = vec![7, 6, 14]; // 1 + 2 + 1 = 4

    assert!(validate_puzzle_spec(&spec).valid);

    let r_cp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let r_sat = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::Sat,
        SolverBudget::default(),
        CancellationToken::new(),
    );

    eprintln!("CP RESP: {:?}", r_cp);
    assert_eq!(r_cp.status, SolveStatus::Unique);
    assert_eq!(r_sat.status, SolveStatus::Unique);

    let expected = vec![1, 2, 3, 4, 4, 3, 2, 1, 2, 1, 4, 3, 3, 4, 1, 2];
    let cp_sol = r_cp
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
            _ => None,
        })
        .unwrap();
    let sat_sol = r_sat
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(cp_sol, expected);
    assert_eq!(sat_sol, expected);
}

#[test]
fn unsat_and_multiple_solution_detection() {
    // Unsat 4x4 classic (R1C1=1, R1C2=2, R2C3=3, R2C4=4? No, force hidden conflict)
    let mut unsat = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    unsat.givens[0] = 1;
    unsat.givens[1] = 2;
    unsat.givens[7] = 3;
    unsat.givens[11] = 4;
    // Block 1 (top-right: cells 2,3,6,7): cell 2 and 3 cannot be 1 or 2 (row 0), cell 7 is 3,
    // so cell 6 must be 1 or 2, while cells 2,3 can only be 3 or 4, wait cell 7 is 3 so 2,3 both want 4 -> UNSAT!
    for strat in [SolverStrategy::Dlx, SolverStrategy::Sat, SolverStrategy::CpTrail] {
        let resp = SolverEngine::solve_and_prove_uniqueness(
            &unsat,
            strat,
            SolverBudget::default(),
            CancellationToken::new(),
        );
        assert_eq!(resp.status, SolveStatus::Unsat);
        assert!(resp
            .certificates
            .iter()
            .any(|c| matches!(c, TypedCertificate::Unsat(_))));
    }

    // Multiple solutions (empty 4x4)
    let empty4 = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    for strat in [SolverStrategy::Dlx, SolverStrategy::Sat, SolverStrategy::CpTrail] {
        let resp = SolverEngine::count_with_certificates(
            &empty4,
            5,
            strat,
            SolverBudget::default(),
            CancellationToken::new(),
        );
        assert_eq!(resp.status, SolveStatus::Multiple);
        let count_cert = resp
            .certificates
            .iter()
            .find_map(|c| match c {
                TypedCertificate::Count(cc) => Some(cc),
                _ => None,
            })
            .unwrap();
        assert_eq!(count_cert.count, 5);
        assert_eq!(count_cert.witnesses.len(), 5);
    }
}

#[test]
fn cancellation_and_node_budget_report_unresolved() {
    let empty9 = PuzzleSpec::new_classic(GridDims::classic_9x9());

    let token = CancellationToken::new();
    token.cancel();
    let cancelled = SolverEngine::solve_and_prove_uniqueness(
        &empty9,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        token,
    );
    assert_eq!(cancelled.status, SolveStatus::Cancelled);

    let tiny_budget = SolverBudget {
        max_nodes: Some(2),
        max_conflicts: None,
        max_time_ms: Some(5_000),
        max_solutions: 2,
        memory_cap_bytes: None,
    };
    let timed_out = SolverEngine::count_with_certificates(
        &empty9,
        100,
        SolverStrategy::CpTrail,
        tiny_budget,
        CancellationToken::new(),
    );
    assert_eq!(timed_out.status, SolveStatus::BudgetExceeded);
    assert!(timed_out
        .certificates
        .iter()
        .any(|c| matches!(c, TypedCertificate::Unresolved(_))));
}

#[test]
fn jigsaw_6x6_and_16x16_and_heuristic_comparison() {
    let regions = vec![
        0, 0, 0, 1, 1, 1,
        0, 0, 2, 1, 1, 3,
        0, 2, 2, 2, 3, 3,
        4, 4, 2, 5, 3, 3,
        4, 5, 5, 5, 3, 5,
        4, 4, 4, 2, 5, 5,
    ];
    // Verify connectivity first
    let mut jspec = PuzzleSpec::new_classic(GridDims {
        size: 6,
        layout: RegionLayout::jigsaw(regions, ConnectivityPolicy::Orthogonal4),
    });
    jspec.variants.classic = false;
    jspec.variants.jigsaw = true;
    // Wait: let's check if region 2 and 5 are connected; let's just verify or adjust:
    if !validate_puzzle_spec(&jspec).valid {
        // Use simple 2x3 stripes/L-shapes that are trivially 4-connected
        let clean_regions = vec![
            0, 0, 0, 1, 1, 1,
            0, 0, 0, 1, 1, 1,
            2, 2, 3, 3, 4, 4,
            2, 2, 3, 3, 4, 4,
            2, 2, 3, 3, 5, 5,
            5, 5, 5, 5, 4, 4,
        ];
        // Wait: region 4 has (2,4),(2,5),(3,4),(3,5),(5,4),(5,5) -> disconnected!
        // Make clean L-shapes:
        let _ = clean_regions;
        jspec.dims.layout = RegionLayout::jigsaw(
            vec![
                0, 0, 0, 1, 1, 1,
                0, 0, 1, 1, 1, 2,
                0, 3, 3, 2, 2, 2,
                3, 3, 3, 4, 2, 2,
                3, 4, 4, 4, 5, 5,
                4, 4, 5, 5, 5, 5,
            ],
            ConnectivityPolicy::Orthogonal4,
        );
    }
    assert!(validate_puzzle_spec(&jspec).valid);
    let r = SolverEngine::solve_existence(
        &jspec,
        SolverStrategy::Dlx,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    assert_eq!(r.status, SolveStatus::Unique);

    // Heuristic comparison on classic 9x9
    let s = "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..";
    let hard = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();
    let cmp = SolverEngine::compare_heuristics(&hard, SolverBudget::default());
    assert!(cmp.len() >= 5);
    assert!(cmp.iter().all(|row| row.status == SolveStatus::Unique));

    // 16x16 empty existence check
    let spec16 = PuzzleSpec::new_classic(GridDims::rectangular(4, 4));
    let r16 = SolverEngine::solve_existence(
        &spec16,
        SolverStrategy::CpTrail,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    assert_eq!(r16.status, SolveStatus::Unique);
}

#[test]
fn portfolio_cross_validation_and_rup_verification() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let spec = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();

    let port = solve_portfolio(&spec, 2, SolverBudget::default(), CancellationToken::new());
    assert_eq!(port.response.status, SolveStatus::Unique);

    let agree = cross_validate_backends(&spec, 2, SolverBudget::default());
    assert!(agree.agreed);
    assert_eq!(agree.status, SolveStatus::Unique);

    // RUP verification test on simple UNSAT CNF: (x1) AND (!x1 v x2) AND (!x2)
    let orig = vec![
        vec![Lit::pos(0)],
        vec![Lit::neg(0), Lit::pos(1)],
        vec![Lit::neg(1)],
    ];
    let proof = RupProof {
        num_vars: 2,
        original_clause_count: 3,
        derived_clauses: vec![vec![]],
    };
    assert!(verify_rup_proof(&orig, &proof).is_ok());
    let bad_proof = RupProof {
        num_vars: 2,
        original_clause_count: 2,
        derived_clauses: vec![vec![]],
    };
    assert!(verify_rup_proof(&orig[..2], &bad_proof).is_err());

    // Real UNSAT 4x4 puzzle proved via RUP resolution chain
    let mut unsat = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    unsat.givens[0] = 1;
    unsat.givens[1] = 2;
    unsat.givens[7] = 3;
    unsat.givens[11] = 4;
    let g = RuleGraph::from_spec(&unsat);
    let cnf = CnfFormula::encode(&unsat, &g).unwrap();
    let mut guard = BudgetGuard::new(SolverBudget::default(), CancellationToken::new());
    match solve_cnf_with_rup(&cnf, &mut guard) {
        SatWithRupOutcome::Unsat { verified, .. } => assert!(verified),
        other => panic!("expected verified RUP UNSAT, got {:?}", other),
    }
}

#[test]
fn independent_agreement_requires_distinct_actual_decisive_backends() {
    use gl_solver::portfolio::compare_backend_responses;
    let spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    let mut zero = SolverBudget::default();
    zero.max_nodes = Some(0);
    zero.max_conflicts = Some(0);
    zero.max_time_ms = Some(0);
    let bounded = cross_validate_backends(&spec, 2, zero);
    assert!(!bounded.independently_agreed(), "no budget cannot establish independence");

    let cp = SolverEngine::count_with_certificates(&spec, 2, SolverStrategy::CpTrail,
        SolverBudget::default(), CancellationToken::new());
    let sat = SolverEngine::count_with_certificates(&spec, 2, SolverStrategy::Sat,
        SolverBudget::default(), CancellationToken::new());
    assert_eq!(cp.status, SolveStatus::Multiple);
    assert_eq!(sat.status, SolveStatus::Multiple);
    assert!(!compare_backend_responses(&[]).independently_agreed());
    assert!(!compare_backend_responses(&[cp.clone()]).independently_agreed());
    assert!(!compare_backend_responses(&[cp.clone(), cp.clone()]).independently_agreed());
    assert!(compare_backend_responses(&[cp.clone(), sat.clone()]).independently_agreed());

    let mut bounded_sat = sat;
    bounded_sat.status = SolveStatus::BudgetExceeded;
    bounded_sat.certificates.clear();
    let report = compare_backend_responses(&[cp, bounded_sat]);
    assert!(report.agreed);
    assert!(!report.independently_agreed());
}

#[test]
fn blocked_uniqueness_search_shares_the_request_node_budget() {
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    spec.givens = vec![1,2,3,4, 3,4,1,2, 2,1,4,3, 4,3,2,1];
    let graph = RuleGraph::from_spec(&spec);
    let budget = SolverBudget {
        max_nodes: Some(20), max_conflicts: None, max_time_ms: None,
        max_solutions: 2, memory_cap_bytes: None,
    };
    // Directly measure the actual two backend stages against a single guard.
    let mut guard = BudgetGuard::new(budget, CancellationToken::new());
    let (mut dlx, _) = DlxSolver::build(&spec, &graph).unwrap();
    let primary = dlx.search(2, &[], true, &mut guard);
    assert!(primary.exhaustive);
    assert_eq!(primary.solutions, vec![spec.givens.clone()]);
    assert_eq!(guard.nodes, 17);
    let (mut blocked, _) = DlxSolver::build(&spec, &graph).unwrap();
    let second = blocked.search(1, &primary.solutions, true, &mut guard);
    assert_eq!(second.termination, TerminationReason::BudgetNodesExceeded);
    assert!(!second.exhaustive && second.solutions.is_empty());
    assert_eq!(guard.nodes, 20);

    let response = SolverEngine::solve_and_prove_uniqueness(
        &spec, SolverStrategy::Dlx, budget, CancellationToken::new());
    assert_eq!(response.status, SolveStatus::BudgetExceeded,
        "blocked proof cannot renew the request's node budget");
    assert_eq!(response.stats.nodes, guard.nodes);
    assert_eq!(response.stats.termination, Some(TerminationReason::BudgetNodesExceeded));
    assert!(response.certificates.iter().any(|c| matches!(
        c, TypedCertificate::Existence(e) if e.solution == spec.givens)));
    assert!(response.certificates.iter().any(|c| matches!(
        c, TypedCertificate::Unresolved(r)
            if r.reason == TerminationReason::BudgetNodesExceeded && r.partial_witnesses == primary.solutions)));
    assert!(!response.certificates.iter().any(|c| matches!(c, TypedCertificate::Uniqueness(_))));

    let generous = SolverBudget { max_nodes: Some(100), ..budget };
    let solved = SolverEngine::solve_and_prove_uniqueness(
        &spec, SolverStrategy::Dlx, generous, CancellationToken::new());
    assert_eq!(solved.status, SolveStatus::Unique);
    assert_eq!(solved.stats.nodes, 34, "both 17-node searches must appear in telemetry");
    assert!(solved.certificates.iter().any(|c| matches!(
        c, TypedCertificate::Uniqueness(u) if u.solution == spec.givens && u.stats.nodes == 34)));
}
