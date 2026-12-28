use gl_core::{
    apply_d4_transform, canonical_band_stack_key, canonical_puzzle_digest, D4Transform,
    GridDims, KillerCage, PuzzleOrigin, PuzzleSpec, RegionLayout, ConnectivityPolicy, VariantSet, CanonicalDeduplicator,
};

#[test]
fn canonical_puzzle_identity_is_independent_of_generator_provenance() {
    let mut first = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    first.givens[0] = 1;
    first.givens[6] = 2;
    first.origin = Some(PuzzleOrigin {
        source: "grid-logic-generator".into(),
        seed: Some(42),
        ..Default::default()
    });
    first.ensure_id();
    let mut second = first.clone();
    second.origin.as_mut().unwrap().seed = Some(43);
    second.id = None;
    second.ensure_id();

    // Proof identity remains tied to exact provenance; mathematical identity does not.
    assert_ne!(first.content_hash(), second.content_hash());
    assert_eq!(canonical_puzzle_digest(&first), canonical_puzzle_digest(&second));
    assert_eq!(canonical_band_stack_key(&first), canonical_band_stack_key(&second));

    second.givens[15] = 3;
    assert_ne!(canonical_puzzle_digest(&first), canonical_puzzle_digest(&second));
}

#[test]
fn canonical_tie_break_accounts_for_arithmetic_geometry_not_only_givens() {
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    spec.variants.killer = true;
    let solution = [1,2,3,4, 3,4,1,2, 2,1,4,3, 4,3,2,1];
    spec.killer_cages = solution.iter().enumerate().map(|(i, &value)| KillerCage {
        id: format!("cage_{i}"),
        cells: vec![i],
        target: value,
        distinct: true,
    }).collect();
    for turn in D4Transform::ALL {
        let rotated = apply_d4_transform(&spec, turn);
        assert_eq!(canonical_puzzle_digest(&spec), canonical_puzzle_digest(&rotated));
        assert_eq!(canonical_band_stack_key(&spec), canonical_band_stack_key(&rotated));
    }
    let rotated = apply_d4_transform(&spec, D4Transform::Rotate90);
    let mut relabeled = rotated.clone();
    relabeled.killer_cages.reverse();
    for (i, cage) in relabeled.killer_cages.iter_mut().enumerate() { cage.id = format!("label_{i}"); }
    assert_ne!(relabeled.content_hash(), rotated.content_hash());
    assert_eq!(canonical_puzzle_digest(&spec), canonical_puzzle_digest(&relabeled));

    let mut changed = rotated;
    changed.killer_cages[0].target += 1;
    assert_ne!(canonical_puzzle_digest(&spec), canonical_puzzle_digest(&changed));
}

#[test]
fn jigsaw_region_labels_are_not_distinct_mathematical_partitions() {
    let mut spec = PuzzleSpec::new_classic(GridDims { size: 4,
        layout: RegionLayout::Jigsaw {
            regions: vec![0,0,1,1, 0,0,1,1, 2,2,3,3, 2,2,3,3],
            connectivity: ConnectivityPolicy::Orthogonal4
        }
    });
    spec.variants = VariantSet { classic: false, jigsaw: true, ..VariantSet::default() };
    spec.givens[0] = 1;
    spec.givens[6] = 2;
    let mut renamed = spec.clone();
    if let RegionLayout::Jigsaw { regions, .. } = &mut renamed.dims.layout {
        for region in regions { *region = (*region + 2) % 4; }
    }
    assert_ne!(spec.content_hash(), renamed.content_hash());
    assert_eq!(canonical_puzzle_digest(&spec), canonical_puzzle_digest(&renamed));
    let mut index = CanonicalDeduplicator::new();
    assert!(index.insert_if_novel(&spec));
    assert!(!index.insert_if_novel(&renamed));
}
