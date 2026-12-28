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

    let report_rows: serde_json::Value = gl_core::read_verified_json(
        &dir.join("variant_exhaustive_report.json"),
    )
    .unwrap();
    let rows = report_rows.as_array().unwrap();
    for (name, literal_count) in [
        ("exhaustive_arrow_4x4", 24),
        ("exhaustive_anti_knight_4x4", 6),
        ("exhaustive_arrow_anti_knight_4x4", 2),
    ] {
        let row = rows.iter().find(|r| r["case"] == name)
            .unwrap_or_else(|| panic!("missing exhaustive variant {name}"));
        assert_eq!(row["oracle_count"], literal_count);
        assert_eq!(row["cp_count"], literal_count);
        assert_eq!(row["sat_count"], literal_count);
        assert_eq!(row["ok"], true);
    }

    let report = verifier::verify_evidence_bundle(&dir, true).unwrap();
    assert!(report.accepted, "verifier errors: {:?}", report.errors);
    assert_eq!(report.negative_controls.len(), 5);
    assert!(report
        .negative_controls
        .iter()
        .all(|nc| nc.rejected_as_expected));

    let _ = std::fs::remove_dir_all(&dir);
}
