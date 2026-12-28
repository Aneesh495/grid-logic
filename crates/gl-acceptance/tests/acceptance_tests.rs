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

    // The full pilot denominator must correspond to actual independently checked
    // records rather than a sample. A missing record cannot receive acceptance.
    let corpus: gl_generator::corpus::CorpusManifest =
        gl_core::read_verified_json(&dir.join("corpus/manifest.json")).unwrap();
    let jsonl = dir.join("corpus/corpus.jsonl");
    let contents = std::fs::read_to_string(&jsonl).unwrap();
    let mut rows: Vec<&str> = contents.lines().collect();
    assert_eq!(rows.len(), corpus.total_verified);
    rows.pop();
    std::fs::write(&jsonl, format!("{}\n", rows.join("\n"))).unwrap();

    // Refresh file integrity metadata to isolate the semantic completeness check.
    let mut incomplete = corpus.clone();
    incomplete.dataset_sha256 = gl_acceptance::bundle::sha256_file(&jsonl).unwrap().0;
    gl_core::write_atomic_json(&dir.join("corpus/manifest.json"), &incomplete).unwrap();
    let mut bundle: gl_acceptance::bundle::BundleManifest =
        gl_core::read_verified_json(&dir.join("bundle_manifest.json")).unwrap();
    for file in &mut bundle.files {
        if file.relative_path.starts_with("corpus/") {
            let (hash, bytes) = gl_acceptance::bundle::sha256_file(&dir.join(&file.relative_path)).unwrap();
            file.sha256 = hash;
            file.bytes = bytes;
        }
    }
    gl_core::write_atomic_json(&dir.join("bundle_manifest.json"), &bundle).unwrap();
    let incomplete_report = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert_eq!(
        (report.corpus_records_replayed, incomplete_report.accepted),
        (corpus.total_verified, false),
        "every row must be checked and missing rows must fail"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
