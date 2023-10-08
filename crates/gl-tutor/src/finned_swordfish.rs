//! Finned Swordfish and Sashimi X-Wing fish extensions.

use crate::model::{CandidateElimination, DeductionStep, TechniqueKind, TutorBoard};
use gl_core::{HouseKind, RuleGraph};

/// Finds a Finned Swordfish (3 base lines spanning 3 cover lines plus 1+ fins in a single box/region).
pub fn find_finned_swordfish(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    if size < 9 {
        return None;
    }

    let mut cell_region: Vec<Option<usize>> = vec![None; board.cell_count];
    for house in graph.full_houses() {
        if matches!(house.kind, HouseKind::Block | HouseKind::JigsawRegion) {
            for &c in &house.cells {
                cell_region[c] = Some(house.id);
            }
        }
    }

    for row_based in [true, false] {
        for sym in 1..=(size as u16) {
            let mut lines: Vec<(usize, Vec<usize>)> = Vec::new();
            for line in 0..size {
                let mut pos = Vec::new();
                for other in 0..size {
                    let cell = if row_based {
                        line * size + other
                    } else {
                        other * size + line
                    };
                    if board.grid[cell] == 0 && board.candidates[cell].contains(sym) {
                        pos.push(other);
                    }
                }
                if pos.len() >= 2 && pos.len() <= 5 {
                    lines.push((line, pos));
                }
            }
            if lines.len() < 3 {
                continue;
            }

            // Pick 2 clean lines (subset of <= 3 cover columns) + 1 finned line
            for i in 0..lines.len() {
                for j in (i + 1)..lines.len() {
                    let mut clean_cov: Vec<usize> = Vec::new();
                    for &c in lines[i].1.iter().chain(lines[j].1.iter()) {
                        if !clean_cov.contains(&c) {
                            clean_cov.push(c);
                        }
                    }
                    if clean_cov.len() > 3 {
                        continue;
                    }
                    for k in 0..lines.len() {
                        if k == i || k == j {
                            continue;
                        }
                        let mut full_cov = clean_cov.clone();
                        let mut fin_others = Vec::new();
                        for &c in &lines[k].1 {
                            if !clean_cov.contains(&c) {
                                if full_cov.len() < 3 {
                                    full_cov.push(c);
                                } else {
                                    fin_others.push(c);
                                }
                            }
                        }
                        if full_cov.len() != 3 || fin_others.is_empty() {
                            continue;
                        }
                        let fins: Vec<usize> = fin_others
                            .iter()
                            .map(|&o| {
                                if row_based {
                                    lines[k].0 * size + o
                                } else {
                                    o * size + lines[k].0
                                }
                            })
                            .collect();
                        let Some(fin_reg) = cell_region[fins[0]] else {
                            continue;
                        };
                        if !fins.iter().all(|&f| cell_region[f] == Some(fin_reg)) {
                            continue;
                        }

                        let base_set = [lines[i].0, lines[j].0, lines[k].0];
                        let mut elims = Vec::new();
                        for &cov in &full_cov {
                            for line in 0..size {
                                if base_set.contains(&line) {
                                    continue;
                                }
                                let cell = if row_based {
                                    line * size + cov
                                } else {
                                    cov * size + line
                                };
                                if cell_region[cell] == Some(fin_reg)
                                    && board.grid[cell] == 0
                                    && board.candidates[cell].contains(sym)
                                {
                                    elims.push(CandidateElimination { cell, symbol: sym });
                                }
                            }
                        }
                        if !elims.is_empty() {
                            let (tier, weight) = TechniqueKind::Swordfish.weight();
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::Swordfish,
                                tier,
                                weight: weight + 12,
                                placements: Vec::new(),
                                eliminations: elims,
                                highlight_cells: fins.clone(),
                                highlight_houses: vec![graph.houses[fin_reg].label.clone()],
                                links: Vec::new(),
                                explanation: format!(
                                    "Finned Swordfish on {sym}: base lines {},{},{} with fin(s) {} eliminate {sym} from shared cover cells in {}.",
                                    base_set[0] + 1,
                                    base_set[1] + 1,
                                    base_set[2] + 1,
                                    board.format_cells(&fins),
                                    graph.houses[fin_reg].label
                                ),
                            });
                        }
                    }
                }
            }
        }
    }
    None
}
