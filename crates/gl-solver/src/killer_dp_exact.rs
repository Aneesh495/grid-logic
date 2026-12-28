//! Exact bitmask dynamic-programming propagator for ArrowSum and multi-cell KillerSum constraints.
//!
//! Uses prefix/suffix reachable-sum bitsets (`u128` covering sums 0..=127) to compute exact
//! arc-consistent candidate projections for every cell in an arithmetic constraint in O(k * S) time.

use crate::trail::TrailState;
use gl_core::{ArithmeticConstraint, CandidateSet, RuleGraph};

/// Runs exact reachable-sum bitset propagation across Arrow and Killer constraints.
pub fn propagate_arithmetic_exact_dp(
    state: &mut TrailState,
    graph: &RuleGraph,
) -> Result<bool, Option<usize>> {
    let size = graph.size;
    if size > 25 {
        return Ok(false);
    }

    let mut changed = false;
    for arith in &graph.arithmetic_constraints {
        match arith {
            ArithmeticConstraint::ArrowSum {
                bulb_cells,
                shaft_cells,
                base_size_pill,
                ..
            } => {
                if shaft_cells.len() <= 10 && shaft_cells.len() * size <= 127 {
                    if propagate_arrow_dp_exact(state, bulb_cells, shaft_cells, *base_size_pill, size)? {
                        changed = true;
                    }
                }
            }
            ArithmeticConstraint::KillerSum {
                cells,
                target,
                distinct: false,
                ..
            } => {
                if cells.len() <= 12 && (*target as usize) <= 127 {
                    if propagate_nondistinct_sum_dp(state, cells, *target as usize, size)? {
                        changed = true;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(changed)
}

pub(crate) fn propagate_nondistinct_sum_dp(
    state: &mut TrailState,
    cells: &[usize],
    target: usize,
    size: usize,
) -> Result<bool, Option<usize>> {
    let k = cells.len();
    if k == 0 {
        return Ok(false);
    }
    let mask_cap = |v: u128| -> u128 {
        if target >= 127 {
            v
        } else {
            v & ((1u128 << (target + 1)) - 1)
        }
    };

    let mut prefix = vec![0u128; k + 1];
    prefix[0] = 1u128;
    for i in 0..k {
        let mut next = 0u128;
        for sym in state.domains[cells[i]].iter() {
            let s = sym as usize;
            if s <= target {
                next |= prefix[i] << s;
            }
        }
        prefix[i + 1] = mask_cap(next);
    }

    if (prefix[k] & (1u128 << target)) == 0 {
        return Err(Some(cells[0]));
    }

    let mut suffix = vec![0u128; k + 1];
    suffix[k] = 1u128 << target;
    for i in (0..k).rev() {
        let mut prev = 0u128;
        for sym in state.domains[cells[i]].iter() {
            let s = sym as usize;
            if s <= target {
                prev |= suffix[i + 1] >> s;
            }
        }
        suffix[i] = prev;
    }

    let mut changed = false;
    for i in 0..k {
        let c = cells[i];
        let mut allowed = CandidateSet::empty(size);
        for sym in state.domains[c].iter() {
            let s = sym as usize;
            if s <= target && ((prefix[i] << s) & suffix[i + 1]) != 0 {
                allowed.insert(sym);
            }
        }
        if allowed.is_empty() {
            return Err(Some(c));
        }
        if state.restrict_to(c, &allowed).map_err(|_| Some(c))? {
            changed = true;
        }
    }
    Ok(changed)
}

pub(crate) fn propagate_arrow_dp_exact(
    state: &mut TrailState,
    bulb_cells: &[usize],
    shaft_cells: &[usize],
    base_size_pill: bool,
    size: usize,
) -> Result<bool, Option<usize>> {
    let k = shaft_cells.len();
    if k == 0 {
        return Ok(false);
    }
    let radix = if base_size_pill || size > 9 { size } else { 10 };

    // Forward reachable sum mask from shaft cells
    let mut prefix = vec![0u128; k + 1];
    prefix[0] = 1u128;
    for i in 0..k {
        let mut next = 0u128;
        for sym in state.domains[shaft_cells[i]].iter() {
            let s = sym as usize;
            if s < 128 {
                next |= prefix[i] << s;
            }
        }
        prefix[i + 1] = next;
    }

    // Intersect reachable shaft sums with reachable bulb values
    let mut target_mask = 0u128;
    let mut changed = false;
    if bulb_cells.len() == 1 {
        let b = bulb_cells[0];
        let mut allowed_b = CandidateSet::empty(size);
        for sym in state.domains[b].iter() {
            let s = sym as usize;
            if s < 128 && (prefix[k] & (1u128 << s)) != 0 {
                allowed_b.insert(sym);
                target_mask |= 1u128 << s;
            }
        }
        if allowed_b.is_empty() {
            return Err(Some(b));
        }
        if state.restrict_to(b, &allowed_b).map_err(|_| Some(b))? {
            changed = true;
        }
    } else if bulb_cells.len() == 2 {
        let (b0, b1) = (bulb_cells[0], bulb_cells[1]);
        let mut a0 = CandidateSet::empty(size);
        let mut a1 = CandidateSet::empty(size);
        for d0 in state.domains[b0].iter() {
            for d1 in state.domains[b1].iter() {
                let val = (d0 as usize) * radix + (d1 as usize);
                if val < 128 && (prefix[k] & (1u128 << val)) != 0 {
                    a0.insert(d0);
                    a1.insert(d1);
                    target_mask |= 1u128 << val;
                }
            }
        }
        if a0.is_empty() || a1.is_empty() {
            return Err(Some(b0));
        }
        if state.restrict_to(b0, &a0).map_err(|_| Some(b0))? {
            changed = true;
        }
        if state.restrict_to(b1, &a1).map_err(|_| Some(b1))? {
            changed = true;
        }
    }

    if target_mask == 0 {
        return Err(shaft_cells.first().copied());
    }

    // Backward reachable sum mask from target_mask
    let mut suffix = vec![0u128; k + 1];
    suffix[k] = target_mask;
    for i in (0..k).rev() {
        let mut prev = 0u128;
        for sym in state.domains[shaft_cells[i]].iter() {
            let s = sym as usize;
            if s < 128 {
                prev |= suffix[i + 1] >> s;
            }
        }
        suffix[i] = prev;
    }

    for i in 0..k {
        let c = shaft_cells[i];
        let mut allowed = CandidateSet::empty(size);
        for sym in state.domains[c].iter() {
            let s = sym as usize;
            if s < 128 && ((prefix[i] << s) & suffix[i + 1]) != 0 {
                allowed.insert(sym);
            }
        }
        if allowed.is_empty() {
            return Err(Some(c));
        }
        if state.restrict_to(c, &allowed).map_err(|_| Some(c))? {
            changed = true;
        }
    }
    Ok(changed)
}


/// Exact projections for a distinct sum over alphabets of at most sixteen symbols.
/// A prefix is determined by its used-symbol set: its length and accumulated sum
/// do not depend on the order used to reach that set. Each subset is expanded at
/// most once. Feasible outgoing edges record all supported cell values without
/// enumerating every permutation. The caller selects the bounded alphabet.
pub(crate) fn distinct_sum_support(
    domains: &[CandidateSet],
    target: u32,
    size: usize,
) -> Option<Vec<CandidateSet>> {
    if size > 16 || domains.len() > size || domains.iter().any(CandidateSet::is_empty) {
        return None;
    }
    let mut support = vec![CandidateSet::empty(size); domains.len()];
    let mut memo = vec![-1i8; 1usize << size];
    let mut suffix_min = vec![0u32; domains.len() + 1];
    let mut suffix_max = vec![0u32; domains.len() + 1];
    for i in (0..domains.len()).rev() {
        suffix_min[i] = suffix_min[i + 1] + u32::from(domains[i].first()?);
        suffix_max[i] = suffix_max[i + 1] + u32::from(domains[i].last()?);
    }
    struct Search<'a> {
        domains: &'a [CandidateSet],
        min: &'a [u32],
        max: &'a [u32],
        memo: &'a mut [i8],
        support: &'a mut [CandidateSet],
    }
    impl Search<'_> {
        fn visit(&mut self, mask: usize, remaining: u32) -> bool {
            if self.memo[mask] >= 0 {
                return self.memo[mask] == 1;
            }
            let i = mask.count_ones() as usize;
            if remaining < self.min[i] || remaining > self.max[i] {
                self.memo[mask] = 0;
                return false;
            }
            if i == self.domains.len() {
                let feasible = remaining == 0;
                self.memo[mask] = i8::from(feasible);
                return feasible;
            }
            let mut feasible = false;
            let mut unused = self.domains[i].raw_u64() as usize & !mask;
            while unused != 0 {
                let index = unused.trailing_zeros() as usize;
                let bit = 1usize << index;
                unused &= unused - 1;
                let value = (index + 1) as u32;
                if let Some(next) = remaining.checked_sub(value) {
                    if self.visit(mask | bit, next) {
                        self.support[i].insert(value as u16);
                        feasible = true;
                    }
                }
            }
            self.memo[mask] = i8::from(feasible);
            feasible
        }
    }
    let feasible = Search {
        domains,
        min: &suffix_min,
        max: &suffix_max,
        memo: &mut memo,
        support: &mut support,
    }
    .visit(0, target);
    feasible.then_some(support)
}

#[cfg(test)]
mod distinct_support_tests {
    use super::*;

    #[test]
    fn exact_distinct_cage_support_matches_literal_assignments() {
        for a in 1u64..8 {
            for b in 1u64..8 {
                for c in 1u64..8 {
                    let domains = [a, b, c].map(|mask| {
                        let mut d = CandidateSet::empty(3);
                        d.set_raw_u64(mask);
                        d
                    });
                    for target in 0..=9 {
                        let mut literal = vec![CandidateSet::empty(3); 3];
                        let mut any = false;
                        for x in domains[0].iter() {
                            for y in domains[1].iter() {
                                for z in domains[2].iter() {
                                    if x != y && y != z && x != z
                                        && u32::from(x + y + z) == target
                                    {
                                        any = true;
                                        for (i, value) in [x, y, z].into_iter().enumerate() {
                                            literal[i].insert(value);
                                        }
                                    }
                                }
                            }
                        }
                        assert_eq!(distinct_sum_support(&domains, target, 3), any.then_some(literal),
                            "masks {a}/{b}/{c}, sum {target}");
                    }
                }
            }
        }
    }

    #[test]
    fn long_distinct_cage_uses_subset_support_not_factorial_search() {
        let domains = vec![CandidateSet::full(16); 9];
        let support = distinct_sum_support(&domains, 45, 16).unwrap();
        assert!(support.iter().all(|d| d.raw_u64() == 0x1ff));
        assert!(distinct_sum_support(&domains, 44, 16).is_none());
        let mut impossible = domains;
        for d in &mut impossible[..3] {
            d.set_raw_u64(3);
        }
        assert!(distinct_sum_support(&impossible, 45, 16).is_none());
    }
}


#[cfg(test)]
mod nondistinct_support_tests {
    use super::*;

    #[test]
    fn exact_repeated_sum_support_matches_every_small_literal_tuple() {
        for a in 1u64..8 {
            for b in 1u64..8 {
                for c in 1u64..8 {
                    let masks = [a, b, c];
                    for target in 0..=9 {
                        let mut state = TrailState::new(3);
                        for (i, mask) in masks.into_iter().enumerate() {
                            state.domains[i].set_raw_u64(mask);
                        }
                        let mut allowed = [0u64; 3];
                        let mut any = false;
                        for x in state.domains[0].iter() {
                            for y in state.domains[1].iter() {
                                for z in state.domains[2].iter() {
                                    if usize::from(x + y + z) == target {
                                        any = true;
                                        for (i, v) in [x, y, z].into_iter().enumerate() {
                                            allowed[i] |= 1u64 << (v - 1);
                                        }
                                    }
                                }
                            }
                        }
                        let result = propagate_nondistinct_sum_dp(&mut state, &[0, 1, 2], target, 3);
                        assert_eq!(result.is_ok(), any);
                        if any {
                            for (i, mask) in allowed.into_iter().enumerate() {
                                assert_eq!(state.domains[i].raw_u64(), mask);
                            }
                        }
                    }
                }
            }
        }
    }
}


// The wider profile uses bounded reachable-sum rows. The backwards row tracks
// partial sums that can still reach any admissible final total. Costs are
// O(cells * cap * alphabet) time and O(cells * cap) bits/bytes, independent of
// the number of satisfying tuples. The callers bound alphabet, length and cap.
fn wide_prefix(state: &TrailState, cells: &[usize], cap: usize) -> Vec<Vec<bool>> {
    let mut prefix = vec![vec![false; cap + 1]; cells.len() + 1];
    prefix[0][0] = true;
    for (i, &cell) in cells.iter().enumerate() {
        for sym in state.domains[cell].iter() {
            let value = usize::from(sym);
            if value > cap {
                continue;
            }
            for sum in 0..=cap - value {
                if prefix[i][sum] {
                    prefix[i + 1][sum + value] = true;
                }
            }
        }
    }
    prefix
}

fn wide_restrict(
    state: &mut TrailState,
    cells: &[usize],
    prefix: &[Vec<bool>],
    mut viable: Vec<bool>,
    size: usize,
) -> Result<bool, Option<usize>> {
    let cap = viable.len() - 1;
    let mut changed = false;
    for (i, &cell) in cells.iter().enumerate().rev() {
        let mut previous = vec![false; cap + 1];
        let mut allowed = CandidateSet::empty(size);
        for sym in state.domains[cell].iter() {
            let value = usize::from(sym);
            if value > cap {
                continue;
            }
            for sum in 0..=cap - value {
                if viable[sum + value] {
                    previous[sum] = true;
                    if prefix[i][sum] {
                        allowed.insert(sym);
                    }
                }
            }
        }
        if allowed.is_empty() {
            return Err(Some(cell));
        }
        changed |= state.restrict_to(cell, &allowed).map_err(|_| Some(cell))?;
        viable = previous;
    }
    Ok(changed)
}

pub(crate) fn propagate_wide_sum(
    state: &mut TrailState,
    cells: &[usize],
    target: usize,
    size: usize,
) -> Result<bool, Option<usize>> {
    let prefix = wide_prefix(state, cells, target);
    if !prefix[cells.len()][target] {
        return Err(cells.first().copied());
    }
    let mut viable = vec![false; target + 1];
    viable[target] = true;
    wide_restrict(state, cells, &prefix, viable, size)
}

pub(crate) fn propagate_wide_arrow(
    state: &mut TrailState,
    bulbs: &[usize],
    shafts: &[usize],
    base_size_pill: bool,
    size: usize,
) -> Result<bool, Option<usize>> {
    let radix = if base_size_pill || size > 9 { size } else { 10 };
    let bulb_max = if bulbs.len() == 1 { size } else { size * radix + size };
    let cap = bulb_max.min(shafts.len() * size);
    let prefix = wide_prefix(state, shafts, cap);
    let reachable = &prefix[shafts.len()];
    let mut viable = vec![false; cap + 1];
    let mut changed = false;
    let mut first = CandidateSet::empty(size);
    let mut second = CandidateSet::empty(size);
    for a in state.domains[bulbs[0]].iter() {
        if bulbs.len() == 1 {
            let total = usize::from(a);
            if total <= cap && reachable[total] {
                first.insert(a);
                viable[total] = true;
            }
        } else {
            for b in state.domains[bulbs[1]].iter() {
                let total = usize::from(a) * radix + usize::from(b);
                if total <= cap && reachable[total] {
                    first.insert(a);
                    second.insert(b);
                    viable[total] = true;
                }
            }
        }
    }
    if first.is_empty() {
        return Err(Some(bulbs[0]));
    }
    changed |= state.restrict_to(bulbs[0], &first).map_err(|_| Some(bulbs[0]))?;
    if bulbs.len() == 2 {
        changed |= state.restrict_to(bulbs[1], &second).map_err(|_| Some(bulbs[1]))?;
    }
    Ok(changed | wide_restrict(state, shafts, &prefix, viable, size)?)
}
