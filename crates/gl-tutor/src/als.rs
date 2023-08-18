//! Almost Locked Sets (ALS-XZ) deduction engine.
//!
//! An Almost Locked Set (ALS) of size `k` in a house is a set of `k` open cells whose candidate
//! union contains `k + 1` symbols. Two ALS units `A` and `B` sharing restricted common candidate `X`
//! (all `X` in `A` see all `X` in `B`) and another common symbol `Z` allow eliminating `Z` from
//! any external cell seeing all `Z` in `A` and all `Z` in `B`.

use crate::model::{CandidateElimination, DeductionStep, TechniqueKind, TutorBoard};
use gl_core::{CandidateSet, RuleGraph};

#[derive(Debug, Clone)]
struct AlsUnit {
    house_label: String,
    cells: Vec<usize>,
    union: CandidateSet,
}

/// Finds an ALS-XZ deduction (single restricted common `X` and elimination symbol `Z`).
pub fn find_als_xz(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    if board.size > 12 {
        return None;
    }
    let mut units = Vec::new();
    for house in graph.full_houses() {
        let open: Vec<usize> = house
            .cells
            .iter()
            .copied()
            .filter(|&c| board.grid[c] == 0 && board.candidates[c].len() >= 2)
            .collect();
        // Enumerate subsets of size 1..=3
        for k in 1..=3.min(open.len()) {
            let mut combo = Vec::with_capacity(k);
            collect_als(&open, 0, k, board, &house.label, &mut combo, &mut units);
            if units.len() >= 180 {
                break;
            }
        }
        if units.len() >= 180 {
            break;
        }
    }

    for i in 0..units.len() {
        let a = &units[i];
        for b in units.iter().skip(i + 1) {
            if a.cells.iter().any(|c| b.cells.contains(c)) {
                continue;
            }
            let mut common = a.union.clone();
            common.intersect_with(&b.union);
            if common.len() < 2 {
                continue;
            }

            // Find restricted common candidates X
            let mut rcc = Vec::new();
            for sym in common.iter() {
                let a_cells: Vec<usize> = a
                    .cells
                    .iter()
                    .copied()
                    .filter(|&c| board.candidates[c].contains(sym))
                    .collect();
                let b_cells: Vec<usize> = b
                    .cells
                    .iter()
                    .copied()
                    .filter(|&c| board.candidates[c].contains(sym))
                    .collect();
                let all_see = a_cells
                    .iter()
                    .all(|&ca| b_cells.iter().all(|&cb| board.are_peers(graph, ca, cb)));
                if all_see {
                    rcc.push(sym);
                }
            }
            if rcc.len() != 1 {
                continue;
            }
            let x = rcc[0];

            for z in common.iter() {
                if z == x {
                    continue;
                }
                let az: Vec<usize> = a
                    .cells
                    .iter()
                    .copied()
                    .filter(|&c| board.candidates[c].contains(z))
                    .collect();
                let bz: Vec<usize> = b
                    .cells
                    .iter()
                    .copied()
                    .filter(|&c| board.candidates[c].contains(z))
                    .collect();

                let elims: Vec<CandidateElimination> = (0..board.cell_count)
                    .filter(|&c| {
                        board.grid[c] == 0
                            && board.candidates[c].contains(z)
                            && !a.cells.contains(&c)
                            && !b.cells.contains(&c)
                            && az.iter().all(|&ac| board.are_peers(graph, c, ac))
                            && bz.iter().all(|&bc| board.are_peers(graph, c, bc))
                    })
                    .map(|c| CandidateElimination { cell: c, symbol: z })
                    .collect();

                if !elims.is_empty() {
                    let (tier, weight) = TechniqueKind::XyChain.weight();
                    let mut hl = a.cells.clone();
                    hl.extend(b.cells.iter().copied());
                    return Some(DeductionStep {
                        step_index: step_idx,
                        technique: TechniqueKind::XyChain,
                        tier,
                        weight: weight + 20,
                        placements: Vec::new(),
                        eliminations: elims,
                        highlight_cells: hl,
                        highlight_houses: vec![a.house_label.clone(), b.house_label.clone()],
                        links: Vec::new(),
                        explanation: format!(
                            "ALS-XZ: Almost Locked Sets {} ({}) and {} ({}) share restricted common {x}, eliminating {z} from common peers.",
                            board.format_cells(&a.cells),
                            a.house_label,
                            board.format_cells(&b.cells),
                            b.house_label
                        ),
                    });
                }
            }
        }
    }
    None
}

fn collect_als(
    open: &[usize],
    start: usize,
    k: usize,
    board: &TutorBoard,
    house_label: &str,
    combo: &mut Vec<usize>,
    out: &mut Vec<AlsUnit>,
) {
    if out.len() >= 180 {
        return;
    }
    if combo.len() == k {
        let mut union = CandidateSet::empty(board.size);
        for &c in combo.iter() {
            union.union_with(&board.candidates[c]);
            if union.len() > k + 1 {
                return;
            }
        }
        if union.len() == k + 1 {
            out.push(AlsUnit {
                house_label: house_label.to_string(),
                cells: combo.clone(),
                union,
            });
        }
        return;
    }
    for i in start..open.len() {
        combo.push(open[i]);
        collect_als(open, i + 1, k, board, house_label, combo, out);
        combo.pop();
    }
}
