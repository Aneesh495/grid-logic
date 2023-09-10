//! Advanced Killer Sudoku human deductions: mandatory-digit house locking and 2-house sum differences.

use crate::model::{CandidateElimination, DeductionStep, TechniqueKind, TutorBoard};
use gl_core::{ArithmeticConstraint, CandidateSet, HouseKind, RuleGraph};
use std::collections::HashSet;

/// Finds Killer Locked Digits: if every feasible assignment to a distinct killer cage `K`
/// must contain symbol `d`, and `K` is completely contained inside a full house `H`,
/// then `d` is eliminated from all cells of `H` outside `K`.
pub fn find_killer_locked_digits(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    if size > 25 {
        return None;
    }

    for arith in &graph.arithmetic_constraints {
        let ArithmeticConstraint::KillerSum {
            id,
            cells,
            target,
            distinct: true,
        } = arith
        else {
            continue;
        };
        if cells.len() < 2 || cells.len() > 6 {
            continue;
        }

        // Compute intersection of symbol sets across all feasible combinations of this cage
        let domains: Vec<Vec<u16>> = cells.iter().map(|&c| board.candidates[c].to_vec()).collect();
        let mut mandatory = CandidateSet::full(size);
        let mut found_any = false;
        let mut curr = Vec::with_capacity(cells.len());

        fn dfs(
            idx: usize,
            rem: i64,
            used: u32,
            domains: &[Vec<u16>],
            size: usize,
            curr: &mut Vec<u16>,
            mandatory: &mut CandidateSet,
            found_any: &mut bool,
        ) {
            if idx == domains.len() {
                if rem == 0 {
                    let mut set = CandidateSet::empty(size);
                    for &v in curr.iter() {
                        set.insert(v);
                    }
                    if !*found_any {
                        *mandatory = set;
                        *found_any = true;
                    } else {
                        mandatory.intersect_with(&set);
                    }
                }
                return;
            }
            if rem <= 0 {
                return;
            }
            for &v in &domains[idx] {
                let bit = 1u32 << (v - 1);
                if (used & bit) != 0 || (v as i64) > rem {
                    continue;
                }
                curr.push(v);
                dfs(
                    idx + 1,
                    rem - v as i64,
                    used | bit,
                    domains,
                    size,
                    curr,
                    mandatory,
                    found_any,
                );
                curr.pop();
            }
        }

        dfs(
            0,
            *target as i64,
            0,
            &domains,
            size,
            &mut curr,
            &mut mandatory,
            &mut found_any,
        );
        if !found_any || mandatory.is_empty() {
            continue;
        }

        for house in graph.full_houses() {
            if !cells.iter().all(|c| house.cells.contains(c)) {
                continue;
            }
            let mut elims = Vec::new();
            let mut locked_syms = Vec::new();
            for sym in mandatory.iter() {
                let mut hit = false;
                for &other in &house.cells {
                    if !cells.contains(&other)
                        && board.grid[other] == 0
                        && board.candidates[other].contains(sym)
                    {
                        elims.push(CandidateElimination {
                            cell: other,
                            symbol: sym,
                        });
                        hit = true;
                    }
                }
                if hit {
                    locked_syms.push(sym);
                }
            }
            if !elims.is_empty() {
                let (tier, weight) = TechniqueKind::KillerInniesOuties.weight();
                return Some(DeductionStep {
                    step_index: step_idx,
                    technique: TechniqueKind::KillerInniesOuties,
                    tier,
                    weight: weight + 4,
                    placements: Vec::new(),
                    eliminations: elims,
                    highlight_cells: cells.clone(),
                    highlight_houses: vec![house.label.clone(), format!("Cage {id}")],
                    links: Vec::new(),
                    explanation: format!(
                        "Killer Locked Digits in Cage {id} ({target}): every feasible sum requires {:?}, locking those digits out of other cells in {}.",
                        locked_syms, house.label
                    ),
                });
            }
        }
    }
    None
}

/// Multi-house Killer 2-Row / 2-Column Innie difference (`2 * house_sum` rule).
pub fn find_killer_two_house_innie(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    let two_house_sum = (2 * size * (size + 1) / 2) as i64;
    let cages: Vec<(&String, &Vec<usize>, u32)> = graph
        .arithmetic_constraints
        .iter()
        .filter_map(|a| match a {
            ArithmeticConstraint::KillerSum {
                id, cells, target, ..
            } => Some((id, cells, *target)),
            _ => None,
        })
        .collect();
    if cages.is_empty() {
        return None;
    }
    let mut cell_to_cage: Vec<Option<usize>> = vec![None; board.cell_count];
    for (ci, (_, cells, _)) in cages.iter().enumerate() {
        for &c in *cells {
            if cell_to_cage[c].is_some() {
                return None;
            }
            cell_to_cage[c] = Some(ci);
        }
    }

    for kind in [HouseKind::Row, HouseKind::Column] {
        let lines: Vec<&gl_core::House> =
            graph.full_houses().filter(|h| h.kind == kind).collect();
        for pair in lines.windows(2) {
            let union_cells: HashSet<usize> = pair[0]
                .cells
                .iter()
                .chain(pair[1].cells.iter())
                .copied()
                .collect();
            let mut inside_sum = 0i64;
            let mut covered = HashSet::new();
            for &c in &union_cells {
                if let Some(ci) = cell_to_cage[c] {
                    if cages[ci].1.iter().all(|cc| union_cells.contains(cc)) && !covered.contains(&c)
                    {
                        inside_sum += cages[ci].2 as i64;
                        for &cc in cages[ci].1 {
                            covered.insert(cc);
                        }
                    }
                }
            }
            let uncovered: Vec<usize> = union_cells
                .iter()
                .copied()
                .filter(|c| !covered.contains(c))
                .collect();
            if uncovered.len() == 1 {
                let innie = uncovered[0];
                if board.grid[innie] == 0 {
                    let val = two_house_sum - inside_sum;
                    if val >= 1 && val <= size as i64 {
                        let v16 = val as u16;
                        let elims: Vec<CandidateElimination> = board.candidates[innie]
                            .iter()
                            .filter(|&s| s != v16)
                            .map(|s| CandidateElimination {
                                cell: innie,
                                symbol: s,
                            })
                            .collect();
                        if !elims.is_empty() {
                            let (tier, weight) = TechniqueKind::KillerInniesOuties.weight();
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::KillerInniesOuties,
                                tier,
                                weight: weight + 6,
                                placements: Vec::new(),
                                eliminations: elims,
                                highlight_cells: vec![innie],
                                highlight_houses: vec![pair[0].label.clone(), pair[1].label.clone()],
                                links: Vec::new(),
                                explanation: format!(
                                    "Two-House Killer Innie across {} + {}: sum difference {} - {inside_sum} forces {} = {v16}.",
                                    pair[0].label,
                                    pair[1].label,
                                    two_house_sum,
                                    board.format_cell(innie)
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
