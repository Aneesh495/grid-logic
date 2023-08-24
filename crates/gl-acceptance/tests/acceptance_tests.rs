use gl_acceptance::{runner, verifier};

#[test]
fn acceptance_pilot_and_five_semantic_negative_controls_pass() {
    let dir = std::env::temp_dir().join("gl_acceptance_pilot_test");
    let _ = std::fs::remove_dir_all(&dir);

    let man = runner::run_acceptance(&dir, 2026, 40, false).unwrap();
    assert!(
        man.gates.iter().all(|g| g.status == "passed"),
        "not all gates passed: {:?}",
        man.gates
    );

    let report = verifier::verify_evidence_bundle(&dir, true).unwrap();
    assert!(report.accepted, "verifier errors: {:?}", report.errors);
    assert_eq!(report.negative_controls.len(), 5);
    assert!(report
        .negative_controls
        .iter()
        .all(|nc| nc.rejected_as_expected));

    let _ = std::fs::remove_dir_all(&dir);
}
