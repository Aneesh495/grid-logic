//! 3D Medusa multi-digit coloring deduction engine.
//!
//! Connects candidate nodes `(cell, symbol)` using both house conjugate strong links
//! and bivalue-cell strong links, two-coloring connected components and detecting
//! color-wrap contradictions (same color twice in a cell, twice in a house, or seeing
//! an opposite-colored contradiction) and color-trap eliminations.

use crate::model::{CandidateElimination, DeductionStep, InferenceLink, TechniqueKind, TutorBoard};
use gl_core::RuleGraph;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Node {
    cell: usize,
    symbol: u16,
}

/// Searches for 3D Medusa eliminations across bivalue + conjugate strong-link components.
pub fn find_3d_medusa(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    if board.size > 12 {
        return None;
    }

    let mut adj: HashMap<Node, Vec<Node>> = HashMap::new();

    // 1. Bivalue cell strong links
    for cell in 0..board.cell_count {
        if board.grid[cell] == 0 && board.candidates[cell].len() == 2 {
            let v = board.candidates[cell].to_vec();
            let a = Node { cell, symbol: v[0] };
            let b = Node { cell, symbol: v[1] };
            adj.entry(a).or_default().push(b);
            adj.entry(b).or_default().push(a);
        }
    }

    // 2. House conjugate strong links
    for house in graph.full_houses() {
        for sym in 1..=(board.size as u16) {
            let holders: Vec<usize> = house
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if holders.len() == 2 {
                let a = Node { cell: holders[0], symbol: sym };
                let b = Node { cell: holders[1], symbol: sym };
                adj.entry(a).or_default().push(b);
                adj.entry(b).or_default().push(a);
            }
        }
    }

    let mut visited: HashSet<Node> = HashSet::new();
    let mut nodes: Vec<Node> = adj.keys().copied().collect();
    nodes.sort();

    for start in nodes {
        if visited.contains(&start) {
            continue;
        }
        let mut color_of: HashMap<Node, bool> = HashMap::new();
        let mut queue = VecDeque::new();
        let mut links = Vec::new();
        let mut group_true = Vec::new();
        let mut group_false = Vec::new();

        visited.insert(start);
        color_of.insert(start, true);
        queue.push_back(start);

        while let Some(u) = queue.pop_front() {
            let cu = color_of[&u];
            if cu {
                group_true.push(u);
            } else {
                group_false.push(u);
            }
            for &v in adj.get(&u).into_iter().flatten() {
                if !visited.contains(&v) {
                    visited.insert(v);
                    color_of.insert(v, !cu);
                    queue.push_back(v);
                    links.push(InferenceLink {
                        from_cell: u.cell,
                        to_cell: v.cell,
                        symbol: u.symbol,
                        strong: true,
                    });
                }
            }
        }

        if group_true.len() < 2 || group_false.len() < 2 {
            continue;
        }

        // Check Rule 1 & 2: Color contradiction (twice in same cell OR same digit twice in peer cells)
        for (bad_group, tag) in [(&group_true, "Color A"), (&group_false, "Color B")] {
            let mut contradiction = false;
            'chk: for i in 0..bad_group.len() {
                for j in (i + 1)..bad_group.len() {
                    let a = bad_group[i];
                    let b = bad_group[j];
                    if a.cell == b.cell || (a.symbol == b.symbol && board.are_peers(graph, a.cell, b.cell)) {
                        contradiction = true;
                        break 'chk;
                    }
                }
            }
            if contradiction {
                let elims: Vec<CandidateElimination> = bad_group
                    .iter()
                    .map(|n| CandidateElimination {
                        cell: n.cell,
                        symbol: n.symbol,
                    })
                    .collect();
                let (tier, weight) = TechniqueKind::SimpleColoring.weight();
                let mut hl: Vec<usize> = bad_group.iter().map(|n| n.cell).collect();
                hl.sort_unstable();
                hl.dedup();
                return Some(DeductionStep {
                    step_index: step_idx,
                    technique: TechniqueKind::SimpleColoring,
                    tier,
                    weight: weight + 20,
                    placements: Vec::new(),
                    eliminations: elims,
                    highlight_cells: hl,
                    highlight_houses: Vec::new(),
                    links,
                    explanation: format!(
                        "3D Medusa Contradiction: {tag} forces conflicting placements inside a cell or house, eliminating all {tag} candidates."
                    ),
                });
            }
        }

        // Check Rule 3: Uncolored candidate in a cell containing BOTH true and false colored candidates
        let mut elims = Vec::new();
        for cell in 0..board.cell_count {
            if board.grid[cell] != 0 {
                continue;
            }
            let has_true = group_true.iter().any(|n| n.cell == cell);
            let has_false = group_false.iter().any(|n| n.cell == cell);
            if has_true && has_false {
                for sym in board.candidates[cell].iter() {
                    let n = Node { cell, symbol: sym };
                    if !color_of.contains_key(&n) {
                        elims.push(CandidateElimination { cell, symbol: sym });
                    }
                }
            }
        }

        // Check Rule 4: Candidate (cell, sym) sees a true node of `sym` AND a false node of `sym`
        for cell in 0..board.cell_count {
            if board.grid[cell] != 0 {
                continue;
            }
            for sym in board.candidates[cell].iter() {
                let n = Node { cell, symbol: sym };
                if color_of.contains_key(&n) {
                    continue;
                }
                let sees_t = group_true
                    .iter()
                    .any(|t| t.symbol == sym && board.are_peers(graph, cell, t.cell));
                let sees_f = group_false
                    .iter()
                    .any(|f| f.symbol == sym && board.are_peers(graph, cell, f.cell));
                if sees_t && sees_f {
                    elims.push(CandidateElimination { cell, symbol: sym });
                }
            }
        }

        if !elims.is_empty() {
            let (tier, weight) = TechniqueKind::SimpleColoring.weight();
            let mut hl: Vec<usize> = group_true
                .iter()
                .chain(group_false.iter())
                .map(|n| n.cell)
                .collect();
            hl.sort_unstable();
            hl.dedup();
            return Some(DeductionStep {
                step_index: step_idx,
                technique: TechniqueKind::SimpleColoring,
                tier,
                weight: weight + 22,
                placements: Vec::new(),
                eliminations: elims,
                highlight_cells: hl,
                highlight_houses: Vec::new(),
                links,
                explanation: "3D Medusa Elimination: target candidates are excluded by seeing both true and false coloring parities.".into(),
            });
        }
    }
    None
}
