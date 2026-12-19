use gl_core::*;
use gl_generator::*;
use gl_verifier::*;

#[test]
fn deterministic_seeded_generation_across_variants() {
    let cfg = GenerateConfig {
        seed: 20261212,
        block_rows: 3,
        block_cols: 3,
        variants: VariantSet::classic_only(),
        symmetry: SymmetryKind::Rotational180,
        target_difficulty: None,
        connectivity: ConnectivityPolicy::Orthogonal4,
        target_given_ratio: None,
        max_attempts: 2,
    };
    let g1 = generate_puzzle(&cfg).unwrap();
    let g2 = generate_puzzle(&cfg).unwrap();
    assert_eq!(g1.spec, g2.spec);
    assert_eq!(g1.solution, g2.solution);
    assert!(CertificateVerifier::verify_uniqueness(&g1.spec, &g1.uniqueness, 100_000).accepted);

    // Diagonal + Killer
    let dk = generate_puzzle(&GenerateConfig {
        seed: 99,
        block_rows: 3,
        block_cols: 3,
        variants: VariantSet {
            classic: true,
            diagonal: true,
            killer: true,
            ..VariantSet::default()
        },
        symmetry: SymmetryKind::None,
        target_difficulty: None,
        connectivity: ConnectivityPolicy::Orthogonal4,
        target_given_ratio: Some(0.25),
        max_attempts: 2,
    })
    .unwrap();
    assert!(CertificateVerifier::verify_uniqueness(&dk.spec, &dk.uniqueness, 100_000).accepted);

    // Jigsaw 6x6
    let jig = generate_puzzle(&GenerateConfig {
        seed: 77,
        block_rows: 2,
        block_cols: 3,
        variants: VariantSet {
            classic: false,
            jigsaw: true,
            ..VariantSet::default()
        },
        symmetry: SymmetryKind::None,
        target_difficulty: None,
        connectivity: ConnectivityPolicy::Orthogonal4,
        target_given_ratio: None,
        max_attempts: 2,
    })
    .unwrap();
    assert!(CertificateVerifier::verify_uniqueness(&jig.spec, &jig.uniqueness, 100_000).accepted);

    // Anti-Knight + Thermo
    let ak_th = generate_puzzle(&GenerateConfig {
        seed: 123,
        block_rows: 3,
        block_cols: 3,
        variants: VariantSet {
            classic: true,
            anti_knight: true,
            thermometer: true,
            ..VariantSet::default()
        },
        symmetry: SymmetryKind::Rotational180,
        target_difficulty: None,
        connectivity: ConnectivityPolicy::Orthogonal4,
        target_given_ratio: None,
        max_attempts: 2,
    })
    .unwrap();
    assert!(CertificateVerifier::verify_uniqueness(&ak_th.spec, &ak_th.uniqueness, 100_000).accepted);
}

#[test]
fn generate_mini_corpus_and_large_25x25() {
    let g25 = generate_puzzle(&GenerateConfig {
        seed: 555,
        block_rows: 5,
        block_cols: 5,
        variants: VariantSet::classic_only(),
        symmetry: SymmetryKind::Rotational180,
        target_difficulty: None,
        connectivity: ConnectivityPolicy::Orthogonal4,
        target_given_ratio: Some(0.68),
        max_attempts: 1,
    })
    .unwrap();
    assert_eq!(g25.spec.dims.size, 25);
    assert!(DirectChecker::check_solution(&g25.spec, &g25.solution).valid);

    let tmp = std::env::temp_dir().join("gl_mini_corpus_test");
    let slices = vec![
        CorpusSliceSpec {
            label: "classic_4x4".into(),
            count: 5,
            block_rows: 2,
            block_cols: 2,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "classic_9x9".into(),
            count: 5,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
    ];
    let manifest = generate_verified_corpus(1000, &slices, &tmp).unwrap();
    assert_eq!(manifest.total_requested, 10);
    assert_eq!(manifest.total_verified, 10);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn curated_holdouts_and_crosscheck_synthesis_validate() {
    let holdouts = curated_holdout_fixtures();
    assert!(holdouts.len() >= 10);
    for h in &holdouts {
        assert!(validate_puzzle_spec(&h.spec).valid, "invalid holdout {}", h.id);
    }

    for i in 0..32 {
        let (_label, spec) = synthesize_crosscheck_board(777, i);
        assert!(validate_puzzle_spec(&spec).valid);
    }

    let cal = calibrate_difficulty(&holdouts[0].spec);
    let summary = summarize_calibration(&[cal]);
    assert_eq!(summary.count, 1);
}

#[test]
fn zero_or_oversized_block_dimensions_are_rejected_without_panicking() {
    for (block_rows, block_cols) in [(0, 9), (9, 0), (0, 0), (100_000, 1), (9, 8), (usize::MAX, 2)] {
        let cfg = GenerateConfig {
            block_rows,
            block_cols,
            ..GenerateConfig::default()
        };
        let result = generate_puzzle(&cfg);
        assert!(
            result.is_err(),
            "expected {block_rows}x{block_cols} blocks to be rejected"
        );
    }
    let ok = GenerateConfig {
        block_rows: 2,
        block_cols: 2,
        ..GenerateConfig::default()
    };
    assert!(generate_puzzle(&ok).is_ok());
}
