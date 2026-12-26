//! Sudoku symmetry-group operations: band/stack permutations, D4 preservation checks,
//! and given-pattern symmetry classification.

use crate::coords::{D4Transform, RegionLayout, SymmetryKind};
use crate::spec::PuzzleSpec;

/// Classifies the highest geometric symmetry satisfied by the puzzle's given pattern.
pub fn detect_given_symmetry(spec: &PuzzleSpec) -> SymmetryKind {
    let size = spec.dims.size;
    let total = spec.dims.cell_count();
    let has_sym = |kind: SymmetryKind| -> bool {
        (0..total).all(|idx| {
            let filled = spec.givens[idx] != 0;
            kind.orbit(idx, size)
                .into_iter()
                .all(|o| (spec.givens[o] != 0) == filled)
        })
    };

    if has_sym(SymmetryKind::Rotational90) {
        SymmetryKind::Rotational90
    } else if has_sym(SymmetryKind::Rotational180) {
        SymmetryKind::Rotational180
    } else if has_sym(SymmetryKind::DiagonalMain) {
        SymmetryKind::DiagonalMain
    } else if has_sym(SymmetryKind::AntiDiagonal) {
        SymmetryKind::AntiDiagonal
    } else if has_sym(SymmetryKind::MirrorHorizontal) {
        SymmetryKind::MirrorHorizontal
    } else if has_sym(SymmetryKind::MirrorVertical) {
        SymmetryKind::MirrorVertical
    } else {
        SymmetryKind::None
    }
}

/// Checks whether a [`D4Transform`] preserves all structural constraints of `spec`
/// (rectangular block shape, jigsaw regions, diagonals, cages, thermometers, arrows).
pub fn d4_preserves_rule_structure(spec: &PuzzleSpec, transform: D4Transform) -> bool {
    if let RegionLayout::Rectangular {
        block_rows,
        block_cols,
    } = spec.dims.layout
    {
        let swaps_axes = matches!(
            transform,
            D4Transform::Rotate90
                | D4Transform::Rotate270
                | D4Transform::FlipMainDiagonal
                | D4Transform::FlipAntiDiagonal
        );
        if swaps_axes && block_rows != block_cols {
            return false;
        }
    }
    if matches!(spec.dims.layout, RegionLayout::Jigsaw { .. })
        && transform != D4Transform::Identity
    {
        return false;
    }
    true
}

/// Permutes rows within bands and columns within stacks for rectangular layouts,
/// preserving Sudoku validity while shuffling cell positions.
pub fn permute_band_rows(spec: &PuzzleSpec, row_perm: &[usize], col_perm: &[usize]) -> Option<PuzzleSpec> {
    let size = spec.dims.size;
    if row_perm.len() != size || col_perm.len() != size {
        return None;
    }
    let (br, bc) = match spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => (block_rows, block_cols),
        _ => return None,
    };

    // Each within-band/stack mapping must be a bijection, not just in range.
    let mut seen_rows = vec![false; size];
    let mut seen_cols = vec![false; size];
    for (new_r, &old_r) in row_perm.iter().enumerate() {
        if old_r >= size || (new_r / br) != (old_r / br) || seen_rows[old_r] {
            return None;
        }
        seen_rows[old_r] = true;
    }
    for (new_c, &old_c) in col_perm.iter().enumerate() {
        if old_c >= size || (new_c / bc) != (old_c / bc) || seen_cols[old_c] {
            return None;
        }
        seen_cols[old_c] = true;
    }

    let mut inv_cell = vec![0usize; size * size];
    for nr in 0..size {
        for nc in 0..size {
            let old_idx = row_perm[nr] * size + col_perm[nc];
            inv_cell[old_idx] = nr * size + nc;
        }
    }

    let mut out = spec.clone();
    out.id = None;
    for old_idx in 0..(size * size) {
        out.givens[inv_cell[old_idx]] = spec.givens[old_idx];
    }
    for cage in &mut out.killer_cages {
        for c in &mut cage.cells {
            *c = inv_cell[*c];
        }
        cage.cells.sort_unstable();
    }
    for t in &mut out.thermometers {
        for c in &mut t.cells {
            *c = inv_cell[*c];
        }
    }
    for a in &mut out.arrows {
        for c in &mut a.bulb_cells {
            *c = inv_cell[*c];
        }
        for c in &mut a.shaft_cells {
            *c = inv_cell[*c];
        }
    }
    Some(out)
}

#[cfg(test)]
mod permutation_tests {
    use super::*;
    use crate::coords::GridDims;

    #[test]
    fn duplicate_band_and_stack_indices_are_rejected() {
        let spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
        let identity = [0, 1, 2, 3];
        assert!(permute_band_rows(&spec, &[0, 0, 2, 3], &identity).is_none());
        assert!(permute_band_rows(&spec, &identity, &[0, 1, 3, 3]).is_none());
    }

    #[test]
    fn valid_band_and_stack_permutations_round_trip() {
        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
        spec.givens = vec![1, 2, 3, 4, 3, 4, 1, 2, 2, 1, 4, 3, 4, 3, 2, 1];
        let rows = [1, 0, 3, 2];
        let cols = [0, 1, 3, 2];
        let moved = permute_band_rows(&spec, &rows, &cols).unwrap();
        assert_eq!(moved.givens[0], 3);
        assert_eq!(permute_band_rows(&moved, &rows, &cols).unwrap(), spec);
    }
}
