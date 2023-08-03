//! Independent direct rule checker evaluating a candidate assignment directly against `PuzzleSpec`.

use gl_core::{validate_puzzle_spec, CellCoord, PuzzleSpec, RegionLayout};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Specific rule violation found by direct independent verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectViolation {
    pub rule: String,
    pub detail: String,
    pub cells: Vec<usize>,
}

/// Outcome of direct solution verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectCheckResult {
    pub valid: bool,
    pub violations: Vec<DirectViolation>,
}

/// Independent direct evaluator checking every Sudoku rule from scratch.
pub struct DirectChecker;

impl DirectChecker {
    /// Checks whether `grid` is a complete, valid solution to `spec`.
    pub fn check_solution(spec: &PuzzleSpec, grid: &[u16]) -> DirectCheckResult {
        let mut violations = Vec::new();
        let spec_rep = validate_puzzle_spec(spec);
        if !spec_rep.valid {
            violations.push(DirectViolation {
                rule: "spec_validity".into(),
                detail: format!(
                    "puzzle specification itself is invalid ({} diagnostics)",
                    spec_rep.diagnostics.len()
                ),
                cells: Vec::new(),
            });
            return DirectCheckResult {
                valid: false,
                violations,
            };
        }

        let size = spec.dims.size;
        let expected_cells = size * size;
        if grid.len() != expected_cells {
            violations.push(DirectViolation {
                rule: "grid_length".into(),
                detail: format!("solution length {} != {expected_cells}", grid.len()),
                cells: Vec::new(),
            });
            return DirectCheckResult {
                valid: false,
                violations,
            };
        }

        // 1. Symbol bounds and given preservation
        for idx in 0..expected_cells {
            let v = grid[idx];
            if v == 0 || (v as usize) > size {
                violations.push(DirectViolation {
                    rule: "symbol_bounds".into(),
                    detail: format!("cell {idx} has out-of-range value {v} (expected 1..={size})"),
                    cells: vec![idx],
                });
            }
            let g = spec.givens[idx];
            if g != 0 && v != g {
                violations.push(DirectViolation {
                    rule: "given_preservation".into(),
                    detail: format!("cell {idx} changed given {g} to {v}"),
                    cells: vec![idx],
                });
            }
        }
        if !violations.is_empty() {
            return DirectCheckResult {
                valid: false,
                violations,
            };
        }

        // 2. Rows
        for r in 0..size {
            let cells: Vec<usize> = (0..size).map(|c| r * size + c).collect();
            Self::check_all_different(&format!("row_{}", r + 1), &cells, size, grid, &mut violations);
        }

        // 3. Columns
        for c in 0..size {
            let cells: Vec<usize> = (0..size).map(|r| r * size + c).collect();
            Self::check_all_different(&format!("col_{}", c + 1), &cells, size, grid, &mut violations);
        }

        // 4. Rectangular blocks or Jigsaw regions
        match &spec.dims.layout {
            RegionLayout::Rectangular {
                block_rows,
                block_cols,
            } => {
                let blocks_per_row = size / *block_cols;
                let mut groups = vec![Vec::with_capacity(size); size];
                for r in 0..size {
                    for c in 0..size {
                        let b = (r / *block_rows) * blocks_per_row + (c / *block_cols);
                        groups[b].push(r * size + c);
                    }
                }
                for (b, cells) in groups.iter().enumerate() {
                    Self::check_all_different(
                        &format!("block_{}", b + 1),
                        cells,
                        size,
                        grid,
                        &mut violations,
                    );
                }
            }
            RegionLayout::Jigsaw { regions, .. } => {
                let mut groups = vec![Vec::with_capacity(size); size];
                for (idx, &reg) in regions.iter().enumerate() {
                    groups[reg as usize].push(idx);
                }
                for (reg, cells) in groups.iter().enumerate() {
                    Self::check_all_different(
                        &format!("jigsaw_region_{}", reg + 1),
                        cells,
                        size,
                        grid,
                        &mut violations,
                    );
                }
            }
        }

        // 5. Diagonals
        if spec.variants.diagonal {
            let main_d: Vec<usize> = (0..size).map(|i| i * size + i).collect();
            Self::check_all_different("main_diagonal", &main_d, size, grid, &mut violations);
            let anti_d: Vec<usize> = (0..size).map(|i| i * size + (size - 1 - i)).collect();
            Self::check_all_different("anti_diagonal", &anti_d, size, grid, &mut violations);
        }

        // 6. Anti-Knight directly via coordinate deltas
        if spec.variants.anti_knight {
            const DELTAS: [(isize, isize); 8] = [
                (-2, -1),
                (-2, 1),
                (-1, -2),
                (-1, 2),
                (1, -2),
                (1, 2),
                (2, -1),
                (2, 1),
            ];
            for idx in 0..expected_cells {
                let coord = CellCoord::from_index(idx, size).unwrap();
                let r = coord.row as isize;
                let c = coord.col as isize;
                for (dr, dc) in DELTAS {
                    let nr = r + dr;
                    let nc = c + dc;
                    if nr >= 0 && nr < size as isize && nc >= 0 && nc < size as isize {
                        let nidx = (nr as usize) * size + (nc as usize);
                        if idx < nidx && grid[idx] == grid[nidx] {
                            violations.push(DirectViolation {
                                rule: "anti_knight".into(),
                                detail: format!(
                                    "knight-move cells {idx} and {nidx} share symbol {}",
                                    grid[idx]
                                ),
                                cells: vec![idx, nidx],
                            });
                        }
                    }
                }
            }
        }

        // 7. Killer cages: distinctness and target sum
        for cage in &spec.killer_cages {
            let mut sum: u32 = 0;
            let mut seen = HashSet::new();
            for &c in &cage.cells {
                let v = grid[c];
                sum += v as u32;
                if cage.distinct && !seen.insert(v) {
                    violations.push(DirectViolation {
                        rule: "killer_distinct".into(),
                        detail: format!("killer cage '{}' repeats symbol {v}", cage.id),
                        cells: cage.cells.clone(),
                    });
                }
            }
            if sum != cage.target {
                violations.push(DirectViolation {
                    rule: "killer_sum".into(),
                    detail: format!(
                        "killer cage '{}' sum {sum} != target {}",
                        cage.id, cage.target
                    ),
                    cells: cage.cells.clone(),
                });
            }
        }

        // 8. Thermometers: length and strict monotonicity
        for thermo in &spec.thermometers {
            if thermo.cells.len() > size {
                violations.push(DirectViolation {
                    rule: "thermometer_length".into(),
                    detail: format!("thermometer '{}' exceeds grid size {size}", thermo.id),
                    cells: thermo.cells.clone(),
                });
            }
            for w in thermo.cells.windows(2) {
                if grid[w[0]] >= grid[w[1]] {
                    violations.push(DirectViolation {
                        rule: "thermometer_monotonicity".into(),
                        detail: format!(
                            "thermometer '{}' not strictly increasing: {} >= {} at {} -> {}",
                            thermo.id, grid[w[0]], grid[w[1]], w[0], w[1]
                        ),
                        cells: vec![w[0], w[1]],
                    });
                }
            }
        }

        // 9. Arrows: shaft sum == bulb value
        for arrow in &spec.arrows {
            let radix = if arrow.base_size_pill || size > 9 {
                size as u32
            } else {
                10u32
            };
            let bulb_val: u32 = if arrow.bulb_cells.len() == 1 {
                grid[arrow.bulb_cells[0]] as u32
            } else {
                (grid[arrow.bulb_cells[0]] as u32) * radix + (grid[arrow.bulb_cells[1]] as u32)
            };
            let shaft_sum: u32 = arrow.shaft_cells.iter().map(|&c| grid[c] as u32).sum();
            if shaft_sum != bulb_val {
                violations.push(DirectViolation {
                    rule: "arrow_sum".into(),
                    detail: format!(
                        "arrow '{}' shaft sum {shaft_sum} != bulb value {bulb_val}",
                        arrow.id
                    ),
                    cells: arrow
                        .bulb_cells
                        .iter()
                        .chain(arrow.shaft_cells.iter())
                        .copied()
                        .collect(),
                });
            }
        }

        DirectCheckResult {
            valid: violations.is_empty(),
            violations,
        }
    }

    fn check_all_different(
        rule: &str,
        cells: &[usize],
        size: usize,
        grid: &[u16],
        violations: &mut Vec<DirectViolation>,
    ) {
        let mut seen = vec![false; size + 1];
        for &c in cells {
            let v = grid[c] as usize;
            if v == 0 || v > size || seen[v] {
                violations.push(DirectViolation {
                    rule: rule.to_string(),
                    detail: format!("{rule} has duplicate or invalid symbol {v} at cell {c}"),
                    cells: cells.to_vec(),
                });
                return;
            }
            seen[v] = true;
        }
    }
}
