use gl_acceptance::{runner, verifier};

#[test]
fn acceptance_pilot_and_five_semantic_negative_controls_pass() {
    let dir = std::env::temp_dir().join("gl_acceptance_pilot_test");
    let _ = std::fs::remove_dir_all(&dir);

    // Always exercise the actual 10,000-board contract; only the generator corpus is scaled.
    let man = runner::run_acceptance(&dir, 2026, 10_000, false).unwrap();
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
    assert_eq!(report.corpus_certificates_verified, report.corpus_records_replayed);
    assert_eq!(
        report.corpus_oracle_replayed + report.corpus_structural_only,
        report.corpus_records_replayed
    );
    assert!(report.corpus_oracle_replayed > 0, "pilot must independently replay at least one uniqueness proof");
    assert_eq!(report.corpus_replay_by_slice.values().map(|c| c.oracle_replayed).sum::<usize>(),
        report.corpus_oracle_replayed);
    assert_eq!(report.corpus_replay_by_slice.values().map(|c| c.structural_only).sum::<usize>(),
        report.corpus_structural_only);
    for (slice, coverage) in &report.corpus_replay_by_slice {
        assert_eq!(coverage.oracle_replayed + coverage.structural_only,
            report.corpus_diversity.by_slice[slice].records);
    }
    assert!(report
        .negative_controls
        .iter()
        .all(|nc| nc.rejected_as_expected));

    // The detached verifier must reconcile the actual curated fixture set,
    // disposition, and recorded replay result even with fresh integrity hashes.
    let name = "holdout_results.json";
    let original_holdouts: Vec<gl_acceptance::bundle::HoldoutArtifactItem> =
        gl_core::read_verified_json(&dir.join(name)).unwrap();
    assert_eq!(original_holdouts.len(), gl_generator::curated_holdout_fixtures().len());
    assert_eq!(report.holdouts_replayed, original_holdouts.len());
    assert_eq!(report.holdout_oracle_exhaustive + report.holdout_distinct_witnesses
        + report.holdout_structural_only + report.holdout_bounded_reports, report.holdouts_replayed);
    assert_eq!(report.holdout_distinct_witnesses, 2);
    assert_eq!(report.holdout_bounded_reports, 1);
    assert!(report.holdout_oracle_exhaustive > 0);
    let evidence = format!("holdout evidence: {} oracle exhausted, {} distinct witnesses, {} structural-only, {} bounded\n",
        report.holdout_oracle_exhaustive, report.holdout_distinct_witnesses,
        report.holdout_structural_only, report.holdout_bounded_reports);
    std::io::Write::write_all(&mut std::io::stderr(), evidence.as_bytes()).unwrap();
    for case in ["wrong_status", "missing_row", "duplicate_row", "wrong_id", "wrong_record", "wrong_evidence", "existence_only", "wrong_rollup"] {
        let mut rows = original_holdouts.clone();
        match case {
            "wrong_status" => rows[0].status = gl_core::SolveStatus::Multiple,
            "missing_row" => { rows.pop(); },
            "duplicate_row" => { rows.push(rows[0].clone()); },
            "wrong_id" => rows[0].id = "substituted_fixture".into(),
            "wrong_record" => rows[0].check_record.case_id = "other_fixture".into(),
            "wrong_evidence" => rows[0].check_record.evidence = gl_verifier::HoldoutEvidence::DistinctWitnesses,
            "existence_only" => {
                let unique = rows[0].certificates.iter().find_map(|c| match c {
                    gl_core::TypedCertificate::Uniqueness(u) => Some(u.clone()),
                    _ => None,
                }).unwrap();
                rows[0].certificates = vec![gl_core::TypedCertificate::Existence(
                    gl_core::ExistenceCertificate::new(rows[0].spec.content_hash(),
                        gl_core::SolverBackend::External, unique.solution, gl_core::SolveStats::default()))];
            },
            "wrong_rollup" => {},
            _ => unreachable!(),
        }
        gl_core::write_atomic_json(&dir.join(name), &rows).unwrap();
        let mut changed = man.clone();
        let entry = changed.files.iter_mut().find(|f| f.relative_path == name).unwrap();
        let (hash, bytes) = gl_acceptance::bundle::sha256_file(&dir.join(name)).unwrap();
        entry.sha256 = hash;
        entry.bytes = bytes;
        if case == "wrong_rollup" {
            let gate = changed.gates.iter_mut().find(|g| g.gate_id == "holdout_oracle_match").unwrap();
            gate.attempted -= 1;
            gate.completed -= 1;
            gate.passed -= 1;
        }
        gl_core::write_atomic_json(&dir.join("bundle_manifest.json"), &changed).unwrap();
        let altered = verifier::verify_evidence_bundle(&dir, false).unwrap();
        assert!(!altered.accepted, "rehash must not hide {case}");
        assert!(altered.errors.iter().any(|e| e.contains("holdout")), "{case}: {:?}", altered.errors);
    }
    gl_core::write_atomic_json(&dir.join(name), &original_holdouts).unwrap();
    gl_core::write_atomic_json(&dir.join("bundle_manifest.json"), &man).unwrap();

    let summary: gl_acceptance::bundle::CrossCheckSummary =
        gl_core::read_verified_json(&dir.join("crosscheck_summary.json")).unwrap();
    assert_eq!(summary.total_attempted, 10_002);
    assert_eq!(summary.total_completed, 10_002);
    assert_eq!(summary.agreed, 10_002);
    assert_eq!(summary.disagreed, 0);
    for name in ["classic_4x4", "classic_6x6", "classic_9x9", "diagonal_6x6",
        "anti_knight_6x6", "jigsaw_4x4", "killer_thermo_4x4"] {
        assert_eq!(summary.by_category.get(name), Some(&1250), "{name}");
    }
    for name in ["unsat_4x4", "arrow_4x4"] {
        assert_eq!(summary.by_category.get(name), Some(&625), "{name}");
    }
    assert_eq!(summary.by_category.len(), 9);
    assert_eq!(summary.large_and_cancellation_checks.len(), 2);

    // Every generator phase must occur in the independent deep sample.
    // The typed read above verified the envelope digest. Inspect the raw
    // payload here so the regression also compiles against the legacy schema.
    let envelope: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.join("crosscheck_summary.json")).unwrap()).unwrap();
    let sampling = &envelope["payload"];
    for name in ["classic_4x4", "classic_6x6", "classic_9x9", "diagonal_6x6",
        "anti_knight_6x6", "jigsaw_4x4", "killer_thermo_4x4"] {
        assert_eq!(sampling["deep_by_category"][name], 126, "deep sample {name}");
    }
    for name in ["unsat_4x4", "arrow_4x4"] {
        assert_eq!(sampling["deep_by_category"][name], 63, "deep sample {name}");
    }
    assert_eq!(sampling["oracle_attempted"], 882);
    let conclusive = sampling["oracle_conclusive"].as_u64().unwrap();
    let inconclusive = sampling["oracle_inconclusive"].as_u64().unwrap();
    assert_eq!(conclusive + inconclusive, 882);
    assert!(conclusive > 0);
    let cross_conclusive = sampling["independent_agreement"].as_u64().unwrap();
    let cross_inconclusive = sampling["inconclusive_boards"].as_u64().unwrap();
    assert_eq!(cross_conclusive + cross_inconclusive, 10_000);
    assert!(cross_conclusive > 0);

    // Rehash altered cross-check evidence. A declared successful gate must
    // not stand in for a missing completed board.
    let mut altered = summary.clone();
    altered.total_completed -= 1;
    rewrite_crosscheck_summary(&dir, &altered);
    let inconsistent = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert!(!inconsistent.accepted, "rehashing must not hide an incomplete cross-check");
    assert!(inconsistent.errors.iter().any(|err| err.contains("cross-check")));
    rewrite_crosscheck_summary(&dir, &summary);

    let mut altered = summary.clone();
    *altered.deep_by_category.get_mut("arrow_4x4").unwrap() -= 1;
    rewrite_crosscheck_summary(&dir, &altered);
    let missing_phase = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert!(!missing_phase.accepted);
    assert!(missing_phase.errors.iter().any(|e| e.contains("deep-sampling")));
    rewrite_crosscheck_summary(&dir, &summary);

    let mut altered = summary.clone();
    altered.independent_agreement += 1;
    rewrite_crosscheck_summary(&dir, &altered);
    let inflated = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert!(!inflated.accepted);
    assert!(inflated.errors.iter().any(|e| e.contains("independent")));
    rewrite_crosscheck_summary(&dir, &summary);

    // Use the actual stderr writer so hosted test harness output retains the
    // measured denominators on a successful run as well as a failed one.
    let evidence = format!("cross-check evidence: {cross_conclusive} independent, {cross_inconclusive} inconclusive, {conclusive} deep oracle decisive / 882 attempted\n");
    std::io::Write::write_all(&mut std::io::stderr(), evidence.as_bytes()).unwrap();

    // The full pilot denominator must correspond to actual independently checked
    // records rather than a sample. A missing record cannot receive acceptance.
    let corpus: gl_generator::corpus::CorpusManifest =
        gl_core::read_verified_json(&dir.join("corpus/manifest.json")).unwrap();
    let jsonl = dir.join("corpus/corpus.jsonl");
    let contents = std::fs::read_to_string(&jsonl).unwrap();
    let mut rows: Vec<serde_json::Value> = contents.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), corpus.total_verified);
    assert_eq!(report.corpus_profile, "pilot");
    assert_eq!(report.corpus_diversity, corpus.diversity.clone().unwrap());
    assert_eq!(report.corpus_diversity.total.records, corpus.total_verified);
    assert!(report.corpus_diversity.total.distinct_d4_symbols <= report.corpus_diversity.total.distinct_literal);
    assert_eq!(report.corpus_diversity.by_slice.values().map(|stats| stats.records).sum::<usize>(), corpus.total_verified);
    assert!(rows.iter().all(|row| row["record_version"] == 2
        && row["uniqueness_certificate"]["cert_hash"] == row["uniqueness_cert_hash"]));

    // Rehash claims without changing the genuine puzzle proof. The detached
    // verifier must identify the actual workload profile and request provenance.
    for case in ["wrong_seed", "wrong_retry_seed", "wrong_manifest_seed", "wrong_slice", "wrong_difficulty_rollup", "wrong_diversity_rollup",
        "missing_difficulty_score", "zero_difficulty_score", "excessive_tutor_steps", "short_profile"] {
        let mut altered_rows = rows.clone();
        let mut altered_corpus = corpus.clone();
        match case {
            "wrong_seed" => {
                let seed = altered_rows[0]["seed"].as_u64().unwrap();
                altered_rows[0]["seed"] = serde_json::json!(seed.wrapping_add(1));
            },
            "wrong_retry_seed" => {
                let seed = altered_corpus.base_seed ^ 0x9e3779b97f4a7c15u64;
                let existing = altered_rows[0]["seed"].as_u64().unwrap();
                let alternate = if existing == seed { seed.wrapping_add(0x517cc1b727220a95) } else { seed };
                altered_rows[0]["seed"] = serde_json::json!(alternate);
            },
            "wrong_manifest_seed" => altered_corpus.base_seed ^= 1,
            "wrong_slice" => {
                let old = altered_rows[0]["slice"].as_str().unwrap().to_string();
                let next = "classic_6x6";
                altered_rows[0]["slice"] = serde_json::json!(next);
                *altered_corpus.by_slice.get_mut(&old).unwrap() -= 1;
                *altered_corpus.by_slice.get_mut(next).unwrap() += 1;
            },
            "wrong_difficulty_rollup" => {
                *altered_corpus.by_difficulty.values_mut().next().unwrap() += 1;
            },
            "wrong_diversity_rollup" => altered_corpus.diversity.as_mut().unwrap().total.distinct_d4_symbols += 1,
            "missing_difficulty_score" => {
                altered_rows[0].as_object_mut().unwrap().remove("difficulty_score");
            },
            "zero_difficulty_score" => altered_rows[0]["difficulty_score"] = serde_json::json!(0),
            "excessive_tutor_steps" => altered_rows[0]["tutor_steps"] = serde_json::json!(601),
            "short_profile" => {
                let dropped = altered_rows.pop().unwrap();
                let slice = dropped["slice"].as_str().unwrap();
                let count = altered_corpus.by_slice.get_mut(slice).unwrap();
                *count -= 1;
                if *count == 0 { altered_corpus.by_slice.remove(slice); }
                let band = dropped["difficulty"].as_str().unwrap();
                let mut chars = band.chars();
                let key = chars.next().unwrap().to_uppercase().collect::<String>() + chars.as_str();
                let count = altered_corpus.by_difficulty.get_mut(&key).unwrap();
                *count -= 1;
                if *count == 0 { altered_corpus.by_difficulty.remove(&key); }
                altered_corpus.total_requested -= 1;
                altered_corpus.total_verified -= 1;
            },
            _ => unreachable!(),
        }
        rewrite_corpus_and_manifest(&dir, &altered_corpus, &altered_rows);
        if case == "short_profile" {
            let mut changed: gl_acceptance::bundle::BundleManifest =
                gl_core::read_verified_json(&dir.join("bundle_manifest.json")).unwrap();
            let gate = changed.gates.iter_mut().find(|g| g.gate_id == "seeded_verified_corpus").unwrap();
            gate.attempted -= 1;
            gate.completed -= 1;
            gate.passed -= 1;
            gl_core::write_atomic_json(&dir.join("bundle_manifest.json"), &changed).unwrap();
        }
        let result = verifier::verify_evidence_bundle(&dir, false);
        match (case, result) {
            ("missing_difficulty_score", Err(reason)) => {
                assert!(reason.contains("difficulty_score"), "{case}: {reason}");
            },
            (_, Ok(report)) => {
                assert!(!report.accepted, "rehashing must not hide corpus {case}");
                let expected = match case {
                    "wrong_seed" | "wrong_retry_seed" => "inconsistent seed",
                    "wrong_manifest_seed" => "schema/base seed",
                    "wrong_slice" => "planned slice",
                    "wrong_difficulty_rollup" => "difficulty counts",
                    "wrong_diversity_rollup" => "diversity counts",
                    "zero_difficulty_score" | "excessive_tutor_steps" => "difficulty metric bounds",
                    "short_profile" => "neither full",
                    _ => unreachable!(),
                };
                assert!(report.errors.iter().any(|e| e.contains(expected)),
                    "{case}: {:?}", report.errors);
            },
            (_, Err(reason)) => panic!("{case}: unexpected verifier error: {reason}"),
        }
        // Rewrite the original outer manifest first, then the corpus hashes.
        gl_core::write_atomic_json(&dir.join("bundle_manifest.json"), &man).unwrap();
        rewrite_corpus_and_manifest(&dir, &corpus, &rows);
    }

    // Recompute file hashes rather than rely on the outer integrity check.
    let mut forged = rows[0].clone();
    forged["uniqueness_cert_hash"] = serde_json::Value::String("wrong-proof-hash".into());
    let original = std::mem::replace(&mut rows[0], forged);
    rewrite_corpus_and_manifest(&dir, &corpus, &rows);
    let forged_report = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert!(!forged_report.accepted);
    assert!(forged_report.errors.iter().any(|err| err.contains("uniqueness certificate/version/witness binding mismatch")));
    assert_eq!(forged_report.corpus_certificates_verified + 1, report.corpus_certificates_verified);

    // A missing legacy proof must be rejected even when a hash is retained.
    rows[0] = original.clone();
    rows[0].as_object_mut().unwrap().remove("uniqueness_certificate");
    rewrite_corpus_and_manifest(&dir, &corpus, &rows);
    let missing_proof = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert!(!missing_proof.accepted);
    assert!(missing_proof.errors.iter().any(|err| err.contains("lacks a retained uniqueness certificate")));

    // Restore the proof, then remove the final valid row to isolate completeness.
    rows[0] = original;
    rows.pop();
    rewrite_corpus_and_manifest(&dir, &corpus, &rows);
    let incomplete_report = verifier::verify_evidence_bundle(&dir, false).unwrap();
    assert_eq!(
        (report.corpus_records_replayed, incomplete_report.accepted),
        (corpus.total_verified, false),
        "every row must be checked and missing rows must fail"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

fn rewrite_corpus_and_manifest(
    dir: &std::path::Path,
    corpus: &gl_generator::corpus::CorpusManifest,
    rows: &[serde_json::Value],
) {
    let jsonl = dir.join("corpus/corpus.jsonl");
    let content = rows.iter().map(|row| serde_json::to_string(row).unwrap()).collect::<Vec<_>>().join("\n");
    std::fs::write(&jsonl, format!("{content}\n")).unwrap();
    let mut revised = corpus.clone();
    revised.dataset_sha256 = gl_acceptance::bundle::sha256_file(&jsonl).unwrap().0;
    gl_core::write_atomic_json(&dir.join("corpus/manifest.json"), &revised).unwrap();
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
}

fn rewrite_crosscheck_summary(
    dir: &std::path::Path,
    summary: &gl_acceptance::bundle::CrossCheckSummary,
) {
    let name = "crosscheck_summary.json";
    gl_core::write_atomic_json(&dir.join(name), summary).unwrap();
    let mut bundle: gl_acceptance::bundle::BundleManifest =
        gl_core::read_verified_json(&dir.join("bundle_manifest.json")).unwrap();
    let entry = bundle.files.iter_mut().find(|f| f.relative_path == name).unwrap();
    let (hash, bytes) = gl_acceptance::bundle::sha256_file(&dir.join(name)).unwrap();
    entry.sha256 = hash;
    entry.bytes = bytes;
    gl_core::write_atomic_json(&dir.join("bundle_manifest.json"), &bundle).unwrap();
}
