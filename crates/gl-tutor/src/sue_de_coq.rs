//! Sue de Coq (two-sector disjoint subset) and Finned Swordfish human deductions.

use crate::model::{CandidateElimination, DeductionStep, TechniqueKind, TutorBoard};
use gl_core::{CandidateSet, HouseKind, RuleGraph};

/// Finds a Sue de Coq pattern at the intersection of a line (row/col) and a block/region:
/// `I` (2 or 3 intersection cells) has candidate union `C` of size `|I| + 2` (or `+ 3`),
/// partitioned by a disjoint subset `L` in the rest of the line and `B` in the rest of the box
/// such that `|L| + |B| + |I| == |C_L union C_B union C_I|` with no extra symbols, eliminating
/// `C_L` from the rest of the line and `C_B` from the rest of the box.
pub fn find_sue_de_coq(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    if board.size > 12 {
        return None;
    }

    let lines: Vec<&gl_core::House> = graph
        .full_houses()
        .filter(|h| matches!(h.kind, HouseKind::Row | HouseKind::Column))
        .collect();
    let boxes: Vec<&gl_core::House> = graph
        .full_houses()
        .filter(|h| matches!(h.kind, HouseKind::Block | HouseKind::JigsawRegion))
        .collect();

    for line in &lines {
        for bx in &boxes {
            let inter: Vec<usize> = line
                .cells
                .iter()
                .copied()
                .filter(|c| bx.cells.contains(c) && board.grid[*c] == 0)
                .collect();
            if inter.len() < 2 || inter.len() > 3 {
                continue;
            }
            let mut c_inter = CandidateSet::empty(board.size);
            for &c in &inter {
                c_inter.union_with(&board.candidates[c]);
            }
            if c_inter.len() < inter.len() + 2 {
                continue;
            }

            let line_rest: Vec<usize> = line
                .cells
                .iter()
                .copied()
                .filter(|c| !bx.cells.contains(c) && board.grid[*c] == 0 && board.candidates[*c].len() >= 2)
                .collect();
            let box_rest: Vec<usize> = bx
                .cells
                .iter()
                .copied()
                .filter(|c| !line.cells.contains(c) && board.grid[*c] == 0 && board.candidates[*c].len() >= 2)
                .collect();

            // Check 1-cell or 2-cell subsets in line_rest + box_rest
            for &lc in &line_rest {
                let c_l = &board.candidates[lc];
                if !c_l.is_subset_of(&c_inter) {
                    continue;
                }
                for &bc in &box_rest {
                    let c_b = &board.candidates[bc];
                    if !c_b.is_subset_of(&c_inter) || c_l.intersects(c_b) {
                        continue;
                    }
                    let mut combined = c_l.clone();
                    combined.union_with(c_b);
                    if combined.len() == inter.len() + 2 && c_inter == combined {
                        // Valid Sue de Coq! Eliminate c_l from line_rest\{lc} and c_b from box_rest\{bc}
                        let mut elims = Vec::new();
                        for &other in &line.cells {
                            if !bx.cells.contains(&other) && other != lc && board.grid[other] == 0 {
                                for sym in c_l.iter() {
                                    if board.candidates[other].contains(sym) {
                                        elims.push(CandidateElimination { cell: other, symbol: sym });
                                    }
                                }
                            }
                        }
                        for &other in &bx.cells {
                            if !line.cells.contains(&other) && other != bc && board.grid[other] == 0 {
                                for sym in c_b.iter() {
                                    if board.candidates[other].contains(sym) {
                                        elims.push(CandidateElimination { cell: other, symbol: sym });
                                    }
                                }
                            }
                        }
                        if !elims.is_empty() {
                            let (tier, weight) = TechniqueKind::XyChain.weight();
                            let mut hl = inter.clone();
                            hl.push(lc);
                            hl.push(bc);
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::XyChain,
                                tier,
                                weight: weight + 25,
                                placements: Vec::new(),
                                eliminations: elims,
                                highlight_cells: hl,
                                highlight_houses: vec![line.label.clone(), bx.label.clone()],
                                links: Vec::new(),
                                explanation: format!(
                                    "Sue de Coq at {} x {}: intersection {} plus wing cells {} and {} lock disjoint candidate sets across both sectors.",
                                    line.label,
                                    bx.label,
                                    board.format_cells(&inter),
                                    board.format_cell(lc),
                                    board.format_cell(bc)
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
