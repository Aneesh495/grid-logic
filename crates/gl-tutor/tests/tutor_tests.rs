use gl_core::*;
use gl_solver::*;
use gl_tutor::*;
use gl_verifier::*;

#[test]
fn tutor_solves_classic_puzzle_without_peeking_and_validates_every_step() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let spec = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();

    let exact = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        SolverStrategy::Dlx,
        SolverBudget::default(),
        CancellationToken::new(),
    );
    let expected = exact
        .certificates
        .iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
            _ => None,
        })
        .unwrap();

    let report = HumanTutor::solve_human(&spec, 500).unwrap();
    assert_eq!(report.status, TutorStatus::Solved);
    assert_eq!(report.final_grid, expected);
    assert!(!report.steps.is_empty());

    // Replay every deduction step independently from clean board
    let replayed = replay_and_verify_tutor_steps(&spec, &report.steps).unwrap();
    assert_eq!(replayed.grid, expected);

    // Validate every elimination and placement against exact solution
    for step in &report.steps {
        for p in &step.placements {
            assert_eq!(expected[p.cell], p.symbol);
        }
        for e in &step.eliminations {
            assert_ne!(
                expected[e.cell], e.symbol,
                "tutor eliminated true symbol {} at cell {}",
                e.symbol, e.cell
            );
        }
    }
}

#[test]
fn tutor_detects_xwing_and_reports_honest_bifurcation_on_ai_escargot() {
    // Arto Inkala's ultra-hard puzzle requires bifurcation beyond local human patterns
    let hard_s = "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..";
    let spec = parse_compact_grid(hard_s, GridDims::classic_9x9()).unwrap();
    let report = HumanTutor::solve_human(&spec, 500).unwrap();
    assert_eq!(report.status, TutorStatus::BifurcationRequired);
    let advice = report.bifurcation.expect("bifurcation advice expected");
    assert!(advice.candidates.len() >= 2);
    assert!(advice.reason.contains("Exact branching"));

    // Also test a crafted X-Wing board where 7 is locked in Rows 1 & 4 across Cols 2 & 6
    let graph = RuleGraph::from_spec(&PuzzleSpec::new_classic(GridDims::classic_9x9()));
    let mut board = TutorBoard::from_spec(&PuzzleSpec::new_classic(GridDims::classic_9x9()), &graph).unwrap();
    // Keep only 7 in cols 1 and 5 on rows 0 and 3
    for c in 0..9 {
        if c != 1 && c != 5 {
            board.candidates[0 * 9 + c].remove(7);
            board.candidates[3 * 9 + c].remove(7);
        }
    }
    let step = fish_wings::find_basic_fish(&board, &graph, 2, 1).expect("expected X-Wing");
    assert_eq!(step.technique, TechniqueKind::XWing);
    assert!(!step.eliminations.is_empty());
    assert!(step.eliminations.iter().all(|e| e.symbol == 7));
}

#[test]
fn tutor_variant_deductions_and_soundness_verification() {
    // 4x4 Diagonal + Killer + Thermo + Arrow puzzle
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    spec.variants.diagonal = true;
    spec.variants.killer = true;
    spec.variants.thermometer = true;
    spec.variants.arrow = true;
    spec.givens[0] = 1;
    spec.killer_cages.push(KillerCage {
        id: "K1".into(),
        cells: vec![1, 2],
        target: 5,
        distinct: true,
    });
    spec.killer_cages.push(KillerCage {
        id: "K2".into(),
        cells: vec![4, 8, 12],
        target: 9,
        distinct: true,
    });
    spec.thermometers.push(Thermometer {
        id: "T1".into(),
        cells: vec![14, 15, 11],
    });
    spec.arrows.push(ArrowConstraint {
        id: "A1".into(),
        bulb_cells: vec![3],
        shaft_cells: vec![7, 6, 14],
        base_size_pill: false,
    });

    let report = HumanTutor::solve_human(&spec, 200).unwrap();
    assert_eq!(report.status, TutorStatus::Solved);

    // Independently check soundness of every elimination using TinyOracleSolver
    for step in &report.steps {
        for e in &step.eliminations {
            let sound = CertificateVerifier::verify_elimination_soundness(
                &spec,
                e.cell,
                e.symbol,
                50_000,
            )
            .unwrap();
            assert!(
                sound,
                "unsound elimination in {:?}: cell {} symbol {}",
                step.technique, e.cell, e.symbol
            );
        }
    }
}
