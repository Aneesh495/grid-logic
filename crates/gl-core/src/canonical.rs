//! Grid and rule-graph canonicalization (symbol normalization and dihedral D4 symmetries).

use crate::coords::{D4Transform, RegionLayout};
use crate::spec::{ArrowConstraint, KillerCage, PuzzleSpec, Thermometer};
use sha2::{Digest, Sha256};

/// Applies a dihedral D4 geometric transformation to the puzzle specification,
/// remapping givens, jigsaw regions, killer cages, thermometers, and arrows.
pub fn apply_d4_transform(spec: &PuzzleSpec, transform: D4Transform) -> PuzzleSpec {
    let size = spec.dims.size;
    let total = spec.dims.cell_count();
    let mut out = spec.clone();
    out.id = None;

    let mut new_givens = vec![0u16; total];
    for (idx, &val) in spec.givens.iter().enumerate() {
        let mapped = transform.map_index(idx, size);
        new_givens[mapped] = val;
    }
    out.givens = new_givens;

    match &spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => {
            let swaps_axes = matches!(
                transform,
                D4Transform::Rotate90
                    | D4Transform::Rotate270
                    | D4Transform::FlipMainDiagonal
                    | D4Transform::FlipAntiDiagonal
            );
            if swaps_axes {
                out.dims.layout = RegionLayout::Rectangular {
                    block_rows: *block_cols,
                    block_cols: *block_rows,
                };
            }
        }
        RegionLayout::Jigsaw {
            regions,
            connectivity,
        } => {
            let mut new_regions = vec![0u16; total];
            for (idx, &r) in regions.iter().enumerate() {
                let mapped = transform.map_index(idx, size);
                new_regions[mapped] = r;
            }
            out.dims.layout = RegionLayout::Jigsaw {
                regions: new_regions,
                connectivity: *connectivity,
            };
        }
    }

    out.killer_cages = spec
        .killer_cages
        .iter()
        .map(|cage| {
            let mut cells: Vec<usize> = cage
                .cells
                .iter()
                .map(|&c| transform.map_index(c, size))
                .collect();
            cells.sort_unstable();
            KillerCage {
                id: cage.id.clone(),
                cells,
                target: cage.target,
                distinct: cage.distinct,
            }
        })
        .collect();

    out.thermometers = spec
        .thermometers
        .iter()
        .map(|t| Thermometer {
            id: t.id.clone(),
            cells: t
                .cells
                .iter()
                .map(|&c| transform.map_index(c, size))
                .collect(),
        })
        .collect();

    out.arrows = spec
        .arrows
        .iter()
        .map(|a| ArrowConstraint {
            id: a.id.clone(),
            bulb_cells: a
                .bulb_cells
                .iter()
                .map(|&c| transform.map_index(c, size))
                .collect(),
            shaft_cells: a
                .shaft_cells
                .iter()
                .map(|&c| transform.map_index(c, size))
                .collect(),
            base_size_pill: a.base_size_pill,
        })
        .collect();

    out
}

/// Relabels given symbols in first row-major appearance order (`1, 2, ...`).
///
/// Only preserves semantics when no arithmetic value constraints (`killer`, `thermometer`, `arrow`)
/// depend on absolute symbol magnitudes. Returns `(canonical_spec, forward_symbol_map)`.
pub fn relabel_symbols_canonical(spec: &PuzzleSpec) -> (PuzzleSpec, Vec<u16>) {
    let size = spec.dims.size;
    let mut forward = vec![0u16; size + 1];
    let mut next_sym = 1u16;

    if !spec.variants.killer && !spec.variants.thermometer && !spec.variants.arrow {
        for &v in &spec.givens {
            if v > 0 && (v as usize) <= size && forward[v as usize] == 0 {
                forward[v as usize] = next_sym;
                next_sym += 1;
            }
        }
        for s in 1..=size {
            if forward[s] == 0 {
                forward[s] = next_sym;
                next_sym += 1;
            }
        }
    } else {
        for s in 1..=size {
            forward[s] = s as u16;
        }
    }

    let mut out = spec.clone();
    out.id = None;
    for slot in &mut out.givens {
        if *slot > 0 && (*slot as usize) <= size {
            *slot = forward[*slot as usize];
        }
    }
    (out, forward)
}

/// Serialize only the structural puzzle identity. This is intentionally
/// separate from PuzzleSpec::content_hash(), which binds exact provenance,
/// constraint identifiers and proof witnesses. Never use this normalization
/// to construct or verify a proof payload.
pub(crate) fn structural_puzzle_encoding(spec: &PuzzleSpec) -> Vec<u8> {
    let mut structure = spec.clone();
    structure.id = None;
    structure.origin = None;

    // Jigsaw region numbers are labels, not constraints. Normalize in
    // row-major first-occurrence order while preserving the partition.
    if let RegionLayout::Jigsaw { regions, .. } = &mut structure.dims.layout {
        let mut labels = std::collections::BTreeMap::<u16, u16>::new();
        for region in regions {
            let next = labels.len() as u16;
            *region = *labels.entry(*region).or_insert(next);
        }
    }

    // Constraint identifiers label explanations, not the mathematical rules.
    // Preserve ordered thermometer and multi-digit arrow bulb coordinates.
    for cage in &mut structure.killer_cages {
        cage.id.clear();
        cage.cells.sort_unstable();
    }
    structure.killer_cages.sort_by(|a, b| {
        a.cells.cmp(&b.cells)
            .then_with(|| a.target.cmp(&b.target))
            .then_with(|| a.distinct.cmp(&b.distinct))
    });
    for thermometer in &mut structure.thermometers {
        thermometer.id.clear();
    }
    structure.thermometers.sort_by(|a, b| a.cells.cmp(&b.cells));
    for arrow in &mut structure.arrows {
        arrow.id.clear();
    }
    structure.arrows.sort_by(|a, b| {
        a.bulb_cells.cmp(&b.bulb_cells)
            .then_with(|| a.shaft_cells.cmp(&b.shaft_cells))
            .then_with(|| a.base_size_pill.cmp(&b.base_size_pill))
    });
    serde_json::to_vec(&structure).expect("PuzzleSpec has a serializable structure")
}

/// Literal mathematical identity with normalized labels and no provenance.
/// Unlike canonical_puzzle_digest this does not identify geometric or symbol relabelings.
pub fn structural_puzzle_digest(spec: &PuzzleSpec) -> String {
    let mut hasher = Sha256::new();
    hasher.update(structural_puzzle_encoding(spec));
    crate::spec::hex_encode(&hasher.finalize())
}

/// Computes a canonicalized puzzle representation across D4 transforms and symbol relabeling.
///
/// When arithmetic constraints exist, symbol values are kept fixed. Tied
/// given vectors are broken by the complete normalized structural encoding,
/// not by whichever geometric orientation was enumerated first. The returned
/// puzzle still retains the original provenance and constraint identifiers.
pub fn canonicalize_puzzle(spec: &PuzzleSpec) -> (PuzzleSpec, D4Transform, Vec<u16>) {
    type Key = (Vec<u16>, Vec<u8>);
    let mut best: Option<(Key, PuzzleSpec, D4Transform, Vec<u16>)> = None;

    for t in D4Transform::ALL {
        let mut transformed = apply_d4_transform(spec, t);
        transformed.killer_cages.sort_by(|a, b| a.cells.cmp(&b.cells));
        transformed.thermometers.sort_by(|a, b| a.cells.cmp(&b.cells));
        transformed.arrows.sort_by(|a, b| {
            a.bulb_cells
                .cmp(&b.bulb_cells)
                .then_with(|| a.shaft_cells.cmp(&b.shaft_cells))
        });

        let (relabeled, sym_map) = relabel_symbols_canonical(&transformed);
        let key = (relabeled.givens.clone(), structural_puzzle_encoding(&relabeled));
        match &best {
            None => best = Some((key, relabeled, t, sym_map)),
            Some((best_key, _, _, _)) if key < *best_key => {
                best = Some((key, relabeled, t, sym_map));
            }
            _ => {}
        }
    }

    let (_, canon, transform, map) = best.expect("D4Transform::ALL is non-empty");
    (canon, transform, map)
}

/// Mathematical identity for the declared D4/symbol orbit; provenance and
/// cosmetic labels are deliberately excluded. This is not a proof hash.
pub fn canonical_puzzle_digest(spec: &PuzzleSpec) -> String {
    let (canon, _, _) = canonicalize_puzzle(spec);
    structural_puzzle_digest(&canon)
}
