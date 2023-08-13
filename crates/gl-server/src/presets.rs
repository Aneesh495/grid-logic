//! Built-in curated puzzle presets covering every supported variant, size, and edge state.

use gl_core::{
    parse_compact_grid, ArrowConstraint, ConnectivityPolicy, GridDims, KillerCage, PuzzleOrigin,
    PuzzleSpec, RegionLayout, SymmetryKind, Thermometer, VariantSet,
};
use gl_generator::{generate_puzzle, GenerateConfig};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Preset entry served to the interactive lab and integrated demonstration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PuzzlePreset {
    pub key: String,
    pub title: String,
    pub category: String,
    pub description: String,
    pub spec: PuzzleSpec,
}

static DEMO_SPEC_CACHE: OnceLock<PuzzleSpec> = OnceLock::new();

/// Canonical 9x9 Diagonal Killer puzzle used in the integrated demonstration.
///
/// Deterministically generated from fixed seed `20260930` with verified uniqueness
/// and rich local deductions (killer combinations, diagonal houses, singles).
pub fn integrated_diagonal_killer_demo_spec() -> PuzzleSpec {
    DEMO_SPEC_CACHE
        .get_or_init(|| {
            let mut spec = generate_puzzle(&GenerateConfig {
                seed: 20260930,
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
                target_given_ratio: Some(0.26),
                max_attempts: 4,
            })
            .expect("deterministic diagonal killer demo seed must succeed")
            .spec;
            spec.origin = Some(PuzzleOrigin {
                source: "grid-logic-builtin-demo".into(),
                license: Some("MIT".into()),
                seed: Some(20260930),
                symmetry: None,
                author: Some("grid-logic".into()),
            });
            spec.id = None;
            spec.ensure_id();
            spec
        })
        .clone()
}

/// Returns the built-in curated presets displayed in the Puzzle Lab.
pub fn builtin_presets() -> Vec<PuzzlePreset> {
    let classic = parse_compact_grid(
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79",
        GridDims::classic_9x9(),
    )
    .expect("valid classic preset");

    let diag_killer = integrated_diagonal_killer_demo_spec();

    let mut ak_thermo = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    ak_thermo.variants = VariantSet {
        classic: true,
        diagonal: true,
        thermometer: true,
        arrow: true,
        killer: true,
        ..VariantSet::default()
    };
    ak_thermo.givens[0] = 1;
    ak_thermo.killer_cages.push(KillerCage {
        id: "K1".into(),
        cells: vec![1, 2],
        target: 5,
        distinct: true,
    });
    ak_thermo.killer_cages.push(KillerCage {
        id: "K2".into(),
        cells: vec![4, 8, 12],
        target: 9,
        distinct: true,
    });
    ak_thermo.thermometers.push(Thermometer {
        id: "T1".into(),
        cells: vec![14, 15, 11],
    });
    ak_thermo.arrows.push(ArrowConstraint {
        id: "A1".into(),
        bulb_cells: vec![3],
        shaft_cells: vec![7, 6, 14],
        base_size_pill: false,
    });
    ak_thermo.ensure_id();

    let mut jigsaw6 = PuzzleSpec::new_classic(GridDims {
        size: 6,
        layout: RegionLayout::jigsaw(
            vec![
                0, 0, 0, 1, 1, 1,
                0, 0, 1, 1, 1, 2,
                0, 3, 3, 2, 2, 2,
                3, 3, 3, 4, 2, 2,
                3, 4, 4, 4, 5, 5,
                4, 4, 5, 5, 5, 5,
            ],
            ConnectivityPolicy::Orthogonal4,
        ),
    });
    jigsaw6.variants.classic = false;
    jigsaw6.variants.jigsaw = true;
    jigsaw6.givens[0] = 1;
    jigsaw6.givens[7] = 5;
    jigsaw6.givens[14] = 3;
    jigsaw6.givens[21] = 2;
    jigsaw6.givens[28] = 6;
    jigsaw6.givens[35] = 4;
    jigsaw6.ensure_id();

    let mut ambig = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    ambig.givens[0] = 1;
    ambig.givens[1] = 2;
    ambig.ensure_id();

    let mut unsat = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
    unsat.givens[0] = 1;
    unsat.givens[1] = 2;
    unsat.givens[7] = 3;
    unsat.givens[11] = 4;
    unsat.ensure_id();

    vec![
        PuzzlePreset {
            key: "diagonal_killer_demo".into(),
            title: "Diagonal Killer 9x9 (Demo)".into(),
            category: "Variant".into(),
            description: "9x9 Sudoku combining Diagonal and Killer Cage rules for the integrated workflow.".into(),
            spec: diag_killer,
        },
        PuzzlePreset {
            key: "classic_9x9".into(),
            title: "Classic 9x9 Standard".into(),
            category: "Classic".into(),
            description: "Classic 9x9 puzzle solvable cleanly through local human deduction tiers.".into(),
            spec: classic,
        },
        PuzzlePreset {
            key: "multi_variant_4x4".into(),
            title: "Quad-Variant 4x4 (Diag+Killer+Thermo+Arrow)".into(),
            category: "Variant".into(),
            description: "Compact 4x4 showcase combining four interacting variant plugins.".into(),
            spec: ak_thermo,
        },
        PuzzlePreset {
            key: "jigsaw_6x6".into(),
            title: "Jigsaw 6x6 (Orthogonal-4)".into(),
            category: "Irregular".into(),
            description: "Irregular 6x6 polyomino Sudoku with explicit Orthogonal-4 connectivity policy.".into(),
            spec: jigsaw6,
        },
        PuzzlePreset {
            key: "ambiguous_4x4".into(),
            title: "Ambiguous 4x4 (Multiple Witnesses)".into(),
            category: "Diagnostic".into(),
            description: "Under-constrained grid demonstrating multiple-solution witnesses.".into(),
            spec: ambig,
        },
        PuzzlePreset {
            key: "unsat_4x4".into(),
            title: "Unsatisfiable 4x4 (UNSAT Proof)".into(),
            category: "Diagnostic".into(),
            description: "Contradictory givens producing a verifiable UNSAT proof trace.".into(),
            spec: unsat,
        },
    ]
}
