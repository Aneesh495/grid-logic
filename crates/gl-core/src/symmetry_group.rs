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

/// Exact geometric clue-mask orbit counts, by the number of filled cells.
/// These count unconstrained binary clue patterns, not Sudoku solutions or
/// puzzle uniqueness classes. The effective action deduplicates coincident
/// transformations on a one-cell square.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CluePatternOrbitCounts {
    pub effective_group_order: usize,
    pub fixed_by_clues: Vec<Vec<u128>>,
    pub orbits_by_clues: Vec<u128>,
}

/// A fixed mask is constant on each permutation cycle. The coefficient of
/// x^k in the product of (1+x^cycle_length) counts fixed k-clue masks.
/// Burnside then gives exact orbit counts, including nonfree patterns.
pub fn count_geometric_clue_patterns(size: usize) -> Option<CluePatternOrbitCounts> {
    if !(1..=9).contains(&size) { return None; }
    let cells = size * size;
    let permutations: std::collections::BTreeSet<Vec<usize>> = D4Transform::ALL
        .iter().map(|t| (0..cells).map(|i| t.map_index(i,size)).collect()).collect();
    let group = permutations.len();
    let mut fixed = Vec::new();
    for permutation in permutations {
        let mut seen = vec![false; cells];
        let mut counts = vec![0_u128; cells + 1];
        counts[0] = 1;
        for i in 0..cells {
            if seen[i] { continue; }
            let mut j = i;
            let mut length = 0;
            while !seen[j] {
                seen[j] = true;
                length += 1;
                j = permutation[j];
            }
            for k in (length..=cells).rev() {
                counts[k] += counts[k-length];
            }
        }
        fixed.push(counts);
    }
    let mut orbits = Vec::with_capacity(cells + 1);
    for k in 0..=cells {
        let sum: u128 = fixed.iter().map(|row| row[k]).sum();
        if sum % group as u128 != 0 { return None; }
        orbits.push(sum / group as u128);
    }
    Some(CluePatternOrbitCounts {
        effective_group_order: group, fixed_by_clues: fixed, orbits_by_clues: orbits,
    })
}

#[cfg(test)]
mod geometric_clue_pattern_tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn inventory_counts_match_direct_square_mask_canonicalization() {
        for n in 1..=3 {
            let cells = n*n;
            let mut classes = vec![BTreeSet::new(); cells+1];
            for mask in 0_u64..(1_u64 << cells) {
                let transformed = |turns: usize, reflect: bool| {
                    let mut out = 0_u64;
                    for i in 0..cells {
                        if mask & (1 << i) == 0 { continue; }
                        let (mut r, mut c) = (i/n, i%n);
                        if reflect { c = n-1-c; }
                        for _ in 0..turns { (r,c) = (c,n-1-r); }
                        out |= 1 << (r*n+c);
                    }
                    out
                };
                let canonical = (0..4).flat_map(|t| [transformed(t,false), transformed(t,true)]).min().unwrap();
                classes[mask.count_ones() as usize].insert(canonical);
            }
            let actual = count_geometric_clue_patterns(n).unwrap();
            assert_eq!(actual.effective_group_order, if n == 1 { 1 } else { 8 });
            assert_eq!(actual.orbits_by_clues, classes.iter().map(|s| s.len() as u128).collect::<Vec<_>>());
        }
        let full = count_geometric_clue_patterns(9).unwrap();
        assert_eq!(full.orbits_by_clues[0], 1);
        assert_eq!(full.orbits_by_clues[81], 1);
        assert!(full.orbits_by_clues.iter().eq(full.orbits_by_clues.iter().rev()));
        assert!(count_geometric_clue_patterns(0).is_none());
        assert!(count_geometric_clue_patterns(10).is_none());
    }
}
