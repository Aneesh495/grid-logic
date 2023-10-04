//! Domain-consistent `AllDifferent` bipartite matching and Hall-component propagator (Regin's algorithm).
//!
//! Computes a maximum bipartite matching between cells of a full-alphabet house and symbols `1..=N`,
//! then runs Tarjan's SCC on the residual orientation graph to prune every candidate edge `(cell, val)`
//! that cannot belong to any maximum matching.

use crate::trail::TrailState;
use gl_core::RuleGraph;

/// Enforces full arc-consistency on `AllDifferent` houses using bipartite matching + Tarjan SCC.
/// Returns `Ok(true)` if any candidate was eliminated, `Err(Some(cell))` if no complete matching exists.
pub fn propagate_all_different_matching(
    state: &mut TrailState,
    graph: &RuleGraph,
) -> Result<bool, Option<usize>> {
    let size = graph.size;
    if size > 25 {
        return Ok(false);
    }

    let mut total_changed = false;

    for house in graph.full_houses() {
        let n = house.cells.len();
        if n != size {
            continue;
        }
        // Build cell -> symbol adjacency
        let mut adj: Vec<Vec<usize>> = Vec::with_capacity(n);
        for &cell in &house.cells {
            let syms: Vec<usize> = state.domains[cell].iter().map(|s| s as usize - 1).collect();
            if syms.is_empty() {
                return Err(Some(cell));
            }
            adj.push(syms);
        }

        // Hopcroft-Karp style / Kuhn DFS maximum bipartite matching
        let mut match_cell = vec![usize::MAX; n];
        let mut match_sym = vec![usize::MAX; n];
        let mut matched = 0usize;

        for u in 0..n {
            let mut visited = vec![false; n];
            if kuhn_augment(u, &adj, &mut visited, &mut match_cell, &mut match_sym) {
                matched += 1;
            }
        }
        if matched < n {
            // Hall violation: no maximum matching covers all cells in this house
            return Err(house.cells.first().copied());
        }

        // Build directed residual graph over 2*n nodes:
        // 0..n = cells, n..2n = symbols
        // Matched edge: sym -> cell
        // Unmatched edge: cell -> sym
        let total_nodes = 2 * n;
        let mut dir_adj = vec![Vec::new(); total_nodes];
        for c_i in 0..n {
            let m_sym = match_cell[c_i];
            dir_adj[n + m_sym].push(c_i);
            for &s_i in &adj[c_i] {
                if s_i != m_sym {
                    dir_adj[c_i].push(n + s_i);
                }
            }
        }

        let scc_id = tarjan_scc(total_nodes, &dir_adj);

        // An unmatched edge (c_i, s_i) can belong to some maximum matching iff c_i and (n + s_i)
        // lie in the same strongly connected component (since |cells| == |symbols| == n).
        for (c_i, &cell) in house.cells.iter().enumerate() {
            let m_sym = match_cell[c_i];
            let c_scc = scc_id[c_i];
            let to_prune: Vec<u16> = adj[c_i]
                .iter()
                .copied()
                .filter(|&s_i| s_i != m_sym && scc_id[n + s_i] != c_scc)
                .map(|s_i| (s_i + 1) as u16)
                .collect();
            for val in to_prune {
                match state.eliminate(cell, val) {
                    Ok(true) => total_changed = true,
                    Ok(false) => {}
                    Err(()) => return Err(Some(cell)),
                }
            }
        }
    }

    Ok(total_changed)
}

fn kuhn_augment(
    u: usize,
    adj: &[Vec<usize>],
    visited: &mut [bool],
    match_cell: &mut [usize],
    match_sym: &mut [usize],
) -> bool {
    for &v in &adj[u] {
        if visited[v] {
            continue;
        }
        visited[v] = true;
        if match_sym[v] == usize::MAX
            || kuhn_augment(match_sym[v], adj, visited, match_cell, match_sym)
        {
            match_sym[v] = u;
            match_cell[u] = v;
            return true;
        }
    }
    false
}

fn tarjan_scc(n: usize, adj: &[Vec<usize>]) -> Vec<usize> {
    struct State {
        index: usize,
        scc_count: usize,
        indices: Vec<usize>,
        lowlink: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        scc_id: Vec<usize>,
    }

    fn dfs(v: usize, adj: &[Vec<usize>], st: &mut State) {
        st.indices[v] = st.index;
        st.lowlink[v] = st.index;
        st.index += 1;
        st.stack.push(v);
        st.on_stack[v] = true;

        for &w in &adj[v] {
            if st.indices[w] == usize::MAX {
                dfs(w, adj, st);
                st.lowlink[v] = st.lowlink[v].min(st.lowlink[w]);
            } else if st.on_stack[w] {
                st.lowlink[v] = st.lowlink[v].min(st.indices[w]);
            }
        }

        if st.lowlink[v] == st.indices[v] {
            let cid = st.scc_count;
            st.scc_count += 1;
            while let Some(w) = st.stack.pop() {
                st.on_stack[w] = false;
                st.scc_id[w] = cid;
                if w == v {
                    break;
                }
            }
        }
    }

    let mut st = State {
        index: 0,
        scc_count: 0,
        indices: vec![usize::MAX; n],
        lowlink: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::with_capacity(n),
        scc_id: vec![0; n],
    };

    for v in 0..n {
        if st.indices[v] == usize::MAX {
            dfs(v, adj, &mut st);
        }
    }
    st.scc_id
}
