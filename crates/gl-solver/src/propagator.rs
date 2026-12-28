//! Domain propagation across houses, anti-knight edges, killer cages, thermometers, and arrows.

use crate::trail::TrailState;
use gl_core::{
    ArithmeticConstraint, BudgetGuard, CandidateSet, InequalityEdge, RuleGraph, TerminationReason,
};

/// Outcome of running constraint propagation to a fixpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropOutcome {
    Fixpoint,
    Conflict { cell: Option<usize> },
    Stopped(TerminationReason),
}

/// Propagates all rule-graph constraints on `state` until a fixpoint, conflict, or budget stop.
pub fn propagate_to_fixpoint(
    state: &mut TrailState,
    graph: &RuleGraph,
    guard: &mut BudgetGuard,
) -> PropOutcome {
    let size = graph.size;
    let mut dirty_houses = vec![true; graph.houses.len()];
    let mut dirty_arith = vec![true; graph.arithmetic_constraints.len()];

    loop {
        if let Some(reason) = guard.check() {
            return PropOutcome::Stopped(reason);
        }

        let mut progressed = false;

        // 1. Promote naked singles from narrowed cells
        let narrowed = std::mem::take(&mut state.newly_narrowed);
        for cell in narrowed {
            if state.assigned[cell] == 0 {
                let len = state.domains[cell].len();
                if len == 0 {
                    return PropOutcome::Conflict { cell: Some(cell) };
                }
                if len == 1 {
                    let sym = state.domains[cell].first().unwrap();
                    if !state.assign(cell, sym) {
                        return PropOutcome::Conflict { cell: Some(cell) };
                    }
                    progressed = true;
                }
            }
            for &h_id in &graph.cell_membership[cell].houses {
                dirty_houses[h_id] = true;
            }
            for &k_id in &graph.cell_membership[cell].killer_indices {
                dirty_arith[k_id] = true;
            }
            for &a_id in &graph.cell_membership[cell].arrow_indices {
                dirty_arith[a_id] = true;
            }
        }

        // 2. Peer elimination for newly assigned cells
        let assigned_queue = std::mem::take(&mut state.newly_assigned);
        for cell in assigned_queue {
            let val = state.assigned[cell];
            if val == 0 {
                continue;
            }
            guard.propagations += 1;
            for &peer in &graph.cell_membership[cell].all_inequality_peers {
                if state.assigned[peer] == val {
                    return PropOutcome::Conflict { cell: Some(peer) };
                }
                match state.eliminate(peer, val) {
                    Ok(true) => {
                        progressed = true;
                        for &h_id in &graph.cell_membership[peer].houses {
                            dirty_houses[h_id] = true;
                        }
                        for &k_id in &graph.cell_membership[peer].killer_indices {
                            dirty_arith[k_id] = true;
                        }
                        for &a_id in &graph.cell_membership[peer].arrow_indices {
                            dirty_arith[a_id] = true;
                        }
                    }
                    Ok(false) => {}
                    Err(()) => return PropOutcome::Conflict { cell: Some(peer) },
                }
            }
            for &h_id in &graph.cell_membership[cell].houses {
                dirty_houses[h_id] = true;
            }
            for &k_id in &graph.cell_membership[cell].killer_indices {
                dirty_arith[k_id] = true;
            }
            for &a_id in &graph.cell_membership[cell].arrow_indices {
                dirty_arith[a_id] = true;
            }
        }

        // 3. Hidden singles on full-alphabet houses
        for (h_id, house) in graph.houses.iter().enumerate() {
            if !dirty_houses[h_id] {
                continue;
            }
            dirty_houses[h_id] = false;
            if !house.is_full_alphabet {
                continue;
            }
            // Count occurrences of each symbol in the house
            let mut counts = vec![0u16; size + 1];
            let mut last_cell = vec![0usize; size + 1];
            let mut assigned_mask = CandidateSet::empty(size);
            for &c in &house.cells {
                let a = state.assigned[c];
                if a != 0 {
                    if assigned_mask.contains(a) {
                        return PropOutcome::Conflict { cell: Some(c) };
                    }
                    assigned_mask.insert(a);
                }
                for sym in state.domains[c].iter() {
                    let s = sym as usize;
                    counts[s] += 1;
                    last_cell[s] = c;
                }
            }
            for sym in 1..=size {
                if counts[sym] == 0 {
                    return PropOutcome::Conflict { cell: None };
                }
                if counts[sym] == 1 {
                    let target = last_cell[sym];
                    if state.assigned[target] == 0 {
                        guard.propagations += 1;
                        if !state.assign(target, sym as u16) {
                            return PropOutcome::Conflict {
                                cell: Some(target),
                            };
                        }
                        progressed = true;
                    }
                }
            }
        }

        // 4. Strict monotonicity along thermometer edges
        for edge in &graph.inequality_edges {
            if let InequalityEdge::StrictLess { low, high } = *edge {
                let Some(min_low) = state.domains[low].first() else {
                    return PropOutcome::Conflict { cell: Some(low) };
                };
                let Some(max_high) = state.domains[high].last() else {
                    return PropOutcome::Conflict { cell: Some(high) };
                };
                if min_low >= max_high {
                    return PropOutcome::Conflict { cell: Some(low) };
                }
                // Remove values >= max_high from low
                let mut low_changed = false;
                let low_vals: Vec<u16> = state.domains[low]
                    .iter()
                    .filter(|&v| v >= max_high)
                    .collect();
                for v in low_vals {
                    match state.eliminate(low, v) {
                        Ok(true) => low_changed = true,
                        Ok(false) => {}
                        Err(()) => return PropOutcome::Conflict { cell: Some(low) },
                    }
                }
                // Remove values <= min_low from high
                let mut high_changed = false;
                let high_vals: Vec<u16> = state.domains[high]
                    .iter()
                    .filter(|&v| v <= min_low)
                    .collect();
                for v in high_vals {
                    match state.eliminate(high, v) {
                        Ok(true) => high_changed = true,
                        Ok(false) => {}
                        Err(()) => return PropOutcome::Conflict { cell: Some(high) },
                    }
                }
                if low_changed || high_changed {
                    guard.propagations += 1;
                    progressed = true;
                }
            }
        }

        // 5. Arithmetic constraints (Killer cages and Arrows)
        for (a_idx, arith) in graph.arithmetic_constraints.iter().enumerate() {
            if !dirty_arith[a_idx] {
                continue;
            }
            dirty_arith[a_idx] = false;
            match arith {
                ArithmeticConstraint::KillerSum {
                    cells,
                    target,
                    distinct,
                    ..
                } => {
                    match propagate_killer(state, cells, *target, *distinct, size) {
                        Ok(true) => {
                            guard.propagations += 1;
                            progressed = true;
                        }
                        Ok(false) => {}
                        Err(cell_opt) => return PropOutcome::Conflict { cell: cell_opt },
                    }
                }
                ArithmeticConstraint::ArrowSum {
                    bulb_cells,
                    shaft_cells,
                    base_size_pill,
                    ..
                } => {
                    match propagate_arrow(state, bulb_cells, shaft_cells, *base_size_pill, size) {
                        Ok(true) => {
                            guard.propagations += 1;
                            progressed = true;
                        }
                        Ok(false) => {}
                        Err(cell_opt) => return PropOutcome::Conflict { cell: cell_opt },
                    }
                }
            }
        }

        if !progressed && state.newly_assigned.is_empty() && state.newly_narrowed.is_empty() {
            return PropOutcome::Fixpoint;
        }
    }
}

/// Propagates killer cage sum and distinctness constraints.
fn propagate_killer(
    state: &mut TrailState,
    cells: &[usize],
    target: u32,
    distinct: bool,
    size: usize,
) -> Result<bool, Option<usize>> {
    if cells.is_empty() {
        return Ok(false);
    }

    // Exact support via used-symbol subsets, including cages longer than eight cells.
    if distinct && size <= 16 {
        let domains: Vec<CandidateSet> = cells.iter().map(|&c| state.domains[c].clone()).collect();
        let allowed = crate::killer_dp_exact::distinct_sum_support(&domains, target, size)
            .ok_or(Some(cells[0]))?;
        let mut changed = false;
        for (i, &c) in cells.iter().enumerate() {
            changed |= state.restrict_to(c, &allowed[i]).map_err(|_| Some(c))?;
        }
        return Ok(changed);
    }

    // Reachable sums preserve holes in repeated-value domains and scale to long cages.
    if !distinct && cells.len() <= 64 && target <= 127 {
        return crate::killer_dp_exact::propagate_nondistinct_sum_dp(state, cells, target as usize, size);
    }
    if !distinct && size <= 25 && cells.len() <= 64 && target <= 1024 {
        return crate::killer_dp_exact::propagate_wide_sum(state, cells, target as usize, size);
    }

    // Exact backtracking feasibility union for small/medium cages (standard profile)
    if cells.len() <= 8 && size <= 25 {
        let k = cells.len();
        let cell_vals: Vec<Vec<u16>> = cells.iter().map(|&c| state.domains[c].to_vec()).collect();
        for (i, vals) in cell_vals.iter().enumerate() {
            if vals.is_empty() {
                return Err(Some(cells[i]));
            }
        }
        // Precompute suffix min and max for tight pruning
        let mut suffix_min = vec![0u32; k + 1];
        let mut suffix_max = vec![0u32; k + 1];
        for i in (0..k).rev() {
            suffix_min[i] = suffix_min[i + 1] + cell_vals[i][0] as u32;
            suffix_max[i] = suffix_max[i + 1] + *cell_vals[i].last().unwrap() as u32;
        }
        if suffix_min[0] > target || suffix_max[0] < target {
            return Err(Some(cells[0]));
        }

        let mut allowed: Vec<CandidateSet> = vec![CandidateSet::empty(size); k];
        #[allow(clippy::too_many_arguments)]
        fn dfs(
            idx: usize,
            rem: i64,
            used_mask: u32,
            distinct: bool,
            cell_vals: &[Vec<u16>],
            suffix_min: &[u32],
            suffix_max: &[u32],
            current: &mut Vec<u16>,
            allowed: &mut [CandidateSet],
        ) -> bool {
            if idx == cell_vals.len() {
                if rem == 0 {
                    for (pos, &val) in current.iter().enumerate() {
                        allowed[pos].insert(val);
                    }
                    return true;
                }
                return false;
            }
            if rem < suffix_min[idx] as i64 || rem > suffix_max[idx] as i64 {
                return false;
            }
            let mut any = false;
            for &v in &cell_vals[idx] {
                let bit = 1u32 << (v - 1);
                if distinct && (used_mask & bit) != 0 {
                    continue;
                }
                let next_rem = rem - v as i64;
                if next_rem < suffix_min[idx + 1] as i64 || next_rem > suffix_max[idx + 1] as i64 {
                    continue;
                }
                current.push(v);
                if dfs(
                    idx + 1,
                    next_rem,
                    used_mask | bit,
                    distinct,
                    cell_vals,
                    suffix_min,
                    suffix_max,
                    current,
                    allowed,
                ) {
                    any = true;
                }
                current.pop();
            }
            any
        }

        let mut current = Vec::with_capacity(k);
        let feasible = dfs(
            0,
            target as i64,
            0,
            distinct,
            &cell_vals,
            &suffix_min,
            &suffix_max,
            &mut current,
            &mut allowed,
        );
        if !feasible {
            return Err(Some(cells[0]));
        }
        let mut changed = false;
        for (i, &c) in cells.iter().enumerate() {
            match state.restrict_to(c, &allowed[i]) {
                Ok(true) => changed = true,
                Ok(false) => {}
                Err(()) => return Err(Some(c)),
            }
        }
        return Ok(changed);
    }

    // Sound interval bounds propagation for larger cages or higher-size profiles
    let mut sum_min: u32 = 0;
    let mut sum_max: u32 = 0;
    let mut mins = Vec::with_capacity(cells.len());
    let mut maxs = Vec::with_capacity(cells.len());
    for &c in cells {
        let Some(lo) = state.domains[c].first() else {
            return Err(Some(c));
        };
        let Some(hi) = state.domains[c].last() else {
            return Err(Some(c));
        };
        mins.push(lo as u32);
        maxs.push(hi as u32);
        sum_min += lo as u32;
        sum_max += hi as u32;
    }
    if sum_min > target || sum_max < target {
        return Err(Some(cells[0]));
    }
    let mut changed = false;
    for (i, &c) in cells.iter().enumerate() {
        let others_min = sum_min - mins[i];
        let others_max = sum_max - maxs[i];
        let low_bound = target.saturating_sub(others_max);
        let high_bound = target.saturating_sub(others_min);
        let to_remove: Vec<u16> = state.domains[c]
            .iter()
            .filter(|&v| (v as u32) < low_bound || (v as u32) > high_bound)
            .collect();
        for v in to_remove {
            match state.eliminate(c, v) {
                Ok(true) => changed = true,
                Ok(false) => {}
                Err(()) => return Err(Some(c)),
            }
        }
    }
    Ok(changed)
}

/// Propagates arrow bulb == sum(shaft) constraint.
fn propagate_arrow(
    state: &mut TrailState,
    bulb_cells: &[usize],
    shaft_cells: &[usize],
    base_size_pill: bool,
    size: usize,
) -> Result<bool, Option<usize>> {
    // Exact reachable sums are safe when every possible shaft total fits the bitset.
    if (1..=2).contains(&bulb_cells.len())
        && !shaft_cells.is_empty()
        && shaft_cells.len().checked_mul(size).is_some_and(|max| max <= 127)
    {
        return crate::killer_dp_exact::propagate_arrow_dp_exact(
            state, bulb_cells, shaft_cells, base_size_pill, size,
        );
    }
    if (1..=2).contains(&bulb_cells.len()) && !shaft_cells.is_empty()
        && size <= 25 && shaft_cells.len() <= 64
    {
        return crate::killer_dp_exact::propagate_wide_arrow(
            state, bulb_cells, shaft_cells, base_size_pill, size,
        );
    }

    let radix = if base_size_pill || size > 9 {
        size as u32
    } else {
        10u32
    };
    let mut shaft_min: u32 = 0;
    let mut shaft_max: u32 = 0;
    let mut s_mins = Vec::with_capacity(shaft_cells.len());
    let mut s_maxs = Vec::with_capacity(shaft_cells.len());
    for &sc in shaft_cells {
        let Some(lo) = state.domains[sc].first() else {
            return Err(Some(sc));
        };
        let Some(hi) = state.domains[sc].last() else {
            return Err(Some(sc));
        };
        s_mins.push(lo as u32);
        s_maxs.push(hi as u32);
        shaft_min += lo as u32;
        shaft_max += hi as u32;
    }

    let mut changed = false;
    if bulb_cells.len() == 1 {
        let b = bulb_cells[0];
        let mut bulb_min = u32::MAX;
        let mut bulb_max = 0u32;
        let mut bad_bulb = Vec::new();
        for v in state.domains[b].iter() {
            let vu = v as u32;
            if vu < shaft_min || vu > shaft_max {
                bad_bulb.push(v);
            } else {
                bulb_min = bulb_min.min(vu);
                bulb_max = bulb_max.max(vu);
            }
        }
        if bulb_min > bulb_max {
            return Err(Some(b));
        }
        for v in bad_bulb {
            match state.eliminate(b, v) {
                Ok(true) => changed = true,
                Ok(false) => {}
                Err(()) => return Err(Some(b)),
            }
        }
        for (i, &sc) in shaft_cells.iter().enumerate() {
            let others_min = shaft_min - s_mins[i];
            let others_max = shaft_max - s_maxs[i];
            let lo = bulb_min.saturating_sub(others_max);
            let hi = bulb_max.saturating_sub(others_min);
            let bad: Vec<u16> = state.domains[sc]
                .iter()
                .filter(|&v| (v as u32) < lo || (v as u32) > hi)
                .collect();
            for v in bad {
                match state.eliminate(sc, v) {
                    Ok(true) => changed = true,
                    Ok(false) => {}
                    Err(()) => return Err(Some(sc)),
                }
            }
        }
    } else if bulb_cells.len() == 2 {
        let b0 = bulb_cells[0];
        let b1 = bulb_cells[1];
        let mut allowed_b0 = CandidateSet::empty(size);
        let mut allowed_b1 = CandidateSet::empty(size);
        let mut bulb_min = u32::MAX;
        let mut bulb_max = 0u32;
        for d0 in state.domains[b0].iter() {
            for d1 in state.domains[b1].iter() {
                let val = (d0 as u32) * radix + (d1 as u32);
                if val >= shaft_min && val <= shaft_max {
                    allowed_b0.insert(d0);
                    allowed_b1.insert(d1);
                    bulb_min = bulb_min.min(val);
                    bulb_max = bulb_max.max(val);
                }
            }
        }
        if allowed_b0.is_empty() || allowed_b1.is_empty() {
            return Err(Some(b0));
        }
        if state.restrict_to(b0, &allowed_b0).map_err(|_| Some(b0))? {
            changed = true;
        }
        if state.restrict_to(b1, &allowed_b1).map_err(|_| Some(b1))? {
            changed = true;
        }
        for (i, &sc) in shaft_cells.iter().enumerate() {
            let others_min = shaft_min - s_mins[i];
            let others_max = shaft_max - s_maxs[i];
            let lo = bulb_min.saturating_sub(others_max);
            let hi = bulb_max.saturating_sub(others_min);
            let bad: Vec<u16> = state.domains[sc]
                .iter()
                .filter(|&v| (v as u32) < lo || (v as u32) > hi)
                .collect();
            for v in bad {
                match state.eliminate(sc, v) {
                    Ok(true) => changed = true,
                    Ok(false) => {}
                    Err(()) => return Err(Some(sc)),
                }
            }
        }
    }

    Ok(changed)
}


#[cfg(test)]
mod exact_cage_integration {
    use super::*;
    use gl_core::{CancellationToken, CellMembership, SolverBudget};

    fn cage_graph(target: u32, distinct: bool) -> RuleGraph {
        let cells: Vec<usize> = (0..9).collect();
        let mut membership = vec![CellMembership::default(); 16 * 16];
        for &cell in &cells {
            membership[cell].killer_indices.push(0);
        }
        RuleGraph {
            size: 16,
            cell_count: 256,
            houses: Vec::new(),
            inequality_edges: Vec::new(),
            arithmetic_constraints: vec![ArithmeticConstraint::KillerSum {
                id: "long".into(),
                cells,
                target,
                distinct,
            }],
            cell_membership: membership,
        }
    }

    #[test]
    fn production_fixpoint_detects_long_repeated_sum_parity_gap() {
        let mut state = TrailState::new(16);
        for d in &mut state.domains[..9] {
            d.set_raw_u64(5);
        }
        let mut guard = BudgetGuard::new(SolverBudget::default(), CancellationToken::new());
        assert!(matches!(propagate_to_fixpoint(&mut state, &cage_graph(18, false), &mut guard),
            PropOutcome::Conflict { .. }));
        let mut feasible = TrailState::new(16);
        for d in &mut feasible.domains[..9] {
            d.set_raw_u64(5);
        }
        let before = feasible.state_digest();
        feasible.push_level();
        assert_eq!(propagate_to_fixpoint(&mut feasible, &cage_graph(9, false), &mut guard), PropOutcome::Fixpoint);
        assert!(feasible.domains[..9].iter().all(|d| d.raw_u64() == 1));
        feasible.rollback();
        assert_eq!(feasible.state_digest(), before);
    }

    #[test]
    fn production_fixpoint_prunes_long_distinct_cage_and_rolls_back() {
        let mut state = TrailState::new(16);
        let initial = state.state_digest();
        state.push_level();
        let mut guard = BudgetGuard::new(SolverBudget::default(), CancellationToken::new());
        assert_eq!(propagate_to_fixpoint(&mut state, &cage_graph(45, true), &mut guard), PropOutcome::Fixpoint);
        for d in &state.domains[..9] {
            assert_eq!(d.raw_u64(), 0x1ff);
        }
        assert_eq!(state.domains[9].raw_u64(), 0xffff);
        state.rollback();
        assert_eq!(state.state_digest(), initial);
        assert!(matches!(propagate_to_fixpoint(&mut state, &cage_graph(44, true), &mut guard),
            PropOutcome::Conflict { .. }));
    }
}

#[cfg(test)]
mod exact_arrow_integration {
    use super::*;
    use gl_core::{CancellationToken, CellMembership, SolverBudget};

    #[test]
    fn production_arrow_rejects_unreachable_bulb_and_propagates_mixed_cage() {
        let mut membership = vec![CellMembership::default(); 81];
        for cell in [0, 1, 2] {
            membership[cell].arrow_indices.push(0);
        }
        for cell in [1, 3] {
            membership[cell].killer_indices.push(1);
        }
        let graph = RuleGraph {
            size: 9,
            cell_count: 81,
            houses: Vec::new(),
            inequality_edges: Vec::new(),
            arithmetic_constraints: vec![
                ArithmeticConstraint::ArrowSum {
                    id: "arrow".into(),
                    bulb_cells: vec![0],
                    shaft_cells: vec![1, 2],
                    base_size_pill: false,
                },
                ArithmeticConstraint::KillerSum {
                    id: "repeated".into(),
                    cells: vec![1, 3],
                    target: 4,
                    distinct: false,
                },
            ],
            cell_membership: membership,
        };
        let mut state = TrailState::new(9);
        // Bulb 3 or 5 lies in the interval [2,6], but both sums are unreachable.
        state.domains[0].set_raw_u64(0b10100);
        state.domains[1].set_raw_u64(0b101);
        state.domains[2].set_raw_u64(0b101);
        state.domains[3].set_raw_u64(1);
        let mut guard = BudgetGuard::new(SolverBudget::default(), CancellationToken::new());
        assert!(matches!(
            propagate_to_fixpoint(&mut state, &graph, &mut guard),
            PropOutcome::Conflict { .. }
        ));

        let mut state = TrailState::new(9);
        state.domains[0].set_raw_u64(0b111110);
        state.domains[1].set_raw_u64(0b101);
        state.domains[2].set_raw_u64(0b101);
        state.domains[3].set_raw_u64(1);
        let before = state.state_digest();
        state.push_level();
        assert_eq!(
            propagate_to_fixpoint(&mut state, &graph, &mut guard),
            PropOutcome::Fixpoint
        );
        assert_eq!(state.domains[0].raw_u64(), 0b101000); // 4 or 6
        assert_eq!(state.domains[1].raw_u64(), 0b100); // 3, forced by cage
        assert_eq!(state.domains[2].raw_u64(), 0b101);
        state.rollback();
        assert_eq!(state.state_digest(), before);
    }

    #[test]
    fn production_arrow_matches_every_small_literal_projection() {
        for bulb in 1u64..8 {
            for s1 in 1u64..8 {
                for s2 in 1u64..8 {
                    let mut state = TrailState::new(3);
                    for (i, mask) in [bulb, s1, s2].into_iter().enumerate() {
                        state.domains[i].set_raw_u64(mask);
                    }
                    let mut support = [0u64; 3];
                    let mut any = false;
                    for value in state.domains[0].iter() {
                        for x in state.domains[1].iter() {
                            for y in state.domains[2].iter() {
                                if value == x + y {
                                    any = true;
                                    for (i, v) in [value, x, y].into_iter().enumerate() {
                                        support[i] |= 1u64 << (v - 1);
                                    }
                                }
                            }
                        }
                    }
                    let result = propagate_arrow(&mut state, &[0], &[1, 2], false, 3);
                    assert_eq!(result.is_ok(), any, "masks {bulb}/{s1}/{s2}");
                    if any {
                        for (i, mask) in support.into_iter().enumerate() {
                            assert_eq!(state.domains[i].raw_u64(), mask);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn wide_two_cell_arrow_retains_only_reachable_bulb_digits() {
        let mut state = TrailState::new(16);
        let shaft: Vec<usize> = (20..29).collect();
        state.domains[0].set_raw_u64(1 << 7); // 8 * 16
        state.domains[1].set_raw_u64(3); // +1 or +2
        for &c in &shaft {
            state.domains[c].set_raw_u64((1 << 12) | (1 << 14)); // 13 or 15
        }
        let before = state.state_digest();
        state.push_level();
        assert_eq!(propagate_arrow(&mut state, &[0, 1], &shaft, true, 16), Ok(true));
        assert_eq!(state.domains[1].raw_u64(), 1); // 129 reachable, 130 impossible
        assert!(shaft.iter().all(|&c| state.domains[c].raw_u64() == (1 << 12) | (1 << 14)));
        state.rollback();
        assert_eq!(state.state_digest(), before);
        state.domains[1].set_raw_u64(2);
        assert!(propagate_arrow(&mut state, &[0, 1], &shaft, true, 16).is_err());
    }

    #[test]
    fn wide_repeated_cage_detects_parity_without_enumeration() {
        let mut state = TrailState::new(16);
        let cells: Vec<usize> = (20..29).collect();
        for &c in &cells {
            state.domains[c].set_raw_u64((1 << 12) | (1 << 14));
        }
        assert!(propagate_killer(&mut state, &cells, 130, false, 16).is_err());
        assert_eq!(propagate_killer(&mut state, &cells, 129, false, 16), Ok(false));
    }

    #[test]
    fn wide_arrow_matches_literal_pairs_across_word_boundary() {
        let shaft: Vec<usize> = (20..29).collect();
        for a in 1u64..8 {
            for b in 1u64..8 {
                for c in 1u64..8 {
                    let mut state = TrailState::new(16);
                    state.domains[0].set_raw_u64((1 << 6) | (1 << 7));
                    state.domains[1].set_raw_u64(0xffff);
                    for &cell in &shaft {
                        state.domains[cell].set_raw_u64(1 << 13); // fixed 14
                    }
                    for (i, mask) in [a, b, c].into_iter().enumerate() {
                        state.domains[shaft[i]].set_raw_u64(mask << 12);
                    }
                    let mut support = [0u64; 5];
                    let mut any = false;
                    for h in state.domains[0].iter() {
                        for l in state.domains[1].iter() {
                            for x in state.domains[shaft[0]].iter() {
                                for y in state.domains[shaft[1]].iter() {
                                    for z in state.domains[shaft[2]].iter() {
                                        if h * 16 + l == 84 + x + y + z {
                                            any = true;
                                            for (i, v) in [h, l, x, y, z].into_iter().enumerate() {
                                                support[i] |= 1u64 << (v - 1);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let result = propagate_arrow(&mut state, &[0, 1], &shaft, true, 16);
                    assert_eq!(result.is_ok(), any);
                    if any {
                        for (cell, mask) in [0, 1, shaft[0], shaft[1], shaft[2]].into_iter().zip(support) {
                            assert_eq!(state.domains[cell].raw_u64(), mask);
                        }
                    }
                }
            }
        }
    }

}
