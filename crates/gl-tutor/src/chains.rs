//! Chain-based human deduction techniques: Simple Coloring, X-Chain, and XY-Chain.

use crate::model::{CandidateElimination, DeductionStep, InferenceLink, TechniqueKind, TutorBoard};
use gl_core::RuleGraph;
use std::collections::{HashMap, HashSet, VecDeque};

/// Finds Simple Coloring (Color Wrap and Color Trap) on conjugate pairs for a single symbol.
pub fn find_simple_coloring(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    for sym in 1..=(board.size as u16) {
        // Build conjugate pair adjacency (exact 2 candidates in a full house)
        let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
        for house in graph.full_houses() {
            let holders: Vec<usize> = house
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if holders.len() == 2 {
                adj.entry(holders[0]).or_default().push(holders[1]);
                adj.entry(holders[1]).or_default().push(holders[0]);
            }
        }
        if adj.is_empty() {
            continue;
        }

        let mut visited = HashSet::new();
        let mut keys: Vec<usize> = adj.keys().copied().collect();
        keys.sort_unstable();

        for start in keys {
            if visited.contains(&start) {
                continue;
            }
            let mut color: HashMap<usize, bool> = HashMap::new();
            let mut queue = VecDeque::new();
            let mut links = Vec::new();
            color.insert(start, true);
            visited.insert(start);
            queue.push_back(start);

            let mut parity_true = Vec::new();
            let mut parity_false = Vec::new();

            while let Some(u) = queue.pop_front() {
                let c_u = color[&u];
                if c_u {
                    parity_true.push(u);
                } else {
                    parity_false.push(u);
                }
                if let Some(nbrs) = adj.get(&u) {
                    for &v in nbrs {
                        if !visited.contains(&v) {
                            visited.insert(v);
                            color.insert(v, !c_u);
                            queue.push_back(v);
                            links.push(InferenceLink {
                                from_cell: u,
                                to_cell: v,
                                symbol: sym,
                                strong: true,
                            });
                        }
                    }
                }
            }

            if parity_true.is_empty() || parity_false.is_empty() {
                continue;
            }

            // Rule 1: Color Wrap (two cells of same color see each other -> that entire color is false)
            for (bad_group, label) in [(&parity_true, "A"), (&parity_false, "B")] {
                let mut wrap = false;
                'outer: for i in 0..bad_group.len() {
                    for j in (i + 1)..bad_group.len() {
                        if board.are_peers(graph, bad_group[i], bad_group[j]) {
                            wrap = true;
                            break 'outer;
                        }
                    }
                }
                if wrap {
                    let elims: Vec<CandidateElimination> = bad_group
                        .iter()
                        .map(|&c| CandidateElimination { cell: c, symbol: sym })
                        .collect();
                    let (tier, weight) = TechniqueKind::SimpleColoring.weight();
                    return Some(DeductionStep {
                        step_index: step_idx,
                        technique: TechniqueKind::SimpleColoring,
                        tier,
                        weight,
                        placements: Vec::new(),
                        eliminations: elims,
                        highlight_cells: bad_group.clone(),
                        highlight_houses: Vec::new(),
                        links,
                        explanation: format!(
                            "Simple Coloring (Color Wrap) on {sym}: two nodes of color {label} see each other, eliminating {sym} from all nodes in color {label}."
                        ),
                    });
                }
            }

            // Rule 2: Color Trap (uncolored cell sees at least one true-color and one false-color node)
            let mut trap_elims = Vec::new();
            for cell in 0..board.cell_count {
                if board.grid[cell] != 0 || !board.candidates[cell].contains(sym) || color.contains_key(&cell) {
                    continue;
                }
                let sees_t = parity_true.iter().any(|&t| board.are_peers(graph, cell, t));
                let sees_f = parity_false.iter().any(|&f| board.are_peers(graph, cell, f));
                if sees_t && sees_f {
                    trap_elims.push(CandidateElimination { cell, symbol: sym });
                }
            }
            if !trap_elims.is_empty() {
                let (tier, weight) = TechniqueKind::SimpleColoring.weight();
                let mut hl = parity_true;
                hl.extend(parity_false);
                return Some(DeductionStep {
                    step_index: step_idx,
                    technique: TechniqueKind::SimpleColoring,
                    tier,
                    weight,
                    placements: Vec::new(),
                    eliminations: trap_elims,
                    highlight_cells: hl,
                    highlight_houses: Vec::new(),
                    links,
                    explanation: format!(
                        "Simple Coloring (Color Trap) on {sym}: target cells see both conjugate parities and cannot hold {sym}."
                    ),
                });
            }
        }
    }
    None
}

/// Finds an X-Chain: alternating strong and weak links on a single symbol `sym` starting and ending
/// with strong links, eliminating `sym` from cells seeing both endpoints.
pub fn find_x_chain(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    const MAX_CHAIN_LEN: usize = 8;
    for sym in 1..=(board.size as u16) {
        let mut strong_adj: Vec<Vec<usize>> = vec![Vec::new(); board.cell_count];
        for house in graph.full_houses() {
            let holders: Vec<usize> = house
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if holders.len() == 2 {
                let (a, b) = (holders[0], holders[1]);
                if !strong_adj[a].contains(&b) {
                    strong_adj[a].push(b);
                }
                if !strong_adj[b].contains(&a) {
                    strong_adj[b].push(a);
                }
            }
        }

        let cand_cells: Vec<usize> = (0..board.cell_count)
            .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
            .collect();

        for &start in &cand_cells {
            if strong_adj[start].is_empty() {
                continue;
            }
            // BFS over (node, next_must_be_strong) starting after taking first strong link
            // State tracks path for bounded chain reconstruction
            let mut queue: VecDeque<(usize, bool, Vec<usize>)> = VecDeque::new();
            let mut visited: HashSet<(usize, bool)> = HashSet::new();
            for &n1 in &strong_adj[start] {
                visited.insert((n1, false));
                queue.push_back((n1, false, vec![start, n1]));
            }

            while let Some((curr, next_strong, path)) = queue.pop_front() {
                if !next_strong && path.len() >= 4 {
                    // `curr` was just reached via a strong link! Check common peers of `start` and `curr`
                    let elims: Vec<CandidateElimination> = cand_cells
                        .iter()
                        .copied()
                        .filter(|&c| {
                            c != start
                                && c != curr
                                && !path.contains(&c)
                                && board.are_peers(graph, c, start)
                                && board.are_peers(graph, c, curr)
                        })
                        .map(|c| CandidateElimination { cell: c, symbol: sym })
                        .collect();
                    if !elims.is_empty() {
                        let (tier, weight) = TechniqueKind::XChain.weight();
                        let mut links = Vec::new();
                        for (idx, w) in path.windows(2).enumerate() {
                            links.push(InferenceLink {
                                from_cell: w[0],
                                to_cell: w[1],
                                symbol: sym,
                                strong: idx % 2 == 0,
                            });
                        }
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::XChain,
                            tier,
                            weight,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: path.clone(),
                            highlight_houses: Vec::new(),
                            links,
                            explanation: format!(
                                "X-Chain on {sym} ({}): alternating strong/weak links force {sym} at one endpoint, eliminating {sym} from common peers.",
                                board.format_cells(&path)
                            ),
                        });
                    }
                }

                if path.len() >= MAX_CHAIN_LEN {
                    continue;
                }

                if next_strong {
                    for &nxt in &strong_adj[curr] {
                        if !path.contains(&nxt) && visited.insert((nxt, false)) {
                            let mut np = path.clone();
                            np.push(nxt);
                            queue.push_back((nxt, false, np));
                        }
                    }
                } else {
                    for &nxt in &graph.cell_membership[curr].all_inequality_peers {
                        if board.grid[nxt] == 0
                            && board.candidates[nxt].contains(sym)
                            && !path.contains(&nxt)
                            && visited.insert((nxt, true))
                        {
                            let mut np = path.clone();
                            np.push(nxt);
                            queue.push_back((nxt, true, np));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Finds an XY-Chain across bivalue cells: starts with target symbol `z` OFF in `start`,
/// propagates forced digit along bivalue peers, and ends on a cell with `z` ON ->
/// eliminates `z` from all cells seeing both `start` and `end`.
pub fn find_xy_chain(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    const MAX_LEN: usize = 8;
    let bivalue: Vec<usize> = (0..board.cell_count)
        .filter(|&c| board.grid[c] == 0 && board.candidates[c].len() == 2)
        .collect();
    if bivalue.len() < 3 {
        return None;
    }

    for &start in &bivalue {
        let start_syms = board.candidates[start].to_vec();
        for &(target_z, first_out) in &[(start_syms[0], start_syms[1]), (start_syms[1], start_syms[0])] {
            // Queue: (current_cell, outgoing_forced_symbol, path_cells, path_syms)
            let mut queue: VecDeque<(usize, u16, Vec<usize>, Vec<u16>)> = VecDeque::new();
            let mut visited: HashSet<(usize, u16)> = HashSet::new();
            visited.insert((start, first_out));
            queue.push_back((start, first_out, vec![start], vec![first_out]));

            while let Some((curr, out_sym, path, syms)) = queue.pop_front() {
                if path.len() >= 3 && out_sym == target_z {
                    let elims: Vec<CandidateElimination> = (0..board.cell_count)
                        .filter(|&c| {
                            c != start
                                && c != curr
                                && board.grid[c] == 0
                                && board.candidates[c].contains(target_z)
                                && board.are_peers(graph, c, start)
                                && board.are_peers(graph, c, curr)
                        })
                        .map(|c| CandidateElimination {
                            cell: c,
                            symbol: target_z,
                        })
                        .collect();
                    if !elims.is_empty() {
                        let (tier, weight) = TechniqueKind::XyChain.weight();
                        let mut links = Vec::new();
                        for (i, w) in path.windows(2).enumerate() {
                            links.push(InferenceLink {
                                from_cell: w[0],
                                to_cell: w[1],
                                symbol: syms[i],
                                strong: false,
                            });
                        }
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::XyChain,
                            tier,
                            weight,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: path.clone(),
                            highlight_houses: Vec::new(),
                            links,
                            explanation: format!(
                                "XY-Chain ({}): either {} or {} must hold {target_z}, eliminating {target_z} from common peers.",
                                board.format_cells(&path),
                                board.format_cell(start),
                                board.format_cell(curr)
                            ),
                        });
                    }
                }

                if path.len() >= MAX_LEN {
                    continue;
                }

                for &nbr in &graph.cell_membership[curr].all_inequality_peers {
                    if board.grid[nbr] == 0
                        && board.candidates[nbr].len() == 2
                        && board.candidates[nbr].contains(out_sym)
                        && !path.contains(&nbr)
                    {
                        let other_sym = board.candidates[nbr]
                            .iter()
                            .find(|&s| s != out_sym)
                            .unwrap();
                        if visited.insert((nbr, other_sym)) {
                            let mut np = path.clone();
                            np.push(nbr);
                            let mut ns = syms.clone();
                            ns.push(other_sym);
                            queue.push_back((nbr, other_sym, np, ns));
                        }
                    }
                }
            }
        }
    }
    None
}
