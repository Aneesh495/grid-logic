//! Alternating Inference Chains (AIC) and Finned Fish (Finned X-Wing / Swordfish) deductions.

use crate::model::{CandidateElimination, DeductionStep, InferenceLink, TechniqueKind, TutorBoard};
use gl_core::{HouseKind, RuleGraph};
use std::collections::{HashMap, HashSet, VecDeque};

/// Node in an Alternating Inference Chain: `(cell, symbol)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CandidateNode {
    cell: usize,
    symbol: u16,
}

/// Finds a Finned X-Wing: base lines where all candidates of `sym` lie in 2 cover lines PLUS
/// one or more "fin" cells confined to a single Box/Jigsaw region; eliminates `sym` from cells
/// in that fin region lying on the cover lines outside the base lines.
pub fn find_finned_x_wing(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    if size < 6 {
        return None;
    }

    // Map each cell to its rectangular block or jigsaw region house
    let mut cell_region: Vec<Option<usize>> = vec![None; board.cell_count];
    for house in graph.full_houses() {
        if matches!(house.kind, HouseKind::Block | HouseKind::JigsawRegion) {
            for &c in &house.cells {
                cell_region[c] = Some(house.id);
            }
        }
    }

    for row_based in [true, false] {
        for sym in 1..=(size as u16) {
            let mut clean_lines: Vec<(usize, Vec<usize>)> = Vec::new();
            let mut finned_lines: Vec<(usize, Vec<usize>)> = Vec::new();

            for line in 0..size {
                let mut pos_list = Vec::new();
                for other in 0..size {
                    let cell = if row_based {
                        line * size + other
                    } else {
                        other * size + line
                    };
                    if board.grid[cell] == 0 && board.candidates[cell].contains(sym) {
                        pos_list.push(other);
                    }
                }
                if pos_list.len() == 2 {
                    clean_lines.push((line, pos_list));
                } else if pos_list.len() >= 3 && pos_list.len() <= 4 {
                    finned_lines.push((line, pos_list));
                }
            }

            for &(base_a, ref cov_a) in &clean_lines {
                for &(base_b, ref pos_b) in &finned_lines {
                    if !cov_a.iter().all(|c| pos_b.contains(c)) {
                        continue;
                    }
                    let fins: Vec<usize> = pos_b
                        .iter()
                        .copied()
                        .filter(|c| !cov_a.contains(c))
                        .map(|other| {
                            if row_based {
                                base_b * size + other
                            } else {
                                other * size + base_b
                            }
                        })
                        .collect();
                    if fins.is_empty() {
                        continue;
                    }
                    let Some(fin_reg) = cell_region[fins[0]] else {
                        continue;
                    };
                    if !fins.iter().all(|&f| cell_region[f] == Some(fin_reg)) {
                        continue;
                    }

                    // Eliminate sym from cells in fin_reg lying on cover lines cov_a (not base_a or base_b)
                    let mut elims = Vec::new();
                    for &cov in cov_a {
                        for line in 0..size {
                            if line == base_a || line == base_b {
                                continue;
                            }
                            let cell = if row_based {
                                line * size + cov
                            } else {
                                cov * size + line
                            };
                            if cell_region[cell] == Some(fin_reg)
                                && board.grid[cell] == 0
                                && board.candidates[cell].contains(sym)
                            {
                                elims.push(CandidateElimination { cell, symbol: sym });
                            }
                        }
                    }

                    if !elims.is_empty() {
                        let (tier, weight) = TechniqueKind::XWing.weight();
                        let mut hl = Vec::new();
                        for &c in cov_a {
                            hl.push(if row_based { base_a * size + c } else { c * size + base_a });
                            hl.push(if row_based { base_b * size + c } else { c * size + base_b });
                        }
                        hl.extend(fins.iter().copied());
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::XWing,
                            tier,
                            weight: weight + 10,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: hl,
                            highlight_houses: vec![graph.houses[fin_reg].label.clone()],
                            links: Vec::new(),
                            explanation: format!(
                                "Finned X-Wing on {sym}: base lines {} and {} with fin(s) {} in {} eliminate {sym} from shared cover cells in that region.",
                                base_a + 1,
                                base_b + 1,
                                board.format_cells(&fins),
                                graph.houses[fin_reg].label
                            ),
                        });
                    }
                }
            }
        }
    }
    None
}

/// Finds an Alternating Inference Chain (AIC Type 1: same-symbol endpoints; Type 2: endpoints
/// in the same cell where strong links establish equivalence) up to length 8.
pub fn find_aic(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    const MAX_NODES: usize = 8;

    let mut strong: HashMap<CandidateNode, Vec<CandidateNode>> = HashMap::new();
    let mut weak: HashMap<CandidateNode, Vec<CandidateNode>> = HashMap::new();

    // 1. Bivalue cell strong links between the two symbols in the same cell
    for c in 0..board.cell_count {
        if board.grid[c] == 0 {
            let syms = board.candidates[c].to_vec();
            if syms.len() == 2 {
                let n0 = CandidateNode { cell: c, symbol: syms[0] };
                let n1 = CandidateNode { cell: c, symbol: syms[1] };
                strong.entry(n0).or_default().push(n1);
                strong.entry(n1).or_default().push(n0);
            }
            // Weak links between all distinct candidates inside the same cell
            for i in 0..syms.len() {
                for j in (i + 1)..syms.len() {
                    let a = CandidateNode { cell: c, symbol: syms[i] };
                    let b = CandidateNode { cell: c, symbol: syms[j] };
                    weak.entry(a).or_default().push(b);
                    weak.entry(b).or_default().push(a);
                }
            }
        }
    }

    // 2. House conjugate strong links (exact 2 cells for symbol `sym`) and peer weak links
    for house in graph.full_houses() {
        for sym in 1..=(board.size as u16) {
            let holders: Vec<usize> = house
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if holders.len() == 2 {
                let a = CandidateNode { cell: holders[0], symbol: sym };
                let b = CandidateNode { cell: holders[1], symbol: sym };
                strong.entry(a).or_default().push(b);
                strong.entry(b).or_default().push(a);
            }
        }
    }

    // Peer weak links for same symbol
    for c in 0..board.cell_count {
        if board.grid[c] != 0 {
            continue;
        }
        for sym in board.candidates[c].iter() {
            let a = CandidateNode { cell: c, symbol: sym };
            for &p in &graph.cell_membership[c].all_inequality_peers {
                if board.grid[p] == 0 && board.candidates[p].contains(sym) {
                    weak.entry(a)
                        .or_default()
                        .push(CandidateNode { cell: p, symbol: sym });
                }
            }
        }
    }

    let mut starts: Vec<CandidateNode> = strong.keys().copied().collect();
    starts.sort_by_key(|n| (n.cell, n.symbol));

    for start in starts {
        // BFS alternating strong -> weak -> strong ... ending with a strong link
        let mut queue: VecDeque<(CandidateNode, bool, Vec<CandidateNode>)> = VecDeque::new();
        let mut visited: HashSet<(CandidateNode, bool)> = HashSet::new();

        for &nxt in strong.get(&start).into_iter().flatten() {
            visited.insert((nxt, false));
            queue.push_back((nxt, false, vec![start, nxt]));
        }

        while let Some((curr, next_strong, path)) = queue.pop_front() {
            if !next_strong && path.len() >= 4 {
                // Type 1 AIC: start and curr hold the same symbol -> eliminate from common peers
                if start.symbol == curr.symbol && start.cell != curr.cell {
                    let sym = start.symbol;
                    let elims: Vec<CandidateElimination> = (0..board.cell_count)
                        .filter(|&c| {
                            c != start.cell
                                && c != curr.cell
                                && board.grid[c] == 0
                                && board.candidates[c].contains(sym)
                                && board.are_peers(graph, c, start.cell)
                                && board.are_peers(graph, c, curr.cell)
                        })
                        .map(|c| CandidateElimination { cell: c, symbol: sym })
                        .collect();
                    if !elims.is_empty() {
                        return Some(build_aic_step(board, step_idx, &path, elims, "Type 1"));
                    }
                }
                // Type 2 AIC: start and curr are in different cells, start.cell sees curr (same sym? no, Type 2:
                // if start.cell sees curr.cell? No: if start.cell != curr.cell and start.symbol != curr.symbol,
                // if start.cell sees curr.cell AND start.cell has curr.symbol -> Wait: if start.symbol is FALSE,
                // curr.symbol is TRUE in curr.cell, eliminating curr.symbol from start.cell; AND if curr.symbol is FALSE,
                // start.symbol is TRUE in start.cell! Wait: if start=(A,x), curr=(B,y), and A sees B:
                // Either (A,x) is true OR (B,y) is true. If B also contains x and A sees B, then (B,x) cannot be true?
                // Let's check: if (B,x) were true -> (A,x) is false (A sees B) -> chain forces (B,y) true -> contradiction in B!
                // Therefore (B,x) is eliminated, and symmetrically (A,y) is eliminated!)
                if start.symbol != curr.symbol && board.are_peers(graph, start.cell, curr.cell) {
                    let mut elims = Vec::new();
                    if board.candidates[curr.cell].contains(start.symbol) {
                        elims.push(CandidateElimination {
                            cell: curr.cell,
                            symbol: start.symbol,
                        });
                    }
                    if board.candidates[start.cell].contains(curr.symbol) {
                        elims.push(CandidateElimination {
                            cell: start.cell,
                            symbol: curr.symbol,
                        });
                    }
                    if !elims.is_empty() {
                        return Some(build_aic_step(board, step_idx, &path, elims, "Type 2"));
                    }
                }
            }

            if path.len() >= MAX_NODES {
                continue;
            }

            if next_strong {
                for &nxt in strong.get(&curr).into_iter().flatten() {
                    if !path.contains(&nxt) && visited.insert((nxt, false)) {
                        let mut np = path.clone();
                        np.push(nxt);
                        queue.push_back((nxt, false, np));
                    }
                }
            } else {
                for &nxt in weak.get(&curr).into_iter().flatten() {
                    if !path.contains(&nxt) && visited.insert((nxt, true)) {
                        let mut np = path.clone();
                        np.push(nxt);
                        queue.push_back((nxt, true, np));
                    }
                }
            }
        }
    }
    None
}

fn build_aic_step(
    board: &TutorBoard,
    step_idx: usize,
    path: &[CandidateNode],
    elims: Vec<CandidateElimination>,
    kind: &str,
) -> DeductionStep {
    let (tier, weight) = TechniqueKind::XyChain.weight();
    let mut links = Vec::new();
    for (i, w) in path.windows(2).enumerate() {
        links.push(InferenceLink {
            from_cell: w[0].cell,
            to_cell: w[1].cell,
            symbol: w[0].symbol,
            strong: i % 2 == 0,
        });
    }
    let mut hl: Vec<usize> = path.iter().map(|n| n.cell).collect();
    hl.dedup();
    let chain_desc = path
        .iter()
        .map(|n| format!("{}({})", board.format_cell(n.cell), n.symbol))
        .collect::<Vec<_>>()
        .join(" - ");
    DeductionStep {
        step_index: step_idx,
        technique: TechniqueKind::XyChain,
        tier,
        weight: weight + 15,
        placements: Vec::new(),
        eliminations: elims,
        highlight_cells: hl,
        highlight_houses: Vec::new(),
        links,
        explanation: format!(
            "Alternating Inference Chain ({kind}): {chain_desc} eliminates conflicting candidates."
        ),
    }
}
