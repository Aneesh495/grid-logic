//! Invertible puzzle-preserving geometric, band/stack, and symbol transformations.

use crate::canonical::apply_d4_transform;
use crate::coords::{D4Transform, RegionLayout};
use crate::rule_graph::RuleGraph;
use crate::spec::{ArrowConstraint, KillerCage, PuzzleSpec, Thermometer};
use crate::validator::validate_puzzle_spec;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Explicit cell and symbol permutation recording an invertible puzzle symmetry mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformMapping {
    pub size: usize,
    pub d4: D4Transform,
    /// `cell_forward[orig_idx] = transformed_idx`
    pub cell_forward: Vec<usize>,
    /// `cell_inverse[transformed_idx] = orig_idx`
    pub cell_inverse: Vec<usize>,
    /// `symbol_forward[orig_sym] = transformed_sym` (1-indexed; slot 0 maps to 0).
    pub symbol_forward: Vec<u16>,
    /// `symbol_inverse[transformed_sym] = orig_sym`
    pub symbol_inverse: Vec<u16>,
}

impl TransformMapping {
    /// Creates an identity transformation mapping for a grid of side `size`.
    pub fn identity(size: usize) -> Self {
        let total = size * size;
        let cell_forward: Vec<usize> = (0..total).collect();
        let cell_inverse = cell_forward.clone();
        let symbol_forward: Vec<u16> = (0..=size as u16).collect();
        let symbol_inverse = symbol_forward.clone();
        Self {
            size,
            d4: D4Transform::Identity,
            cell_forward,
            cell_inverse,
            symbol_forward,
            symbol_inverse,
        }
    }

    /// Maps a complete or partial flat grid from the original spec into the transformed coordinate space.
    pub fn map_grid_forward(&self, grid: &[u16]) -> Result<Vec<u16>, String> {
        let total = self.size * self.size;
        if grid.len() != total {
            return Err(format!(
                "grid length {} does not match {}x{} ({total})",
                grid.len(),
                self.size,
                self.size
            ));
        }
        let mut out = vec![0u16; total];
        for (orig_idx, &val) in grid.iter().enumerate() {
            let dest_idx = self.cell_forward[orig_idx];
            if val == 0 {
                out[dest_idx] = 0;
            } else if (val as usize) <= self.size {
                out[dest_idx] = self.symbol_forward[val as usize];
            } else {
                return Err(format!("symbol {val} exceeds grid size {}", self.size));
            }
        }
        Ok(out)
    }

    /// Maps a solution or partial assignment from the transformed spec back to the original spec.
    pub fn map_grid_inverse(&self, grid: &[u16]) -> Result<Vec<u16>, String> {
        let total = self.size * self.size;
        if grid.len() != total {
            return Err(format!(
                "grid length {} does not match {}x{} ({total})",
                grid.len(),
                self.size,
                self.size
            ));
        }
        let mut out = vec![0u16; total];
        for (trans_idx, &val) in grid.iter().enumerate() {
            let orig_idx = self.cell_inverse[trans_idx];
            if val == 0 {
                out[orig_idx] = 0;
            } else if (val as usize) <= self.size {
                out[orig_idx] = self.symbol_inverse[val as usize];
            } else {
                return Err(format!("symbol {val} exceeds grid size {}", self.size));
            }
        }
        Ok(out)
    }

    /// Verifies bijectivity of both `cell_forward`/`cell_inverse` and `symbol_forward`/`symbol_inverse`.
    pub fn is_bijection(&self) -> bool {
        let total = self.size * self.size;
        if self.cell_forward.len() != total || self.cell_inverse.len() != total {
            return false;
        }
        for (orig, &trans) in self.cell_forward.iter().enumerate() {
            if trans >= total || self.cell_inverse[trans] != orig {
                return false;
            }
        }
        if self.symbol_forward.len() != self.size + 1 || self.symbol_inverse.len() != self.size + 1
        {
            return false;
        }
        if self.symbol_forward[0] != 0 || self.symbol_inverse[0] != 0 {
            return false;
        }
        for orig_sym in 1..=self.size {
            let mapped = self.symbol_forward[orig_sym] as usize;
            if mapped == 0 || mapped > self.size || self.symbol_inverse[mapped] != orig_sym as u16 {
                return false;
            }
        }
        true
    }

    /// Composes `self` followed by `next` (`next(self(x))`).
    pub fn compose(&self, next: &Self) -> Result<Self, String> {
        if self.size != next.size {
            return Err(format!(
                "cannot compose mappings of different sizes ({} vs {})",
                self.size, next.size
            ));
        }
        let total = self.size * self.size;
        let mut cell_forward = vec![0usize; total];
        let mut cell_inverse = vec![0usize; total];
        for i in 0..total {
            let dest = next.cell_forward[self.cell_forward[i]];
            cell_forward[i] = dest;
            cell_inverse[dest] = i;
        }

        let mut symbol_forward = vec![0u16; self.size + 1];
        let mut symbol_inverse = vec![0u16; self.size + 1];
        for s in 1..=self.size {
            let dest = next.symbol_forward[self.symbol_forward[s] as usize];
            symbol_forward[s] = dest;
            symbol_inverse[dest as usize] = s as u16;
        }

        Ok(Self {
            size: self.size,
            d4: D4Transform::Identity,
            cell_forward,
            cell_inverse,
            symbol_forward,
            symbol_inverse,
        })
    }
}

/// Applies an arbitrary [`TransformMapping`] to a [`PuzzleSpec`], remapping givens and rules.
pub fn apply_transform_mapping(spec: &PuzzleSpec, mapping: &TransformMapping) -> Result<PuzzleSpec, String> {
    if spec.dims.size != mapping.size {
        return Err(format!(
            "spec size {} != mapping size {}",
            spec.dims.size, mapping.size
        ));
    }
    if !mapping.is_bijection() {
        return Err("invalid non-bijective TransformMapping".to_string());
    }
    if mapping.symbol_forward.iter().enumerate().any(|(i, &v)| i > 0 && v as usize != i)
        && (spec.variants.killer || spec.variants.thermometer || spec.variants.arrow)
    {
        return Err("symbol permutation disallowed when numeric variants (killer/thermo/arrow) are active".to_string());
    }

    let mut out = spec.clone();
    out.id = None;
    out.givens = mapping.map_grid_forward(&spec.givens)?;

    if let RegionLayout::Jigsaw {
        regions,
        connectivity,
    } = &spec.dims.layout
    {
        let mut new_regions = vec![0u16; regions.len()];
        for (orig_idx, &reg) in regions.iter().enumerate() {
            new_regions[mapping.cell_forward[orig_idx]] = reg;
        }
        out.dims.layout = RegionLayout::Jigsaw {
            regions: new_regions,
            connectivity: *connectivity,
        };
    }

    out.killer_cages = spec
        .killer_cages
        .iter()
        .map(|cage| {
            let mut cells: Vec<usize> = cage
                .cells
                .iter()
                .map(|&c| mapping.cell_forward[c])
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
            cells: t.cells.iter().map(|&c| mapping.cell_forward[c]).collect(),
        })
        .collect();

    out.arrows = spec
        .arrows
        .iter()
        .map(|a| ArrowConstraint {
            id: a.id.clone(),
            bulb_cells: a.bulb_cells.iter().map(|&c| mapping.cell_forward[c]).collect(),
            shaft_cells: a.shaft_cells.iter().map(|&c| mapping.cell_forward[c]).collect(),
            base_size_pill: a.base_size_pill,
        })
        .collect();

    Ok(out)
}

/// Builds a band-and-row permutation mapping for rectangular grids `(block_rows, block_cols)`.
///
/// Only valid on puzzles without diagonal or geometric constraints broken by non-dihedral row swaps.
pub fn build_band_stack_permutation(
    spec: &PuzzleSpec,
    band_order: &[usize],
    row_within_band: &[Vec<usize>],
    stack_order: &[usize],
    col_within_stack: &[Vec<usize>],
) -> Result<TransformMapping, String> {
    let (br, bc) = match spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => (block_rows, block_cols),
        RegionLayout::Jigsaw { .. } => {
            return Err("band/stack permutations only apply to rectangular block layouts".into());
        }
    };
    if spec.variants.diagonal || spec.variants.anti_knight {
        return Err("band/stack permutations may break diagonal or knight distance constraints".into());
    }

    let size = spec.dims.size;
    let num_bands = size / br;
    let num_stacks = size / bc;

    if band_order.len() != num_bands || row_within_band.len() != num_bands {
        return Err("band order length mismatch".into());
    }
    if stack_order.len() != num_stacks || col_within_stack.len() != num_stacks {
        return Err("stack order length mismatch".into());
    }

    let mut row_map = vec![usize::MAX; size];
    for (new_band, &orig_band) in band_order.iter().enumerate() {
        if orig_band >= num_bands || row_within_band[orig_band].len() != br {
            return Err("invalid band index or within-band row permutation".into());
        }
        for (new_offset, &orig_offset) in row_within_band[orig_band].iter().enumerate() {
            if orig_offset >= br {
                return Err("row offset within band out of bounds".into());
            }
            let orig_r = orig_band * br + orig_offset;
            let new_r = new_band * br + new_offset;
            row_map[orig_r] = new_r;
        }
    }

    let mut col_map = vec![usize::MAX; size];
    for (new_stack, &orig_stack) in stack_order.iter().enumerate() {
        if orig_stack >= num_stacks || col_within_stack[orig_stack].len() != bc {
            return Err("invalid stack index or within-stack column permutation".into());
        }
        for (new_offset, &orig_offset) in col_within_stack[orig_stack].iter().enumerate() {
            if orig_offset >= bc {
                return Err("col offset within stack out of bounds".into());
            }
            let orig_c = orig_stack * bc + orig_offset;
            let new_c = new_stack * bc + new_offset;
            col_map[orig_c] = new_c;
        }
    }

    if row_map.contains(&usize::MAX) || col_map.contains(&usize::MAX) {
        return Err("incomplete row or column permutation".into());
    }

    let total = size * size;
    let mut cell_forward = vec![0usize; total];
    let mut cell_inverse = vec![0usize; total];
    for r in 0..size {
        for c in 0..size {
            let orig = r * size + c;
            let dest = row_map[r] * size + col_map[c];
            cell_forward[orig] = dest;
            cell_inverse[dest] = orig;
        }
    }

    let mapping = TransformMapping {
        size,
        d4: D4Transform::Identity,
        cell_forward,
        cell_inverse,
        symbol_forward: (0..=size as u16).collect(),
        symbol_inverse: (0..=size as u16).collect(),
    };
    if !mapping.is_bijection() {
        return Err("non-bijective band/stack permutation".into());
    }
    Ok(mapping)
}

/// Builds a [`TransformMapping`] corresponding to a geometric dihedral [`D4Transform`].
pub fn build_d4_mapping(size: usize, transform: D4Transform) -> TransformMapping {
    let total = size * size;
    let mut cell_forward = vec![0usize; total];
    let mut cell_inverse = vec![0usize; total];
    for orig in 0..total {
        let dest = transform.map_index(orig, size);
        cell_forward[orig] = dest;
        cell_inverse[dest] = orig;
    }
    TransformMapping {
        size,
        d4: transform,
        cell_forward,
        cell_inverse,
        symbol_forward: (0..=size as u16).collect(),
        symbol_inverse: (0..=size as u16).collect(),
    }
}

/// Builds a deterministic symbol-relabeling mapping with no coordinate displacement.
pub fn build_symbol_relabel_mapping(spec: &PuzzleSpec) -> Result<TransformMapping, String> {
    if spec.variants.killer || spec.variants.thermometer || spec.variants.arrow {
        return Err("cannot relabel digits on arithmetic or inequality variants".into());
    }
    let size = spec.dims.size;
    let mut forward = vec![0u16; size + 1];
    let mut next = 1u16;
    for &v in &spec.givens {
        if v > 0 && (v as usize) <= size && forward[v as usize] == 0 {
            forward[v as usize] = next;
            next += 1;
        }
    }
    for s in 1..=size {
        if forward[s] == 0 {
            forward[s] = next;
            next += 1;
        }
    }
    let mut inverse = vec![0u16; size + 1];
    for s in 1..=size {
        inverse[forward[s] as usize] = s as u16;
    }

    let total = size * size;
    Ok(TransformMapping {
        size,
        d4: D4Transform::Identity,
        cell_forward: (0..total).collect(),
        cell_inverse: (0..total).collect(),
        symbol_forward: forward,
        symbol_inverse: inverse,
    })
}

/// Canonical band-level structural digest invariant under within-band/stack ordering and D4 on square blocks.
pub fn canonical_band_stack_key(spec: &PuzzleSpec) -> String {
    let mut best_hash = String::new();
    let mut best_tuple: Option<(Vec<u16>, String)> = None;

    for t in D4Transform::ALL {
        let candidate = apply_d4_transform(spec, t);
        let mapped = match build_symbol_relabel_mapping(&candidate) {
            Ok(sym_map) => apply_transform_mapping(&candidate, &sym_map).unwrap_or(candidate),
            Err(_) => candidate,
        };
        let bytes = serde_json::to_vec(&mapped.givens).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hasher.update(mapped.content_hash().as_bytes());
        let h = crate::spec::hex_encode(&hasher.finalize());
        match &best_tuple {
            None => best_tuple = Some((mapped.givens, h)),
            Some((cur_givens, _)) if mapped.givens < *cur_givens => {
                best_tuple = Some((mapped.givens, h));
            }
            _ => {}
        }
    }

    if let Some((_, h)) = best_tuple {
        best_hash = h;
    }
    best_hash
}

/// Result of auditing a transformation against structural invariants and rule graphs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformInvariantAudit {
    pub valid_before: bool,
    pub valid_after: bool,
    pub houses_preserved: bool,
    pub arithmetic_preserved: bool,
    pub inequality_preserved: bool,
    pub anti_knight_preserved: bool,
}

/// Checks whether a [`TransformMapping`] preserves validity and house/constraint counts on `spec`.
pub fn audit_transform_preservation(
    spec: &PuzzleSpec,
    mapping: &TransformMapping,
) -> Result<TransformInvariantAudit, String> {
    let before_val = validate_puzzle_spec(spec);
    let transformed = apply_transform_mapping(spec, mapping)?;
    let after_val = validate_puzzle_spec(&transformed);

    let g_before = RuleGraph::from_spec(spec);
    let g_after = RuleGraph::from_spec(&transformed);

    Ok(TransformInvariantAudit {
        valid_before: before_val.valid,
        valid_after: after_val.valid,
        houses_preserved: g_before.houses.len() == g_after.houses.len(),
        arithmetic_preserved: g_before.arithmetic_constraints.len()
            == g_after.arithmetic_constraints.len(),
        inequality_preserved: g_before.inequality_edges.len() == g_after.inequality_edges.len(),
        anti_knight_preserved: spec.variants.anti_knight == transformed.variants.anti_knight,
    })
}

/// Summarizes how many unique given orbits exist under dihedral symmetries on `spec`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DihedralOrbitProfile {
    pub distinct_d4_forms: usize,
    pub fixed_under_rot180: bool,
    pub fixed_under_rot90: bool,
    pub fixed_under_transpose: bool,
    pub canonical_digest: String,
}

/// Computes the full dihedral orbit profile of `spec` across all 8 symmetries in D4.
pub fn analyze_dihedral_orbits(spec: &PuzzleSpec) -> DihedralOrbitProfile {
    let mut hashes = Vec::with_capacity(8);
    let orig_hash = spec.content_hash();

    for t in D4Transform::ALL {
        let mut trans = apply_d4_transform(spec, t);
        trans.killer_cages.sort_by(|a, b| a.cells.cmp(&b.cells));
        trans.thermometers.sort_by(|a, b| a.cells.cmp(&b.cells));
        hashes.push((t, trans.content_hash()));
    }

    let mut unique_hashes: Vec<String> = hashes.iter().map(|(_, h)| h.clone()).collect();
    unique_hashes.sort();
    unique_hashes.dedup();

    let fixed_rot180 = hashes
        .iter()
        .any(|(t, h)| *t == D4Transform::Rotate180 && *h == orig_hash);
    let fixed_rot90 = hashes
        .iter()
        .any(|(t, h)| *t == D4Transform::Rotate90 && *h == orig_hash);
    let fixed_transpose = hashes
        .iter()
        .any(|(t, h)| *t == D4Transform::FlipMainDiagonal && *h == orig_hash);

    DihedralOrbitProfile {
        distinct_d4_forms: unique_hashes.len(),
        fixed_under_rot180: fixed_rot180,
        fixed_under_rot90: fixed_rot90,
        fixed_under_transpose: fixed_transpose,
        canonical_digest: canonical_band_stack_key(spec),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::GridDims;

    #[test]
    fn d4_and_band_permutation_roundtrip_and_audit() {
        let mut spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec.givens[0] = 5;
        spec.givens[1] = 3;
        spec.givens[80] = 9;

        let d4_map = build_d4_mapping(9, D4Transform::Rotate90);
        assert!(d4_map.is_bijection());
        let rotated = apply_transform_mapping(&spec, &d4_map).unwrap();
        let recovered = d4_map.map_grid_inverse(&rotated.givens).unwrap();
        assert_eq!(recovered, spec.givens);

        let audit = audit_transform_preservation(&spec, &d4_map).unwrap();
        assert!(audit.valid_before && audit.valid_after && audit.houses_preserved);

        let band_map = build_band_stack_permutation(
            &spec,
            &[2, 0, 1],
            &[vec![2, 1, 0], vec![0, 1, 2], vec![1, 0, 2]],
            &[1, 0, 2],
            &[vec![1, 0, 2], vec![0, 2, 1], vec![0, 1, 2]],
        )
        .unwrap();
        assert!(band_map.is_bijection());
        let composed = d4_map.compose(&band_map).unwrap();
        assert!(composed.is_bijection());
    }
}
