use gl_core::*;

#[test]
fn rectangular_block_layouts_and_region_mapping() {
    let dims_6 = GridDims::rectangular(2, 3);
    assert_eq!(dims_6.size, 6);
    assert_eq!(dims_6.cell_count(), 36);
    assert_eq!(dims_6.region_of(0, 0), Some(0));
    assert_eq!(dims_6.region_of(1, 2), Some(0));
    assert_eq!(dims_6.region_of(0, 3), Some(1));
    assert_eq!(dims_6.region_of(2, 0), Some(2));
    assert_eq!(dims_6.region_of(5, 5), Some(5));

    let dims_25 = GridDims::rectangular(5, 5);
    let mut spec = PuzzleSpec::new_classic(dims_25);
    spec.ensure_id();
    assert!(validate_puzzle_spec(&spec).valid);
}

#[test]
fn higher_size_profile_enforced() {
    let dims_36 = GridDims::rectangular(6, 6);
    let spec_std = PuzzleSpec::new_classic(dims_36.clone());
    let rep_std = validate_puzzle_spec(&spec_std);
    assert!(!rep_std.valid);
    assert!(rep_std
        .diagnostics
        .iter()
        .any(|d| d.code == ValidationCode::ProfileLimitExceeded));

    let mut spec_ext = PuzzleSpec::new_classic(dims_36);
    spec_ext.profile = ProfileConfig::extended();
    let rep_ext = validate_puzzle_spec(&spec_ext);
    assert!(rep_ext.valid);
}

#[test]
fn static_validator_rejects_invalid_variants_and_constraints() {
    // 1. Disconnected jigsaw under Orthogonal4
    let mut regions = vec![
        0, 0, 0, 1,
        0, 1, 1, 1,
        2, 2, 2, 3,
        2, 3, 3, 3,
    ];
    // Swap two cells to disconnect region 0 and 3
    regions.swap(2, 14);
    let mut spec = PuzzleSpec::new_classic(GridDims {
        size: 4,
        layout: RegionLayout::jigsaw(regions.clone(), ConnectivityPolicy::Orthogonal4),
    });
    spec.variants.classic = false;
    spec.variants.jigsaw = true;
    let rep = validate_puzzle_spec(&spec);
    assert!(!rep.valid);
    assert!(rep
        .diagnostics
        .iter()
        .any(|d| d.code == ValidationCode::JigsawDisconnected));

    // Same regions allowed under Unconstrained policy
    spec.dims.layout = RegionLayout::jigsaw(regions, ConnectivityPolicy::Unconstrained);
    assert!(validate_puzzle_spec(&spec).valid);

    // 2. Killer impossible sum
    let mut kspec = PuzzleSpec::new_classic(GridDims::classic_9x9());
    kspec.variants.killer = true;
    kspec.killer_cages.push(KillerCage {
        id: "K1".into(),
        cells: vec![0, 1],
        target: 20, // max distinct 2-cell in 9x9 is 8+9=17
        distinct: true,
    });
    let krep = validate_puzzle_spec(&kspec);
    assert!(!krep.valid);
    assert!(krep
        .diagnostics
        .iter()
        .any(|d| d.code == ValidationCode::KillerImpossibleSum));

    // 3. Thermometer longer than grid size
    let mut tspec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    tspec.variants.thermometer = true;
    tspec.thermometers.push(Thermometer {
        id: "T1".into(),
        cells: vec![0, 1, 2, 3, 7],
    });
    let trep = validate_puzzle_spec(&tspec);
    assert!(!trep.valid);
    assert!(trep
        .diagnostics
        .iter()
        .any(|d| d.code == ValidationCode::ThermometerExceedsAlphabet));

    // 4. Incompatible classic + jigsaw flag
    let mut cspec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    cspec.variants.jigsaw = true;
    let crep = validate_puzzle_spec(&cspec);
    assert!(!crep.valid);
    assert!(crep
        .diagnostics
        .iter()
        .any(|d| d.code == ValidationCode::IncompatibleVariantCombination));
}

#[test]
fn candidate_bitset_supports_up_to_64_and_over_64() {
    let mut cs36 = CandidateSet::full(36);
    assert_eq!(cs36.len(), 36);
    assert!(cs36.contains(1));
    assert!(cs36.contains(36));
    assert!(!cs36.contains(37));
    cs36.remove(18);
    assert_eq!(cs36.len(), 35);
    assert!(!cs36.contains(18));

    let mut cs100 = CandidateSet::full(100);
    assert_eq!(cs100.len(), 100);
    assert!(cs100.contains(65));
    assert!(cs100.contains(100));
    cs100.remove(77);
    assert_eq!(cs100.len(), 99);
    assert_eq!(cs100.last(), Some(100));
}

#[test]
fn sdk_roundtrip_and_atomic_envelope() {
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 3));
    spec.variants.diagonal = true;
    spec.variants.anti_knight = true;
    spec.variants.killer = true;
    spec.givens[0] = 1;
    spec.givens[7] = 6;
    spec.killer_cages.push(KillerCage {
        id: "C1".into(),
        cells: vec![0, 1],
        target: 4,
        distinct: true,
    });
    spec.ensure_id();
    assert!(validate_puzzle_spec(&spec).valid);

    let sdk = format_sdk_document(&spec);
    let parsed = parse_sdk_document(&sdk).unwrap();
    assert_eq!(parsed.dims, spec.dims);
    assert_eq!(parsed.variants, spec.variants);
    assert_eq!(parsed.givens, spec.givens);
    assert_eq!(parsed.killer_cages, spec.killer_cages);

    let tmp_dir = std::env::temp_dir().join("grid_logic_core_test");
    let path = tmp_dir.join("spec.json");
    write_atomic_json(&path, &spec).unwrap();
    let loaded: PuzzleSpec = read_verified_json(&path).unwrap();
    assert_eq!(loaded, spec);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn canonicalization_preserves_equivalence() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let p1 = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();
    let p2 = apply_d4_transform(&p1, D4Transform::Rotate90);
    assert_eq!(canonical_puzzle_digest(&p1), canonical_puzzle_digest(&p2));
}

#[test]
fn hodoku_codecs_cost_model_and_rule_audit() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let p1 = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();
    let ss = format_simple_sudoku(&p1);
    let p2 = parse_simple_sudoku(&ss, GridDims::classic_9x9()).unwrap();
    assert_eq!(p1.givens, p2.givens);

    let diff = diff_puzzle_specs(&p1, &p2);
    assert!(diff.identical);

    let cost = estimate_formulation_cost(&p1);
    assert!(cost.estimated_dlx_columns >= 324);
    assert!(cost.estimated_sat_vars >= 729);

    let graph = RuleGraph::from_spec(&p1);
    let audit = audit_rule_graph(&graph);
    assert!(audit.valid);
    assert_eq!(audit.min_houses_per_cell, 3);

    let svg = render_puzzle_svg(&p1, &SvgRenderOptions::default());
    assert!(svg.starts_with("<svg "));
    assert!(svg.contains("</svg>"));
}

#[test]
fn candidate_set_algebra_across_alphabet_boundaries() {
    use std::collections::BTreeSet;
    for a in [1usize, 63, 64, 65, 100, 128, 129, 256] {
        for b in [1usize, 63, 64, 65, 100, 128, 129, 256] {
            let left: BTreeSet<u16> = (1..=a as u16).filter(|x| x % 3 != 0).collect();
            let right: BTreeSet<u16> = (1..=b as u16).filter(|x| x % 5 != 0).collect();
            let mut x = CandidateSet::empty(a);
            let mut y = CandidateSet::empty(b);
            for &v in &left { x.insert(v); }
            for &v in &right { y.insert(v); }
            let mut intersection = x.clone();
            let expected: Vec<_> = left.intersection(&right).copied().collect();
            assert_eq!(intersection.intersect_with(&y), expected.len() != left.len());
            assert_eq!(intersection.to_vec(), expected, "intersection {a}/{b}");
            let mut union = x.clone();
            let expected: Vec<_> = left.union(&right).copied().filter(|v| *v as usize <= a).collect();
            assert_eq!(union.union_with(&y), expected.len() != left.len());
            assert_eq!(union.to_vec(), expected, "union {a}/{b}");
            assert_eq!(union.len(), expected.len());
            let mut difference = x.clone();
            let expected: Vec<_> = left.difference(&right).copied().collect();
            assert_eq!(difference.remove_all(&y), expected.len() != left.len());
            assert_eq!(difference.to_vec(), expected, "difference {a}/{b}");
            assert_eq!(x.is_subset_of(&y), left.is_subset(&right), "subset {a}/{b}");
            assert_eq!(x.intersects(&y), !left.is_disjoint(&right));
        }
    }
    assert!(!CandidateSet::singleton(129, 129).is_subset_of(&CandidateSet::full(64)));
}

#[test]
fn coordinate_labels_and_index_roundtrips_preserve_mathematical_values() {
    for n in 1..=32 {
        for i in 0..n*n {
            let coord = CellCoord::from_index(i, n).unwrap();
            assert_eq!(coord.to_index(n), Some(i));
        }
        assert_eq!(CellCoord::from_index(n*n, n), None);
    }
    assert_eq!(CellCoord::from_index(0, 0), None);
    let coord = CellCoord::new(u16::MAX, u16::MAX);
    assert_eq!(coord.label_1based(), "R65536C65536");
    if usize::BITS >= 64 {
        let width = usize::from(u16::MAX) + 2;
        let valid = coord.to_index(width).unwrap();
        assert_eq!(CellCoord::from_index(valid, width), Some(coord));
        assert_eq!(CellCoord::from_index(width - 1, width), None);
        assert_eq!(CellCoord::from_index((width - 1)*width, width), None);
    }
}


#[test]
fn selected_peer_color_demand_matches_direct_small_assignment_oracle() {
    let spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    let graph = RuleGraph::from_spec(&spec);
    for mask in 0usize..32 {
        let selected: Vec<usize> = [0, 1, 2, 5, 10].into_iter().enumerate()
            .filter_map(|(i, cell)| if mask & (1 << i) != 0 { Some(cell) } else { None }).collect();
        let r = graph.selected_peer_color_demand(&selected).unwrap();
        let mut optimum = selected.len();
        for word in 0usize..5usize.pow(selected.len() as u32) {
            let colors: Vec<usize> = (0..selected.len()).map(|i| word / 5usize.pow(i as u32) % 5).collect();
            let valid = selected.iter().enumerate().all(|(i, &u)| selected.iter().enumerate().all(|(j, &v)|
                !graph.cell_membership[u].all_inequality_peers.contains(&v) || colors[i] != colors[j]));
            if valid { optimum = optimum.min(colors.iter().collect::<std::collections::BTreeSet<_>>().len()); }
        }
        assert_eq!(r.minimum_symbols, optimum);
        assert!(r.clique_lower_bound <= r.minimum_symbols);
        let mut flattened: Vec<usize> = r.groups.iter().flatten().copied().collect();
        flattened.sort_unstable();
        assert_eq!(flattened, selected);
        assert!(r.groups.iter().all(|g| g.iter().all(|&u| g.iter().all(|v|
            !graph.cell_membership[u].all_inequality_peers.contains(v)))));
    }
    assert_eq!(graph.selected_peer_color_demand(&[0,1,2,3]).unwrap().minimum_symbols,4);
    assert!(graph.selected_peer_color_demand(&[0,0]).is_none());
    assert!(graph.selected_peer_color_demand(&[16]).is_none());
}

#[test]
fn selected_peer_forests_match_direct_fictional_puzzle_edge_enumerator() {
    let graph = RuleGraph::from_spec(&PuzzleSpec::new_classic(GridDims::rectangular(2, 2)));
    for mask in 0usize..32 {
        let selected: Vec<_> = [0,1,2,5,10].into_iter().enumerate()
            .filter_map(|(i,u)| if mask & (1<<i) != 0 {Some(u)} else {None}).collect();
        let profile = graph.selected_peer_tree_profile(&selected).unwrap();
        let mut observed: Vec<_> = profile.components.iter().flatten().copied().collect();
        observed.sort_unstable();
        assert_eq!(observed, selected);
        for (component, &count) in profile.components.iter().zip(&profile.component_tree_counts) {
            let mut edges = Vec::new();
            for (i,&u) in component.iter().enumerate() {
                for &v in component.iter().skip(i+1) {
                    if graph.cell_membership[u].all_inequality_peers.contains(&v) { edges.push((u,v)); }
                }
            }
            let mut oracle=0;
            for e in 0usize..(1usize<<edges.len()) {
                if e.count_ones() as usize != component.len()-1 {continue}
                let mut reached = std::collections::BTreeSet::from([component[0]]);
                for _ in component {
                    for (i,&(u,v)) in edges.iter().enumerate() {
                        if e & (1<<i) != 0 && (reached.contains(&u)||reached.contains(&v)) {
                            reached.insert(u); reached.insert(v);
                        }
                    }
                }
                if reached.len()==component.len() {oracle+=1;}
            }
            assert_eq!(count,oracle);
        }
        assert_eq!(profile.spanning_forest_count,profile.component_tree_counts.iter().product::<u64>());
    }
    assert_eq!(graph.selected_peer_tree_profile(&[0,1,2,3]).unwrap().spanning_forest_count,16);
    assert!(graph.selected_peer_tree_profile(&[0,0]).is_none());
    assert!(graph.selected_peer_tree_profile(&[16]).is_none());
}


#[test]
fn filled_puzzle_cells_cannot_acquire_pencil_marks() {
    let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    spec.givens[0] = 1;
    let mut board = notes_state::BoardMarkup::from_spec(&spec);
    board.toggle_center_note(0, 2);
    board.toggle_corner_note(0, 2);
    assert!(board.center_notes[0].is_empty());
    assert!(board.corner_notes[0].is_empty());

    board.toggle_center_note(1, 1);
    board.toggle_corner_note(1, 3);
    assert_eq!(board.center_notes[1], vec![1]);
    assert_eq!(board.corner_notes[1], vec![3]);
    board.set_value(&spec, 1, 2, false);
    board.toggle_center_note(1, 4);
    board.toggle_corner_note(1, 3);
    assert!(board.center_notes[1].is_empty());
    assert!(board.corner_notes[1].is_empty());

    board.set_value(&spec, 1, 0, false);
    board.toggle_center_note(1, 4);
    board.toggle_corner_note(1, 3);
    assert_eq!(board.center_notes[1], vec![4]);
    assert_eq!(board.corner_notes[1], vec![3]);
    board.toggle_center_note(1, 4);
    board.toggle_corner_note(1, 3);
    assert!(board.center_notes[1].is_empty());
    assert!(board.corner_notes[1].is_empty());
}
