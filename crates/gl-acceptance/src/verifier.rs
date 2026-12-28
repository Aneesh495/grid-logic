//! Independent evidence-bundle verifier and domain-specific semantic negative controls.

use crate::adversarial::AdversarialGateReport;
use crate::bundle::*;
use gl_core::{
    read_verified_json, write_atomic_json, CheckpointLabel, ExistenceCertificate, ProofCoverage,
    ProofTrace, PuzzleSpec, SolveStats, SolveStatus, SolverBackend, TraceCheckpoint,
    TypedCertificate, UniquenessCertificate, UnsatisfiabilityCertificate, SCHEMA_VERSION,
};
use gl_generator::corpus::{default_5000_corpus_plan, diverse_full_corpus_plan, CorpusDiversity, CorpusManifest, DiversityAccumulator, DIVERSE_FULL_MINIMUM};
use gl_generator::DifficultyBand;
use gl_generator::{curated_holdout_fixtures, FixtureExpectation};
use gl_verifier::{evaluate_holdout_case, CertificateVerifier, DirectChecker, HoldoutExpectedStatus, HoldoutEvidence};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Report emitted by [`verify_evidence_bundle`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleVerificationReport {
    pub accepted: bool,
    pub manifest_run_id: String,
    pub files_checked: usize,
    pub holdouts_replayed: usize,
    #[serde(default)]
    pub holdout_oracle_exhaustive: usize,
    #[serde(default)]
    pub holdout_distinct_witnesses: usize,
    #[serde(default)]
    pub holdout_structural_only: usize,
    #[serde(default)]
    pub holdout_bounded_reports: usize,
    pub corpus_records_replayed: usize,
    #[serde(default)]
    pub corpus_certificates_verified: usize,
    #[serde(default)]
    pub corpus_oracle_replayed: usize,
    #[serde(default)]
    pub corpus_structural_only: usize,
    #[serde(default)]
    pub corpus_replay_by_slice: BTreeMap<String, CorpusReplayCoverage>,
    #[serde(default)]
    pub corpus_profile: String,
    #[serde(default)]
    pub corpus_diversity: CorpusDiversity,
    pub negative_controls: Vec<NegativeControlOutcome>,
    pub errors: Vec<String>,
}

/// Actual detached-verifier evidence, never inferred from generator counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpusReplayCoverage {
    pub oracle_replayed: usize,
    pub structural_only: usize,
}

/// Outcome of a single semantic negative control mutation test.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeControlOutcome {
    pub control_id: String,
    pub description: String,
    pub rejected_as_expected: bool,
    pub verifier_reason: String,
}

// The current diverse-full release gate must preserve its achieved complete
// independent replay. Older legacy and pilot bundles retain their explicitly
// reported structural-only status; they are not interchangeable with this gate.
fn full_corpus_replay_failure(
    profile: &str,
    expected: usize,
    seen: usize,
    certificates: usize,
    oracle: usize,
    structural: usize,
) -> Option<String> {
    if profile == "diverse-full"
        && (seen != expected || certificates != expected || oracle != expected || structural != 0)
    {
        Some(format!(
            "diverse full corpus requires {expected} independent oracle replays; observed {oracle} oracle, {structural} structural-only, {certificates} certificates and {seen} rows"
        ))
    } else {
        None
    }
}

/// Strictly verifies an existing evidence bundle WITHOUT executing the generator workload,
/// plus runs 5 semantic negative controls where hashes are recomputed on tampered claims.
pub fn verify_evidence_bundle(
    bundle_dir: &Path,
    run_negative_controls: bool,
) -> Result<BundleVerificationReport, String> {
    let mut errors = Vec::new();
    let manifest: BundleManifest =
        read_verified_json(&bundle_dir.join("bundle_manifest.json")).map_err(|e| e.to_string())?;

    if manifest.schema_version != SCHEMA_VERSION {
        errors.push(format!("unsupported manifest schema {}", manifest.schema_version));
    }

    // 1. Verify every declared artifact file hash and size
    for f in &manifest.files {
        let full = bundle_dir.join(&f.relative_path);
        match sha256_file(&full) {
            Ok((actual_hash, actual_bytes)) => {
                if actual_hash != f.sha256 {
                    errors.push(format!(
                        "SHA-256 mismatch on {}: expected {}, got {actual_hash}",
                        f.relative_path, f.sha256
                    ));
                }
                if actual_bytes != f.bytes {
                    errors.push(format!(
                        "size mismatch on {}: expected {}, got {actual_bytes}",
                        f.relative_path, f.bytes
                    ));
                }
            }
            Err(e) => errors.push(e),
        }
    }

    // 2. Check gate rollups honestly report zero failures and complete denominators
    for g in &manifest.gates {
        if g.failed > 0 || g.status != "passed" || g.completed != g.attempted || g.passed != g.completed {
            errors.push(format!(
                "gate '{}' not cleanly passed (status={}, passed={}/{}, failed={})",
                g.gate_id, g.status, g.passed, g.attempted, g.failed
            ));
        }
    }


    // Corroborate observed cross-check denominators instead of trusting a green rollup.
    // This checks the retained aggregate evidence, not a fresh execution of all boards.
    let crosscheck: CrossCheckSummary =
        read_verified_json(&bundle_dir.join("crosscheck_summary.json"))
            .map_err(|e| e.to_string())?;
    let categories_total = crosscheck.by_category.values().try_fold(0usize, |sum, n| sum.checked_add(*n));
    let reported_completed = categories_total.and_then(|n| n.checked_add(crosscheck.large_and_cancellation_checks.len()));
    if reported_completed != Some(crosscheck.total_completed)
        || crosscheck.total_completed != crosscheck.total_attempted
        || crosscheck.agreed.checked_add(crosscheck.disagreed) != Some(crosscheck.total_completed)
        || crosscheck.disagreed != 0
        || crosscheck.unresolved_or_cancelled > crosscheck.total_completed
    {
        errors.push("cross-check completed/category/status denominators are inconsistent".into());
    }
    // The generator uses a fixed 16-index phase cycle; the deep sample
    // selects the first 16 positions of each 160-index block. Reconstruct
    // the expected aggregate without executing or trusting the solver.
    if let Some(n) = categories_total {
        let phases = ["classic_4x4", "classic_6x6", "classic_9x9", "diagonal_6x6",
            "anti_knight_6x6", "jigsaw_4x4", "killer_thermo_4x4", "unsat_4x4",
            "classic_4x4", "classic_6x6", "classic_9x9", "diagonal_6x6",
            "anti_knight_6x6", "jigsaw_4x4", "killer_thermo_4x4", "arrow_4x4"];
        let (mut expected, mut expected_deep) = (BTreeMap::new(), BTreeMap::new());
        for (phase, name) in phases.iter().enumerate() {
            let full = n / 16 + usize::from(n % 16 > phase);
            let deep = n / 160 + usize::from(n % 160 > phase);
            if full > 0 { *expected.entry(name.to_string()).or_insert(0usize) += full; }
            if deep > 0 { *expected_deep.entry(name.to_string()).or_insert(0usize) += deep; }
        }
        let oracle_expected = expected_deep.iter()
            .filter(|(name, _)| name.as_str() != "classic_9x9")
            .map(|(_, n)| *n).sum::<usize>();
        if crosscheck.by_category != expected
            || crosscheck.deep_by_category != expected_deep
            || crosscheck.oracle_attempted != oracle_expected
            || crosscheck.oracle_conclusive.checked_add(crosscheck.oracle_inconclusive) != Some(oracle_expected)
            || crosscheck.independent_agreement.checked_add(crosscheck.inconclusive_boards)
                .and_then(|x| x.checked_add(crosscheck.board_disagreements)) != Some(n)
            || crosscheck.board_disagreements != 0
            || crosscheck.inconclusive_boards.checked_add(1) != Some(crosscheck.unresolved_or_cancelled)
        {
            errors.push("cross-check independent, deep-sampling, or oracle denominators are inconsistent".into());
        }
    }
    let crosscheck_gates: Vec<_> = manifest.gates.iter()
        .filter(|gate| gate.gate_id == "crosscheck_10k_and_large_cancel").collect();
    if crosscheck_gates.len() != 1
        || crosscheck_gates[0].attempted != crosscheck.total_attempted
        || crosscheck_gates[0].completed != crosscheck.total_completed
        || crosscheck_gates[0].passed != crosscheck.agreed
        || crosscheck_gates[0].failed != crosscheck.disagreed
    {
        errors.push("cross-check summary differs from acceptance rollup".into());
    }
    let large = &crosscheck.large_and_cancellation_checks;
    if large.len() != 2
        || !large.iter().any(|row| row.label == "large_25x25_existence"
            && row.size == 25 && row.status == SolveStatus::Unique)
        || !large.iter().any(|row| row.label == "extended_36x36_cancellation"
            && row.size == 36 && row.status == SolveStatus::Cancelled)
        || crosscheck.unresolved_or_cancelled == 0
    {
        errors.push("cross-check large-grid/cancellation outcomes are missing or inconsistent".into());
    }

    // 3. Independently replay Holdout certificates and oracle verification
    let holdouts: Vec<HoldoutArtifactItem> =
        read_verified_json(&bundle_dir.join("holdout_results.json")).map_err(|e| e.to_string())?;
    let fixtures = curated_holdout_fixtures();
    let mut holdouts_replayed = 0usize;
    let mut holdout_oracle_exhaustive = 0usize;
    let mut holdout_distinct_witnesses = 0usize;
    let mut holdout_structural_only = 0usize;
    let mut holdout_bounded_reports = 0usize;
    if holdouts.len() != fixtures.len() {
        errors.push(format!("holdout fixture count {} != expected {}", holdouts.len(), fixtures.len()));
    }
    for (h, f) in holdouts.iter().zip(&fixtures) {
        if h.id != f.id || h.title != f.title || h.attribution != f.attribution
            || serde_json::to_value(&h.spec).ok() != serde_json::to_value(&f.spec).ok()
        {
            errors.push(format!("holdout fixture identity mismatch: expected {}, got {}", f.id, h.id));
            continue;
        }
        let expected = match f.expectation {
            FixtureExpectation::Unique => HoldoutExpectedStatus::Unique,
            FixtureExpectation::Multiple => HoldoutExpectedStatus::Multiple,
            FixtureExpectation::Unsat => HoldoutExpectedStatus::Unsat,
            FixtureExpectation::BudgetOrLarge => HoldoutExpectedStatus::UnsupportedOrBudget,
        };
        let checked = evaluate_holdout_case(&f.id, &f.spec, expected, h.status, &h.certificates, 150_000);
        if !checked.certificate_accepted || !checked.oracle_agreed {
            errors.push(format!("holdout '{}' rejected: {}", h.id, checked.detail));
            continue;
        }
        if checked != h.check_record {
            errors.push(format!("holdout '{}' recorded replay differs from independent verification", h.id));
            continue;
        }
        match checked.evidence {
            HoldoutEvidence::OracleExhaustive => holdout_oracle_exhaustive += 1,
            HoldoutEvidence::DistinctWitnesses => holdout_distinct_witnesses += 1,
            HoldoutEvidence::StructuralOnly => holdout_structural_only += 1,
            HoldoutEvidence::BoundedReport => holdout_bounded_reports += 1,
            _ => {
                errors.push(format!("holdout '{}' has unclassified evidence", h.id));
                continue;
            }
        }
        holdouts_replayed += 1;
    }
    let holdout_gates: Vec<_> = manifest.gates.iter()
        .filter(|gate| gate.gate_id == "holdout_oracle_match").collect();
    if holdout_gates.len() != 1 || holdout_gates[0].attempted != fixtures.len()
        || holdout_gates[0].completed != holdouts_replayed
        || holdout_gates[0].passed != holdouts_replayed
    {
        errors.push("holdout fixture denominator differs from acceptance rollup".into());
    }

    // 4. Independently replay Integrated Demo deductions and uniqueness certificate
    let demo: DemoArtifactBundle =
        read_verified_json(&bundle_dir.join("demo_bundle.json")).map_err(|e| e.to_string())?;
    if demo.deductions.len() < 2 {
        errors.push("demo bundle has fewer than 2 checked deductions".into());
    }
    for step in &demo.deductions {
        for e in &step.eliminations {
            match CertificateVerifier::verify_elimination_soundness(
                &demo.spec,
                e.cell,
                e.symbol,
                100_000,
            ) {
                Ok(true) => {}
                Ok(false) => errors.push(format!(
                    "demo deduction emitted unsound elimination ({}, {})",
                    e.cell, e.symbol
                )),
                Err(err) => errors.push(err),
            }
        }
    }
    for cert in &demo.certificates {
        let v = CertificateVerifier::verify(&demo.spec, cert, 150_000);
        if !v.accepted {
            errors.push(format!("demo certificate rejected: {}", v.reason));
        }
    }

    // 5. Independently verify the entire corpus denominator and every solution witness
    let corpus_manifest: CorpusManifest =
        read_verified_json(&bundle_dir.join("corpus/manifest.json")).map_err(|e| e.to_string())?;
    if corpus_manifest.total_verified != corpus_manifest.total_requested {
        errors.push(format!(
            "corpus incomplete: verified {} / {}",
            corpus_manifest.total_verified, corpus_manifest.total_requested
        ));
    }

    // Compare the workload against the actual acceptance profiles rather
    // than trusting self-consistent declared counts. This does not regenerate
    // puzzles or certify that the first successful retry was selected.
    let full_plan = default_5000_corpus_plan();
    let diverse_plan = diverse_full_corpus_plan();
    let full_count: usize = full_plan.iter().map(|slice| slice.count).sum();
    let diverse_count: usize = diverse_plan.iter().map(|slice| slice.count).sum();
    let pilot_count: usize = full_plan.iter().map(|slice| (slice.count / 100).max(1)).sum();
    let mut expected_rows = Vec::new();
    let corpus_profile = match corpus_manifest.total_requested {
        n if n == diverse_count => "diverse-full",
        n if n == full_count => "legacy-full",
        n if n == pilot_count => "pilot",
        _ => {
            errors.push(format!("corpus denominator {} matches neither full ({full_count}), diverse full ({diverse_count}), nor pilot ({pilot_count}) profile", corpus_manifest.total_requested));
            "unknown"
        }
    };
    if corpus_profile != "unknown" {
        let plan = if corpus_profile == "diverse-full" { &diverse_plan } else { &full_plan };
        for slice in plan {
            let count = if corpus_profile == "pilot" { (slice.count / 100).max(1) } else { slice.count };
            expected_rows.extend(std::iter::repeat(slice).take(count));
        }
    }
    if corpus_manifest.schema_version != SCHEMA_VERSION || corpus_manifest.base_seed != manifest.seed {
        errors.push("corpus schema/base seed differs from the acceptance manifest".into());
    }

    let corpus_file = fs::File::open(bundle_dir.join("corpus/corpus.jsonl"))
        .map_err(|e| format!("failed to open corpus.jsonl: {e}"))?;
    let reader = BufReader::new(corpus_file);
    let mut corpus_records_replayed = 0usize;
    let mut corpus_certificates_verified = 0usize;
    let mut corpus_oracle_replayed = 0usize;
    let mut corpus_structural_only = 0usize;
    let mut corpus_replay_by_slice = BTreeMap::<String, CorpusReplayCoverage>::new();
    let mut observed_slices = BTreeMap::<String, usize>::new();
    let mut observed_difficulties = BTreeMap::<String, usize>::new();
    let mut diversity = DiversityAccumulator::default();
    let (dataset_hash, _) = sha256_file(&bundle_dir.join("corpus/corpus.jsonl"))?;
    if dataset_hash != corpus_manifest.dataset_sha256 {
        errors.push("corpus dataset digest does not match its manifest".into());
    }

    #[derive(Deserialize)]
    struct CorpusRow {
        record_version: Option<u32>,
        index: usize,
        slice: String,
        seed: u64,
        difficulty: DifficultyBand,
        difficulty_score: u32,
        tutor_steps: usize,
        spec: PuzzleSpec,
        solution: Vec<u16>,
        uniqueness_cert_hash: Option<String>,
        uniqueness_certificate: Option<UniquenessCertificate>,
    }

    for (line_no, line_res) in reader.lines().enumerate() {
        let line = line_res.map_err(|e| e.to_string())?;
        let row: CorpusRow = serde_json::from_str(&line)
            .map_err(|e| format!("corpus.jsonl parse error at line {line_no}: {e}"))?;
        if row.index != line_no {
            errors.push(format!("corpus index {} is not expected index {line_no}", row.index));
        }
        *observed_slices.entry(row.slice.clone()).or_insert(0) += 1;
        *observed_difficulties.entry(format!("{:?}", row.difficulty)).or_insert(0) += 1;
        if row.difficulty_score < 10 || row.tutor_steps > 600 {
            errors.push(format!("corpus entry #{} has invalid difficulty metric bounds", row.index));
        }
        if let Some(expected) = expected_rows.get(line_no) {
            let requested_seed = manifest.seed ^ (line_no as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15);
            let seed_matches = (0..8u64).any(|salt| {
                row.seed == requested_seed.wrapping_add(salt.wrapping_mul(0x517cc1b727220a95))
            });
            let origin_matches = row.spec.origin.as_ref().is_some_and(|origin| {
                origin.source == "grid-logic-generator"
                    && origin.license.as_deref() == Some("MIT")
                    && origin.symmetry == Some(expected.symmetry)
                    && (1..=12u64).any(|attempt| {
                        origin.seed == Some(row.seed ^ attempt.wrapping_mul(0x9e3779b97f4a7c15))
                    })
            });
            let layout_matches = match &row.spec.dims.layout {
                gl_core::RegionLayout::Rectangular { block_rows, block_cols } => {
                    !expected.variants.jigsaw && *block_rows == expected.block_rows && *block_cols == expected.block_cols
                }
                gl_core::RegionLayout::Jigsaw { connectivity, .. } => {
                    expected.variants.jigsaw && *connectivity == gl_core::ConnectivityPolicy::Orthogonal4
                }
            };
            let expected_size = expected.block_rows * expected.block_cols;
            let expected_profile = if expected_size > 25 { gl_core::ProfileConfig::extended() }
                else { gl_core::ProfileConfig::standard() };
            if row.slice != expected.label || row.spec.dims.size != expected_size
                || row.spec.variants != expected.variants || !layout_matches
                || row.spec.profile != expected_profile
            {
                errors.push(format!("corpus entry #{} does not match planned slice {}", row.index, expected.label));
            }
            if !seed_matches || !origin_matches {
                errors.push(format!("corpus entry #{} has inconsistent seed or generated origin", row.index));
            }
        } else if !expected_rows.is_empty() {
            errors.push(format!("corpus entry #{} exceeds declared profile", row.index));
        }
        corpus_records_replayed += 1;
        let direct = DirectChecker::check_solution(&row.spec, &row.solution);
        if !direct.valid {
            errors.push(format!(
                "corpus entry #{} ({}) solution failed direct checker",
                row.index, row.slice
            ));
        }
        // A legacy hash-only row cannot establish that its proof was actually
        // retained, matched to this witness, or independently checked.
        let Some(cert) = row.uniqueness_certificate else {
            errors.push(format!("corpus entry #{} lacks a retained uniqueness certificate", row.index));
            continue;
        };
        if row.record_version != Some(2)
            || row.uniqueness_cert_hash.as_deref() != Some(cert.cert_hash.as_str())
            || row.solution != cert.solution
        {
            errors.push(format!(
                "corpus entry #{} uniqueness certificate/version/witness binding mismatch",
                row.index
            ));
            continue;
        }
        let verdict = CertificateVerifier::verify_uniqueness(&row.spec, &cert, 100_000);
        if !verdict.accepted {
            errors.push(format!(
                "corpus entry #{} uniqueness certificate rejected: {}",
                row.index, verdict.reason
            ));
        } else {
            corpus_certificates_verified += 1;
            diversity.observe(&row.slice, &row.spec, &cert.cert_hash);
            let coverage = corpus_replay_by_slice.entry(row.slice.clone()).or_default();
            if verdict.checked_oracle_replay {
                corpus_oracle_replayed += 1;
                coverage.oracle_replayed += 1;
            } else {
                corpus_structural_only += 1;
                coverage.structural_only += 1;
            }
        }
    }
    if let Some(error) = full_corpus_replay_failure(
        corpus_profile, diverse_count, corpus_records_replayed, corpus_certificates_verified,
        corpus_oracle_replayed, corpus_structural_only,
    ) {
        errors.push(error);
    }
    if corpus_certificates_verified != corpus_records_replayed {
        errors.push("corpus retained uniqueness certificate denominator differs from row count".into());
    }
    if corpus_records_replayed != corpus_manifest.total_verified {
        errors.push(format!(
            "corpus record count {} differs from verified denominator {}",
            corpus_records_replayed, corpus_manifest.total_verified
        ));
    }
    if observed_slices != corpus_manifest.by_slice {
        errors.push("corpus slice counts differ from manifest".into());
    }
    if observed_difficulties != corpus_manifest.by_difficulty {
        errors.push("corpus difficulty counts differ from manifest".into());
    }
    let corpus_diversity = diversity.report();
    if let Some(declared) = &corpus_manifest.diversity {
        if declared != &corpus_diversity {
            errors.push("corpus diversity counts differ from replayed records".into());
        }
    }
    if corpus_profile == "diverse-full" && (corpus_manifest.diversity.is_none()
        || corpus_diversity.total.distinct_d4_symbols < DIVERSE_FULL_MINIMUM) {
        errors.push(format!("diverse full corpus requires {DIVERSE_FULL_MINIMUM} distinct D4/symbol classes; observed {}", corpus_diversity.total.distinct_d4_symbols));
    }
    let corpus_gates: Vec<_> = manifest.gates.iter()
        .filter(|gate| gate.gate_id == "seeded_verified_corpus")
        .collect();
    if corpus_gates.len() != 1 || corpus_gates[0].attempted != corpus_manifest.total_requested
        || corpus_gates[0].completed != corpus_records_replayed
        || corpus_gates[0].passed != corpus_records_replayed
    {
        errors.push("corpus denominator differs from acceptance rollup".into());
    }

    // 5b. Verify adversarial boundary & certificate report completeness
    let adv_report: AdversarialGateReport =
        read_verified_json(&bundle_dir.join("adversarial_report.json")).map_err(|e| e.to_string())?;
    if adv_report.attempted == 0 || adv_report.failed > 0 || adv_report.passed != adv_report.attempted {
        errors.push(format!(
            "adversarial_report incomplete or failed: {}/{} passed ({} failed)",
            adv_report.passed, adv_report.attempted, adv_report.failed
        ));
    }

    // 6. Execute 5 semantic negative controls if requested
    let negative_controls = if run_negative_controls && errors.is_empty() {
        execute_semantic_negative_controls(bundle_dir, &demo, &holdouts)?
    } else {
        Vec::new()
    };

    for nc in &negative_controls {
        if !nc.rejected_as_expected {
            errors.push(format!(
                "negative control '{}' failed to reject tampered bundle",
                nc.control_id
            ));
        }
    }

    Ok(BundleVerificationReport {
        accepted: errors.is_empty(),
        manifest_run_id: manifest.run_id,
        files_checked: manifest.files.len(),
        holdouts_replayed,
        holdout_oracle_exhaustive,
        holdout_distinct_witnesses,
        holdout_structural_only,
        holdout_bounded_reports,
        corpus_records_replayed,
        corpus_certificates_verified,
        corpus_oracle_replayed,
        corpus_structural_only,
        corpus_replay_by_slice,
        corpus_profile: corpus_profile.into(),
        corpus_diversity,
        negative_controls,
        errors,
    })
}

fn execute_semantic_negative_controls(
    bundle_dir: &Path,
    demo: &DemoArtifactBundle,
    holdouts: &[HoldoutArtifactItem],
) -> Result<Vec<NegativeControlOutcome>, String> {
    let mut outcomes = Vec::new();
    let stage_root = bundle_dir.join("_neg_control_stage");
    let _ = fs::remove_dir_all(&stage_root);
    fs::create_dir_all(&stage_root).map_err(|e| e.to_string())?;

    // Helper to clone core bundle files into a temp stage and re-hash bundle_manifest.json
    let clone_bundle_with_rehash = |sub: &Path,
                                    mut_holdouts: Option<&Vec<HoldoutArtifactItem>>,
                                    mut_demo: Option<&DemoArtifactBundle>,
                                    mut_manifest_fn: Option<&dyn Fn(&mut BundleManifest)>|
     -> Result<(), String> {
        fs::create_dir_all(sub.join("corpus")).map_err(|e| e.to_string())?;
        for rel in [
            "variant_exhaustive_report.json",
            "crosscheck_summary.json",
            "holdout_results.json",
            "demo_bundle.json",
            "ocr_check.json",
            "perf_metrics.json",
            "adversarial_report.json",
            "corpus/manifest.json",
            "corpus/corpus.jsonl",
        ] {
            fs::copy(bundle_dir.join(rel), sub.join(rel)).map_err(|e| e.to_string())?;
        }
        if let Some(h) = mut_holdouts {
            write_atomic_json(&sub.join("holdout_results.json"), h).map_err(|e| e.to_string())?;
        }
        if let Some(d) = mut_demo {
            write_atomic_json(&sub.join("demo_bundle.json"), d).map_err(|e| e.to_string())?;
        }
        let mut man: BundleManifest =
            read_verified_json(&bundle_dir.join("bundle_manifest.json"))
                .map_err(|e| e.to_string())?;
        man.files = build_file_entries(
            sub,
            &[
                "variant_exhaustive_report.json",
                "crosscheck_summary.json",
                "holdout_results.json",
                "corpus/manifest.json",
                "corpus/corpus.jsonl",
                "demo_bundle.json",
                "ocr_check.json",
                "perf_metrics.json",
                "adversarial_report.json",
            ],
        )?;
        if let Some(f) = mut_manifest_fn {
            f(&mut man);
        }
        write_atomic_json(&sub.join("bundle_manifest.json"), &man).map_err(|e| e.to_string())?;
        Ok(())
    };

    // NC-1: Mutate solution assignment in demo certificate and recompute cert_hash + manifest SHA-256
    {
        let sub = stage_root.join("nc1_mutated_solution");
        let mut bad_demo = demo.clone();
        let sol = bad_demo
            .certificates
            .iter()
            .find_map(|c| match c {
                TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
                _ => None,
            })
            .unwrap();
        let mut bad_sol = sol;
        bad_sol.swap(0, 1);
        bad_demo.certificates = vec![TypedCertificate::Existence(ExistenceCertificate::new(
            bad_demo.spec.content_hash(),
            SolverBackend::External,
            bad_sol,
            SolveStats::default(),
        ))];
        clone_bundle_with_rehash(&sub, None, Some(&bad_demo), None)?;
        let rep = verify_evidence_bundle(&sub, false)?;
        outcomes.push(NegativeControlOutcome {
            control_id: "NC-1-mutated-solution".into(),
            description: "Mutate solution witness with recomputed cert_hash and manifest SHA-256".into(),
            rejected_as_expected: !rep.accepted,
            verifier_reason: rep.errors.join("; "),
        });
    }

    // NC-2: Replace ambiguous multi-solution holdout with forged UniquenessCertificate (missed alternative)
    {
        let sub = stage_root.join("nc2_missed_alternative");
        let mut bad_holdouts = holdouts.to_vec();
        let multi_item = bad_holdouts
            .iter_mut()
            .find(|h| h.id == "multi_9x9_16clue")
            .expect("multi_9x9_16clue holdout present");
        let w1 = multi_item
            .certificates
            .iter()
            .find_map(|c| match c {
                TypedCertificate::Count(cc) => cc.witnesses.first().cloned(),
                _ => None,
            })
            .unwrap();
        let mut forged_trace = ProofTrace {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: multi_item.spec.content_hash(),
            backend: SolverBackend::External,
            blocked_solutions: vec![w1.clone()],
            checkpoints: vec![TraceCheckpoint {
                step_id: 1,
                depth: 0,
                label: CheckpointLabel::BranchExhausted,
                cell: None,
                value: None,
                detail: "forged uniqueness".into(),
                state_digest: "0000".into(),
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
        let mut forged_u = UniquenessCertificate {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: multi_item.spec.content_hash(),
            backend: SolverBackend::External,
            solution: w1,
            blocked_search_trace: forged_trace,
            stats: SolveStats::default(),
            cert_hash: String::new(),
        };
        forged_u.cert_hash = forged_u.compute_hash();
        multi_item.status = SolveStatus::Unique;
        multi_item.certificates = vec![TypedCertificate::Uniqueness(forged_u)];
        clone_bundle_with_rehash(&sub, Some(&bad_holdouts), None, None)?;
        let rep = verify_evidence_bundle(&sub, false)?;
        outcomes.push(NegativeControlOutcome {
            control_id: "NC-2-missed-alternative".into(),
            description: "Claim uniqueness on ambiguous puzzle with recomputed trace/cert/manifest hashes".into(),
            rejected_as_expected: !rep.accepted,
            verifier_reason: rep.errors.join("; "),
        });
    }

    // NC-3: Forge UnsatisfiabilityCertificate on solvable puzzle with valid hashes
    {
        let sub = stage_root.join("nc3_forged_unsat");
        let mut bad_holdouts = holdouts.to_vec();
        let solvable = bad_holdouts
            .iter_mut()
            .find(|h| h.id == "combo_4x4_unique")
            .expect("combo_4x4_unique holdout present");
        let mut forged_trace = ProofTrace {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: solvable.spec.content_hash(),
            backend: SolverBackend::External,
            blocked_solutions: Vec::new(),
            checkpoints: vec![TraceCheckpoint {
                step_id: 1,
                depth: 0,
                label: CheckpointLabel::BranchExhausted,
                cell: None,
                value: None,
                detail: "forged unsat".into(),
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
        let mut forged_unsat = UnsatisfiabilityCertificate {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: solvable.spec.content_hash(),
            backend: SolverBackend::External,
            unsat_trace: forged_trace,
            stats: SolveStats::default(),
            cert_hash: String::new(),
        };
        forged_unsat.cert_hash = forged_unsat.compute_hash();
        solvable.status = SolveStatus::Unsat;
        solvable.certificates = vec![TypedCertificate::Unsat(forged_unsat)];
        clone_bundle_with_rehash(&sub, Some(&bad_holdouts), None, None)?;
        let rep = verify_evidence_bundle(&sub, false)?;
        outcomes.push(NegativeControlOutcome {
            control_id: "NC-3-forged-unsat".into(),
            description: "Forge UNSAT certificate on solvable multi-variant puzzle with valid hashes".into(),
            rejected_as_expected: !rep.accepted,
            verifier_reason: rep.errors.join("; "),
        });
    }

    // NC-4: Inject a false candidate elimination into checked demo deductions
    {
        let sub = stage_root.join("nc4_false_elimination");
        let mut bad_demo = demo.clone();
        let true_sol = bad_demo
            .certificates
            .iter()
            .find_map(|c| match c {
                TypedCertificate::Uniqueness(u) => Some(u.solution.clone()),
                _ => None,
            })
            .unwrap();
        let target_cell = bad_demo
            .spec
            .givens
            .iter()
            .position(|&v| v == 0)
            .unwrap();
        bad_demo.deductions[0].eliminations.push(gl_tutor::CandidateElimination {
            cell: target_cell,
            symbol: true_sol[target_cell],
        });
        clone_bundle_with_rehash(&sub, None, Some(&bad_demo), None)?;
        let rep = verify_evidence_bundle(&sub, false)?;
        outcomes.push(NegativeControlOutcome {
            control_id: "NC-4-false-elimination".into(),
            description: "Inject unsound elimination of true solution symbol into deduction log".into(),
            rejected_as_expected: !rep.accepted,
            verifier_reason: rep.errors.join("; "),
        });
    }

    // NC-5: Alter gate rollup to hide failure / incomplete work while keeping manifest hashes valid
    {
        let sub = stage_root.join("nc5_rollup_omission");
        clone_bundle_with_rehash(
            &sub,
            None,
            None,
            Some(&|man: &mut BundleManifest| {
                man.gates[0].failed = 1;
            }),
        )?;
        let rep = verify_evidence_bundle(&sub, false)?;
        outcomes.push(NegativeControlOutcome {
            control_id: "NC-5-rollup-failure".into(),
            description: "Record gate failure in rollup and verify bundle verifier rejects even with valid hashes".into(),
            rejected_as_expected: !rep.accepted,
            verifier_reason: rep.errors.join("; "),
        });
    }

    let _ = fs::remove_dir_all(&stage_root);
    Ok(outcomes)
}

#[cfg(test)]
mod corpus_replay_gate_tests {
    use super::*;

    #[test]
    fn full_release_requires_every_independent_replay() {
        let expected: usize = diverse_full_corpus_plan().iter().map(|s| s.count).sum();
        assert_eq!(expected, 5415);
        assert!(full_corpus_replay_failure("diverse-full", expected, expected, expected, expected, 0).is_none());

        // Previously accepted milestone: 5,273 exhaustive and 142 structural-only.
        for (seen, certificates, oracle, structural) in [
            (5415, 5415, 5273, 142),
            (5415, 5415, 5414, 1),
            (5414, 5414, 5414, 0),
            (5415, 5414, 5415, 0),
            (5415, 5415, 5415, 1),
            (5416, 5416, 5416, 0),
        ] {
            let error = full_corpus_replay_failure(
                "diverse-full", expected, seen, certificates, oracle, structural
            ).expect("regressed full evidence must be rejected");
            assert!(error.contains("requires 5415 independent oracle replays"));
        }
        // Historical profiles remain readable with explicit evidence categories.
        assert!(full_corpus_replay_failure("legacy-full", expected, 5015, 5015, 5000, 15).is_none());
        assert!(full_corpus_replay_failure("pilot", expected, 50, 50, 49, 1).is_none());
    }
}
