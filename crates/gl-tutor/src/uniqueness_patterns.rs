//! Opt-in uniqueness-assuming patterns (Unique Rectangle Type 1 & 2, BUG+1).
//!
//! Disabled by default during general sound human deduction so multi-solution puzzles
//! never receive invalid eliminations. Callers must pass `allow_uniqueness_assumptions = true`
//! only when solving a puzzle already known or required to have a unique solution.

use crate::model::{CandidateElimination, CellPlacement, DeductionStep, TechniqueKind, TutorBoard};
use gl_core::{CandidateSet, HouseKind, RuleGraph};

/// Finds Unique Rectangle Type 1 (3 corners are `{a,b}`, 4th corner has `{a,b,...}` -> eliminate `a,b`)
/// or Type 2 (2 floor corners are `{a,b}`, 2 roof corners in one house are `{a,b,x}` -> eliminate `x` from roof house peers).
pub fn find_unique_rectangle(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    if size < 6 {
        return None;
    }

    // Build cell -> block index map (only valid for standard rectangular blocks)
    let mut cell_box: Vec<Option<usize>> = vec![None; board.cell_count];
    for house in graph.full_houses() {
        if house.kind == HouseKind::Block {
            for &c in &house.cells {
                cell_box[c] = Some(house.id);
            }
        }
    }

    for r1 in 0..size {
        for r2 in (r1 + 1)..size {
            for c1 in 0..size {
                for c2 in (c1 + 1)..size {
                    let corners = [
                        r1 * size + c1,
                        r1 * size + c2,
                        r2 * size + c1,
                        r2 * size + c2,
                    ];
                    if corners.iter().any(|&c| board.grid[c] != 0) {
                        continue;
                    }
                    // Check corners span exactly 2 blocks
                    let mut boxes: Vec<usize> =
                        corners.iter().filter_map(|&c| cell_box[c]).collect();
                    if boxes.len() != 4 {
                        continue;
                    }
                    boxes.sort_unstable();
                    boxes.dedup();
                    if boxes.len() != 2 {
                        continue;
                    }

                    // Find bivalue base pairs {a, b}
                    let bivalue_corners: Vec<usize> = corners
                        .iter()
                        .copied()
                        .filter(|&c| board.candidates[c].len() == 2)
                        .collect();
                    if bivalue_corners.len() < 2 {
                        continue;
                    }

                    for &seed in &bivalue_corners {
                        let base_set = &board.candidates[seed];
                        if !corners.iter().all(|&c| base_set.is_subset_of(&board.candidates[c])) {
                            continue;
                        }
                        let exact_base: Vec<usize> = corners
                            .iter()
                            .copied()
                            .filter(|&c| board.candidates[c] == *base_set)
                            .collect();
                        let roof: Vec<usize> = corners
                            .iter()
                            .copied()
                            .filter(|&c| board.candidates[c] != *base_set)
                            .collect();

                        // Type 1: 3 exact base corners, 1 roof corner
                        if exact_base.len() == 3 && roof.len() == 1 {
                            let target = roof[0];
                            let elims: Vec<CandidateElimination> = base_set
                                .iter()
                                .map(|sym| CandidateElimination {
                                    cell: target,
                                    symbol: sym,
                                })
                                .collect();
                            let (tier, weight) = TechniqueKind::XyWing.weight();
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::XyWing,
                                tier,
                                weight: weight + 10,
                                placements: Vec::new(),
                                eliminations: elims,
                                highlight_cells: corners.to_vec(),
                                highlight_houses: Vec::new(),
                                links: Vec::new(),
                                explanation: format!(
                                    "Unique Rectangle (Type 1, uniqueness assumption): three corners {} lock deadly pair {:?}, eliminating those digits from {}.",
                                    board.format_cells(&exact_base),
                                    base_set.to_vec(),
                                    board.format_cell(target)
                                ),
                            });
                        }

                        // Type 2: 2 exact base corners, 2 roof corners sharing one extra symbol `x`
                        if exact_base.len() == 2 && roof.len() == 2 {
                            if board.candidates[roof[0]] == board.candidates[roof[1]]
                                && board.candidates[roof[0]].len() == 3
                            {
                                let mut extra = board.candidates[roof[0]].clone();
                                extra.remove_all(base_set);
                                if let Some(x) = extra.as_singleton() {
                                    let elims: Vec<CandidateElimination> = (0..board.cell_count)
                                        .filter(|&c| {
                                            !corners.contains(&c)
                                                && board.grid[c] == 0
                                                && board.candidates[c].contains(x)
                                                && board.are_peers(graph, c, roof[0])
                                                && board.are_peers(graph, c, roof[1])
                                        })
                                        .map(|c| CandidateElimination { cell: c, symbol: x })
                                        .collect();
                                    if !elims.is_empty() {
                                        let (tier, weight) = TechniqueKind::XyWing.weight();
                                        return Some(DeductionStep {
                                            step_index: step_idx,
                                            technique: TechniqueKind::XyWing,
                                            tier,
                                            weight: weight + 15,
                                            placements: Vec::new(),
                                            eliminations: elims,
                                            highlight_cells: corners.to_vec(),
                                            highlight_houses: Vec::new(),
                                            links: Vec::new(),
                                            explanation: format!(
                                                "Unique Rectangle (Type 2, uniqueness assumption): roof cells {} must hold {x} to avoid a deadly rectangle, eliminating {x} from common peers.",
                                                board.format_cells(&roof)
                                            ),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// Finds BUG+1 (Bivalue Universal Grave + 1): every open cell has 2 candidates except
/// a single trivalue cell `{a,b,c}`; the candidate appearing 3 times in its houses must be placed.
pub fn find_bug_plus_one(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let mut trivalue_cell: Option<usize> = None;
    for c in 0..board.cell_count {
        if board.grid[c] != 0 {
            continue;
        }
        let len = board.candidates[c].len();
        if len == 2 {
            continue;
        }
        if len == 3 && trivalue_cell.is_none() {
            trivalue_cell = Some(c);
        } else {
            return None;
        }
    }

    let cell = trivalue_cell?;
    for sym in board.candidates[cell].iter() {
        let mut odd_house_count = 0usize;
        for &hid in &graph.cell_membership[cell].houses {
            let house = &graph.houses[hid];
            if !house.is_full_alphabet {
                continue;
            }
            let cnt = house
                .cells
                .iter()
                .filter(|&&hc| board.grid[hc] == 0 && board.candidates[hc].contains(sym))
                .count();
            if cnt == 3 {
                odd_house_count += 1;
            }
        }
        if odd_house_count >= 1 {
            let (tier, weight) = TechniqueKind::XyWing.weight();
            let _ = CandidateSet::empty(board.size);
            return Some(DeductionStep {
                step_index: step_idx,
                technique: TechniqueKind::XyWing,
                tier,
                weight: weight + 12,
                placements: vec![CellPlacement { cell, symbol: sym }],
                eliminations: Vec::new(),
                highlight_cells: vec![cell],
                highlight_houses: Vec::new(),
                links: Vec::new(),
                explanation: format!(
                    "BUG+1 (uniqueness assumption): {} is the sole non-bivalue cell; placing {sym} avoids a Bivalue Universal Grave deadly pattern.",
                    board.format_cell(cell)
                ),
            });
        }
    }
    None
}
