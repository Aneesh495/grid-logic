//! Empty Rectangle and Grouped Box-Line Link deductions.

use crate::model::{CandidateElimination, DeductionStep, InferenceLink, TechniqueKind, TutorBoard};
use gl_core::{HouseKind, RuleGraph};

/// Finds an Empty Rectangle deduction on a single digit `sym`:
/// Inside a Box/Region `B`, all candidates of `sym` fall within one Row `r_box` union one Col `c_box`.
/// If a conjugate pair `(p_in_line, p_out)` in the perpendicular line sees `B` along `r_box` (at `p_in_line`),
/// then `sym` can be eliminated from the cell at `(p_out_coord, c_box)`!
pub fn find_empty_rectangle(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    if size < 6 {
        return None;
    }

    for bx in graph.full_houses() {
        if bx.kind != HouseKind::Block {
            continue;
        }
        for sym in 1..=(size as u16) {
            let cells: Vec<usize> = bx
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if cells.len() < 2 || cells.len() > size {
                continue;
            }

            // Try each (row, col) intersection inside this box as an Empty Rectangle hinge
            let mut rows_in_box: Vec<usize> = cells.iter().map(|&c| c / size).collect();
            rows_in_box.sort_unstable();
            rows_in_box.dedup();
            let mut cols_in_box: Vec<usize> = cells.iter().map(|&c| c % size).collect();
            cols_in_box.sort_unstable();
            cols_in_box.dedup();

            for &er_row in &rows_in_box {
                for &er_col in &cols_in_box {
                    if !cells
                        .iter()
                        .all(|&c| (c / size) == er_row || (c % size) == er_col)
                    {
                        continue;
                    }
                    // Must actually have at least 1 cell in er_row\er_col and 1 in er_col\er_row
                    let has_r = cells.iter().any(|&c| (c / size) == er_row && (c % size) != er_col);
                    let has_c = cells.iter().any(|&c| (c % size) == er_col && (c / size) != er_row);
                    if !has_r || !has_c {
                        continue;
                    }

                    // Look for a conjugate pair in some Column `c_conj` not passing through bx
                    for c_conj in 0..size {
                        if cols_in_box.contains(&c_conj) {
                            continue;
                        }
                        let holders: Vec<usize> = (0..size)
                            .map(|r| r * size + c_conj)
                            .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                            .collect();
                        if holders.len() != 2 {
                            continue;
                        }
                        for (end_in_er, other_end) in [(holders[0], holders[1]), (holders[1], holders[0])] {
                            if end_in_er / size == er_row {
                                let target = (other_end / size) * size + er_col;
                                if !bx.cells.contains(&target)
                                    && board.grid[target] == 0
                                    && board.candidates[target].contains(sym)
                                {
                                    let (tier, weight) = TechniqueKind::XChain.weight();
                                    let mut hl = cells.clone();
                                    hl.push(end_in_er);
                                    hl.push(other_end);
                                    return Some(DeductionStep {
                                        step_index: step_idx,
                                        technique: TechniqueKind::XChain,
                                        tier,
                                        weight: weight.saturating_sub(15),
                                        placements: Vec::new(),
                                        eliminations: vec![CandidateElimination {
                                            cell: target,
                                            symbol: sym,
                                        }],
                                        highlight_cells: hl,
                                        highlight_houses: vec![bx.label.clone()],
                                        links: vec![InferenceLink {
                                            from_cell: end_in_er,
                                            to_cell: other_end,
                                            symbol: sym,
                                            strong: true,
                                        }],
                                        explanation: format!(
                                            "Empty Rectangle on {sym} in {} (hinge R{}C{}) paired with strong link {}--{} eliminates {sym} from {}.",
                                            bx.label,
                                            er_row + 1,
                                            er_col + 1,
                                            board.format_cell(end_in_er),
                                            board.format_cell(other_end),
                                            board.format_cell(target)
                                        ),
                                    });
                                }
                            }
                        }
                    }

                    // Symmetric check: conjugate pair in some Row `r_conj` not passing through bx
                    for r_conj in 0..size {
                        if rows_in_box.contains(&r_conj) {
                            continue;
                        }
                        let holders: Vec<usize> = (0..size)
                            .map(|c| r_conj * size + c)
                            .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                            .collect();
                        if holders.len() != 2 {
                            continue;
                        }
                        for (end_in_er, other_end) in [(holders[0], holders[1]), (holders[1], holders[0])] {
                            if end_in_er % size == er_col {
                                let target = er_row * size + (other_end % size);
                                if !bx.cells.contains(&target)
                                    && board.grid[target] == 0
                                    && board.candidates[target].contains(sym)
                                {
                                    let (tier, weight) = TechniqueKind::XChain.weight();
                                    let mut hl = cells.clone();
                                    hl.push(end_in_er);
                                    hl.push(other_end);
                                    return Some(DeductionStep {
                                        step_index: step_idx,
                                        technique: TechniqueKind::XChain,
                                        tier,
                                        weight: weight.saturating_sub(15),
                                        placements: Vec::new(),
                                        eliminations: vec![CandidateElimination {
                                            cell: target,
                                            symbol: sym,
                                        }],
                                        highlight_cells: hl,
                                        highlight_houses: vec![bx.label.clone()],
                                        links: vec![InferenceLink {
                                            from_cell: end_in_er,
                                            to_cell: other_end,
                                            symbol: sym,
                                            strong: true,
                                        }],
                                        explanation: format!(
                                            "Empty Rectangle on {sym} in {} (hinge R{}C{}) paired with strong link {}--{} eliminates {sym} from {}.",
                                            bx.label,
                                            er_row + 1,
                                            er_col + 1,
                                            board.format_cell(end_in_er),
                                            board.format_cell(other_end),
                                            board.format_cell(target)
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
    None
}
