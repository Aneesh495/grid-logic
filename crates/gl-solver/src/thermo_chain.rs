//! Transitive strict-order closure across overlapping thermometers and joint bounds propagation.

use crate::trail::TrailState;
use gl_core::{InequalityEdge, RuleGraph};

/// Computes longest strict-less predecessor and successor chain depths for each cell
/// across all thermometer edges in `graph`, pruning impossible lower and upper bounds.
pub fn propagate_thermometer_transitive_closure(
    state: &mut TrailState,
    graph: &RuleGraph,
) -> Result<bool, Option<usize>> {
    let edges: Vec<(usize, usize)> = graph
        .inequality_edges
        .iter()
        .filter_map(|e| match *e {
            InequalityEdge::StrictLess { low, high } => Some((low, high)),
            _ => None,
        })
        .collect();
    if edges.is_empty() {
        return Ok(false);
    }

    let n = state.cell_count;
    let mut adj_fwd = vec![Vec::new(); n];
    let mut adj_rev = vec![Vec::new(); n];
    for &(u, v) in &edges {
        adj_fwd[u].push(v);
        adj_rev[v].push(u);
    }

    // Topological relaxation (bounded passes; detects cycles if > size passes)
    let mut min_val = vec![1u16; n];
    let mut max_val = vec![state.size as u16; n];
    for c in 0..n {
        let Some(lo) = state.domains[c].first() else {
            return Err(Some(c));
        };
        let Some(hi) = state.domains[c].last() else {
            return Err(Some(c));
        };
        min_val[c] = lo;
        max_val[c] = hi;
    }

    for _pass in 0..=state.size {
        let mut updated = false;
        for &(u, v) in &edges {
            if min_val[v] <= min_val[u] {
                let candidate = min_val[u].saturating_add(1);
                if candidate > max_val[v] {
                    return Err(Some(v));
                }
                min_val[v] = candidate;
                updated = true;
            }
            if max_val[u] >= max_val[v] {
                let Some(candidate) = max_val[v].checked_sub(1) else {
                    return Err(Some(u));
                };
                if candidate < min_val[u] {
                    return Err(Some(u));
                }
                max_val[u] = candidate;
                updated = true;
            }
        }
        if !updated {
            break;
        }
    }

    let mut changed = false;
    for c in 0..n {
        if adj_fwd[c].is_empty() && adj_rev[c].is_empty() {
            continue;
        }
        let lo = min_val[c];
        let hi = max_val[c];
        let to_drop: Vec<u16> = state.domains[c]
            .iter()
            .filter(|&v| v < lo || v > hi)
            .collect();
        for v in to_drop {
            match state.eliminate(c, v) {
                Ok(true) => changed = true,
                Ok(false) => {}
                Err(()) => return Err(Some(c)),
            }
        }
    }
    Ok(changed)
}
