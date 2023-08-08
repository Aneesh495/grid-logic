//! Variant-specific human deductions: Killer combinations, Innies/Outies sum differences,
//! Thermometer monotonicity bounds, Arrow bounds, and Anti-Knight locked eliminations.

use crate::model::{CandidateElimination, DeductionStep, TechniqueKind, TutorBoard};
use gl_core::{ArithmeticConstraint, CandidateSet, InequalityEdge, RuleGraph};
use std::collections::HashSet;

/// Strict monotonicity bounds along thermometers (`grid[low] < grid[high]`).
pub fn find_thermometer_bounds(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let mut elims = Vec::new();
    let mut touched_cells = Vec::new();

    for edge in &graph.inequality_edges {
        if let InequalityEdge::StrictLess { low, high } = *edge {
            let min_low = board.candidates[low].first()?;
            let max_high = board.candidates[high].last()?;

            for sym in board.candidates[low].iter() {
                if sym >= max_high {
                    elims.push(CandidateElimination {
                        cell: low,
                        symbol: sym,
                    });
                    if !touched_cells.contains(&low) {
                        touched_cells.push(low);
                    }
                }
            }
            for sym in board.candidates[high].iter() {
                if sym <= min_low {
                    elims.push(CandidateElimination {
                        cell: high,
                        symbol: sym,
                    });
                    if !touched_cells.contains(&high) {
                        touched_cells.push(high);
                    }
                }
            }
            if !elims.is_empty() {
                if !touched_cells.contains(&low) {
                    touched_cells.push(low);
                }
                if !touched_cells.contains(&high) {
                    touched_cells.push(high);
                }
                break;
            }
        }
    }

    if elims.is_empty() {
        return None;
    }

    let (tier, weight) = TechniqueKind::ThermometerBounds.weight();
    Some(DeductionStep {
        step_index: step_idx,
        technique: TechniqueKind::ThermometerBounds,
        tier,
        weight,
        placements: Vec::new(),
        eliminations: elims,
        highlight_cells: touched_cells.clone(),
        highlight_houses: Vec::new(),
        links: Vec::new(),
        explanation: format!(
            "Thermometer Monotonicity: strict increase along {} prunes impossible endpoint candidates.",
            board.format_cells(&touched_cells)
        ),
    })
}

/// Arrow bulb/shaft sum bounds pruning.
pub fn find_arrow_bounds(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    for arith in &graph.arithmetic_constraints {
        if let ArithmeticConstraint::ArrowSum {
            id,
            bulb_cells,
            shaft_cells,
            base_size_pill,
        } = arith
        {
            let radix = if *base_size_pill || size > 9 {
                size as u32
            } else {
                10u32
            };
            let mut shaft_min = 0u32;
            let mut shaft_max = 0u32;
            let mut s_mins = Vec::with_capacity(shaft_cells.len());
            let mut s_maxs = Vec::with_capacity(shaft_cells.len());
            for &sc in shaft_cells {
                let lo = board.candidates[sc].first()? as u32;
                let hi = board.candidates[sc].last()? as u32;
                s_mins.push(lo);
                s_maxs.push(hi);
                shaft_min += lo;
                shaft_max += hi;
            }

            let mut elims = Vec::new();
            let (bulb_min, bulb_max) = if bulb_cells.len() == 1 {
                let b = bulb_cells[0];
                let mut b_min = u32::MAX;
                let mut b_max = 0u32;
                for sym in board.candidates[b].iter() {
                    let v = sym as u32;
                    if v < shaft_min || v > shaft_max {
                        elims.push(CandidateElimination { cell: b, symbol: sym });
                    } else {
                        b_min = b_min.min(v);
                        b_max = b_max.max(v);
                    }
                }
                (b_min, b_max)
            } else {
                let (b0, b1) = (bulb_cells[0], bulb_cells[1]);
                let mut ok0 = CandidateSet::empty(size);
                let mut ok1 = CandidateSet::empty(size);
                let mut b_min = u32::MAX;
                let mut b_max = 0u32;
                for d0 in board.candidates[b0].iter() {
                    for d1 in board.candidates[b1].iter() {
                        let v = (d0 as u32) * radix + (d1 as u32);
                        if v >= shaft_min && v <= shaft_max {
                            ok0.insert(d0);
                            ok1.insert(d1);
                            b_min = b_min.min(v);
                            b_max = b_max.max(v);
                        }
                    }
                }
                for sym in board.candidates[b0].iter() {
                    if !ok0.contains(sym) {
                        elims.push(CandidateElimination { cell: b0, symbol: sym });
                    }
                }
                for sym in board.candidates[b1].iter() {
                    if !ok1.contains(sym) {
                        elims.push(CandidateElimination { cell: b1, symbol: sym });
                    }
                }
                (b_min, b_max)
            };

            if bulb_min <= bulb_max {
                for (i, &sc) in shaft_cells.iter().enumerate() {
                    let o_min = shaft_min - s_mins[i];
                    let o_max = shaft_max - s_maxs[i];
                    let lo = bulb_min.saturating_sub(o_max);
                    let hi = bulb_max.saturating_sub(o_min);
                    for sym in board.candidates[sc].iter() {
                        if (sym as u32) < lo || (sym as u32) > hi {
                            elims.push(CandidateElimination { cell: sc, symbol: sym });
                        }
                    }
                }
            }

            if !elims.is_empty() {
                let (tier, weight) = TechniqueKind::ArrowBounds.weight();
                let hl: Vec<usize> = bulb_cells
                    .iter()
                    .chain(shaft_cells.iter())
                    .copied()
                    .collect();
                return Some(DeductionStep {
                    step_index: step_idx,
                    technique: TechniqueKind::ArrowBounds,
                    tier,
                    weight,
                    placements: Vec::new(),
                    eliminations: elims,
                    highlight_cells: hl,
                    highlight_houses: vec![format!("Arrow {id}")],
                    links: Vec::new(),
                    explanation: format!(
                        "Arrow Sum Bounds ({id}): comparing bulb range [{bulb_min}, {bulb_max}] against shaft sum range [{shaft_min}, {shaft_max}] eliminates impossible digits."
                    ),
                });
            }
        }
    }
    None
}

/// Killer cage combination filtering: eliminates candidates that cannot participate in any valid
/// cage assignment consistent with current domains and cage distinctness.
pub fn find_killer_combination(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    for arith in &graph.arithmetic_constraints {
        if let ArithmeticConstraint::KillerSum {
            id,
            cells,
            target,
            distinct,
        } = arith
        {
            if cells.len() > 8 || size > 25 {
                continue;
            }
            let k = cells.len();
            let domains: Vec<Vec<u16>> = cells.iter().map(|&c| board.candidates[c].to_vec()).collect();
            let mut suffix_min = vec![0u32; k + 1];
            let mut suffix_max = vec![0u32; k + 1];
            for i in (0..k).rev() {
                suffix_min[i] = suffix_min[i + 1] + *domains[i].first()? as u32;
                suffix_max[i] = suffix_max[i + 1] + *domains[i].last()? as u32;
            }

            let mut allowed = vec![CandidateSet::empty(size); k];
            let mut curr = Vec::with_capacity(k);

            #[allow(clippy::too_many_arguments)]
            fn dfs(
                idx: usize,
                rem: i64,
                used: u32,
                distinct: bool,
                domains: &[Vec<u16>],
                smin: &[u32],
                smax: &[u32],
                curr: &mut Vec<u16>,
                allowed: &mut [CandidateSet],
            ) {
                if idx == domains.len() {
                    if rem == 0 {
                        for (p, &v) in curr.iter().enumerate() {
                            allowed[p].insert(v);
                        }
                    }
                    return;
                }
                if rem < smin[idx] as i64 || rem > smax[idx] as i64 {
                    return;
                }
                for &v in &domains[idx] {
                    let bit = 1u32 << (v - 1);
                    if distinct && (used & bit) != 0 {
                        continue;
                    }
                    let nr = rem - v as i64;
                    if nr < smin[idx + 1] as i64 || nr > smax[idx + 1] as i64 {
                        continue;
                    }
                    curr.push(v);
                    dfs(
                        idx + 1,
                        nr,
                        used | bit,
                        distinct,
                        domains,
                        smin,
                        smax,
                        curr,
                        allowed,
                    );
                    curr.pop();
                }
            }

            dfs(
                0,
                *target as i64,
                0,
                *distinct,
                &domains,
                &suffix_min,
                &suffix_max,
                &mut curr,
                &mut allowed,
            );

            let mut elims = Vec::new();
            for (i, &c) in cells.iter().enumerate() {
                if board.grid[c] != 0 {
                    continue;
                }
                for sym in board.candidates[c].iter() {
                    if !allowed[i].contains(sym) {
                        elims.push(CandidateElimination { cell: c, symbol: sym });
                    }
                }
            }
            if !elims.is_empty() {
                let (tier, weight) = TechniqueKind::KillerCombination.weight();
                return Some(DeductionStep {
                    step_index: step_idx,
                    technique: TechniqueKind::KillerCombination,
                    tier,
                    weight,
                    placements: Vec::new(),
                    eliminations: elims,
                    highlight_cells: cells.clone(),
                    highlight_houses: vec![format!("Cage {id} ({target})")],
                    links: Vec::new(),
                    explanation: format!(
                        "Killer Cage Combination Filter ({id}, sum {target}): only candidates appearing in feasible cage sums remain."
                    ),
                });
            }
        }
    }
    None
}

/// Killer Innies / Outies (house-sum 45-rule difference):
/// Checks when a full house has all cells except one covered by complete cages inside the house
/// (1-cell Innie), or has one cage extending outside by 1 cell (1-cell Outie).
pub fn find_killer_innies_outies(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    if graph.arithmetic_constraints.is_empty() {
        return None;
    }
    let size = board.size;
    let house_sum = (size * (size + 1) / 2) as i64;

    // Collect killer cages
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

    // Ensure cages are non-overlapping on cells before applying sum-difference rule
    let mut cell_to_cage: Vec<Option<usize>> = vec![None; board.cell_count];
    for (ci, (_, cells, _)) in cages.iter().enumerate() {
        for &c in *cells {
            if cell_to_cage[c].is_some() {
                return None; // Overlapping cages disable simple partition sum-difference
            }
            cell_to_cage[c] = Some(ci);
        }
    }

    for house in graph.full_houses() {
        let house_set: HashSet<usize> = house.cells.iter().copied().collect();
        let mut inside_cage_sum: i64 = 0;
        let mut covered_cells: HashSet<usize> = HashSet::new();
        let mut partial_cages: Vec<usize> = Vec::new();

        for &c in &house.cells {
            if let Some(ci) = cell_to_cage[c] {
                let cage_cells = cages[ci].1;
                if cage_cells.iter().all(|cc| house_set.contains(cc)) {
                    if !covered_cells.contains(&c) {
                        inside_cage_sum += cages[ci].2 as i64;
                        for &cc in cage_cells {
                            covered_cells.insert(cc);
                        }
                    }
                } else if !partial_cages.contains(&ci) {
                    partial_cages.push(ci);
                }
            }
        }

        // Case A: Single uncovered/innie cell inside house (all other house cells covered by complete cages)
        let uncovered: Vec<usize> = house
            .cells
            .iter()
            .copied()
            .filter(|c| !covered_cells.contains(c))
            .collect();
        if uncovered.len() == 1 {
            let innie = uncovered[0];
            if board.grid[innie] == 0 {
                let exact_val = house_sum - inside_cage_sum;
                if exact_val >= 1 && exact_val <= size as i64 {
                    let exact_u16 = exact_val as u16;
                    let elims: Vec<CandidateElimination> = board.candidates[innie]
                        .iter()
                        .filter(|&s| s != exact_u16)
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
                            weight,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: vec![innie],
                            highlight_houses: vec![house.label.clone()],
                            links: Vec::new(),
                            explanation: format!(
                                "Killer Innie in {}: complete cages inside {} sum to {inside_cage_sum} out of {house_sum}, forcing {} = {exact_u16}.",
                                house.label,
                                house.label,
                                board.format_cell(innie)
                            ),
                        });
                    }
                }
            }
        }

        // Case B: All house cells covered by complete cages EXCEPT one cage that sticks out by 1 outie cell
        if partial_cages.len() == 1 {
            let ci = partial_cages[0];
            let (cid, ccells, ctarget) = cages[ci];
            let outside: Vec<usize> = ccells
                .iter()
                .copied()
                .filter(|c| !house_set.contains(c))
                .collect();
            let all_other_covered = house
                .cells
                .iter()
                .all(|c| covered_cells.contains(c) || ccells.contains(c));
            if all_other_covered && outside.len() == 1 {
                let outie = outside[0];
                if board.grid[outie] == 0 {
                    let exact_val = (inside_cage_sum + ctarget as i64) - house_sum;
                    if exact_val >= 1 && exact_val <= size as i64 {
                        let exact_u16 = exact_val as u16;
                        let elims: Vec<CandidateElimination> = board.candidates[outie]
                            .iter()
                            .filter(|&s| s != exact_u16)
                            .map(|s| CandidateElimination {
                                cell: outie,
                                symbol: s,
                            })
                            .collect();
                        if !elims.is_empty() {
                            let (tier, weight) = TechniqueKind::KillerInniesOuties.weight();
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::KillerInniesOuties,
                                tier,
                                weight,
                                placements: Vec::new(),
                                eliminations: elims,
                                highlight_cells: vec![outie],
                                highlight_houses: vec![house.label.clone(), format!("Cage {cid}")],
                                links: Vec::new(),
                                explanation: format!(
                                    "Killer Outie from {} via cage {cid}: total sum {inside_cage_sum}+{ctarget} minus house sum {house_sum} forces {} = {exact_u16}.",
                                    house.label,
                                    board.format_cell(outie)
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

/// Anti-Knight Locked Elimination: if every candidate of `sym` in a full house sees cell `p`
/// via knight move (or house peer), `sym` can be eliminated from `p`.
pub fn find_anti_knight_locked(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    if graph.cell_membership.iter().all(|m| m.anti_knight_peers.is_empty()) {
        return None;
    }

    for house in graph.full_houses() {
        for sym in 1..=(board.size as u16) {
            let holders: Vec<usize> = house
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if holders.len() < 2 {
                continue;
            }
            let elims: Vec<CandidateElimination> = (0..board.cell_count)
                .filter(|&c| {
                    board.grid[c] == 0
                        && board.candidates[c].contains(sym)
                        && !holders.contains(&c)
                        && holders.iter().all(|&h| board.are_peers(graph, c, h))
                        && holders
                            .iter()
                            .any(|&h| graph.cell_membership[c].anti_knight_peers.contains(&h))
                })
                .map(|c| CandidateElimination { cell: c, symbol: sym })
                .collect();
            if !elims.is_empty() {
                let (tier, weight) = TechniqueKind::AntiKnightLocked.weight();
                return Some(DeductionStep {
                    step_index: step_idx,
                    technique: TechniqueKind::AntiKnightLocked,
                    tier,
                    weight,
                    placements: Vec::new(),
                    eliminations: elims,
                    highlight_cells: holders.clone(),
                    highlight_houses: vec![house.label.clone()],
                    links: Vec::new(),
                    explanation: format!(
                        "Anti-Knight Locked Elimination in {}: all {sym} candidates ({}) attack the target cell(s) via knight/house peers.",
                        house.label,
                        board.format_cells(&holders)
                    ),
                });
            }
        }
    }
    None
}
