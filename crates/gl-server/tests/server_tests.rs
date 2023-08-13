use gl_core::*;
use gl_ocr::render_grid_image;
use gl_server::api::{encode_base64, OcrRequest, TutorStepRequest, VerifyRequest};
use gl_server::*;
use gl_verifier::CertificateVerifier;

#[test]
fn presets_and_integrated_diagonal_killer_demo_verify_cleanly() {
    let demo = integrated_diagonal_killer_demo_spec();
    assert!(validate_puzzle_spec(&demo).valid);

    let state = AppState::new(std::env::temp_dir().join("gl_server_test_sessions"));
    let resp = handle_solve(
        &state,
        SolveRequest {
            spec: demo.clone(),
            strategy: gl_solver::SolverStrategy::Auto,
            limit: 2,
            budget: None,
            request_id: Some("demo-req".into()),
        },
    );
    assert_eq!(resp.status, SolveStatus::Unique);
    assert!(!resp.verifier_verdicts.is_empty());
    assert!(resp.verifier_verdicts.iter().all(|v| v.accepted));

    // Request two checked human deductions
    let s1 = handle_tutor_step(TutorStepRequest {
        spec: demo.clone(),
        current_grid: None,
        user_eliminations: None,
        step_index: Some(1),
    });
    assert!(s1.valid);
    let step1 = s1.step.expect("expected first deduction on diagonal killer demo");
    let mut grid = demo.givens.clone();
    for p in &step1.placements {
        grid[p.cell] = p.symbol;
    }
    let s2 = handle_tutor_step(TutorStepRequest {
        spec: demo.clone(),
        current_grid: Some(grid),
        user_eliminations: None,
        step_index: Some(2),
    });
    assert!(s2.valid);
    assert!(s2.step.is_some());

    // Validate presets list
    let presets = handle_presets();
    assert!(presets.presets.len() >= 6);
    for p in &presets.presets {
        if p.key != "unsat_4x4" {
            assert!(validate_puzzle_spec(&p.spec).valid);
        }
    }
}

#[test]
fn ocr_api_and_session_persistence() {
    let spec = parse_compact_grid(
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79",
        GridDims::classic_9x9(),
    )
    .unwrap();
    let img = render_grid_image(&spec.givens, 9, 44);
    let png = img.encode_png().unwrap();
    let b64 = encode_base64(&png);

    let ocr_res = handle_ocr(OcrRequest {
        image_base64: b64,
        size: 9,
        threshold: Some(0.70),
    })
    .unwrap();
    assert_eq!(ocr_res.cells.len(), 81);

    let dir = std::env::temp_dir().join("gl_server_session_roundtrip");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sess = SavedSession {
        session_id: "sess_1".into(),
        title: "Demo".into(),
        updated_at_epoch_ms: 123456,
        spec: spec.clone(),
        history_nodes: serde_json::json!([{"id":"root"}]),
        active_node_id: "root".into(),
    };
    save_session(&dir, &sess).unwrap();
    let loaded = list_sessions(&dir);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].spec, spec);
    let _ = std::fs::remove_dir_all(&dir);

    let _ = VerifyRequest {
        spec,
        certificate: TypedCertificate::Existence(ExistenceCertificate::new(
            "x".into(),
            SolverBackend::External,
            vec![],
            SolveStats::default(),
        )),
        oracle_node_budget: None,
    };
    let _ = CertificateVerifier::verify;
}
