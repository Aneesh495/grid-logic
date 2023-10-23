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

fn propagate_nondistinct_sum_dp(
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

fn propagate_arrow_dp_exact(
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
