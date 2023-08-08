//! Fish (X-Wing, Swordfish, Jellyfish) and Wing (XY-Wing, XYZ-Wing, W-Wing) deductions.

use crate::model::{CandidateElimination, DeductionStep, InferenceLink, TechniqueKind, TutorBoard};
use gl_core::RuleGraph;

/// Finds basic fish of order `order` (`2` = X-Wing, `3` = Swordfish, `4` = Jellyfish)
/// over rows (eliminating in columns) and columns (eliminating in rows).
pub fn find_basic_fish(
    board: &TutorBoard,
    graph: &RuleGraph,
    order: usize,
    step_idx: usize,
) -> Option<DeductionStep> {
    let technique = match order {
        2 => TechniqueKind::XWing,
        3 => TechniqueKind::Swordfish,
        4 => TechniqueKind::Jellyfish,
        _ => return None,
    };
    let _ = graph;
    let size = board.size;
    if size < order * 2 {
        return None;
    }

    for row_based in [true, false] {
        for sym in 1..=(size as u16) {
            let mut base_lines: Vec<(usize, Vec<usize>)> = Vec::new();
            for line in 0..size {
                let mut cover_positions = Vec::new();
                for other in 0..size {
                    let cell = if row_based {
                        line * size + other
                    } else {
                        other * size + line
                    };
                    if board.grid[cell] == 0 && board.candidates[cell].contains(sym) {
                        cover_positions.push(other);
                    }
                }
                if cover_positions.len() >= 2 && cover_positions.len() <= order {
                    base_lines.push((line, cover_positions));
                }
            }
            if base_lines.len() < order {
                continue;
            }
            let mut combo = Vec::with_capacity(order);
            if let Some(step) = search_fish(
                0,
                order,
                row_based,
                sym,
                &base_lines,
                board,
                technique,
                step_idx,
                &mut combo,
            ) {
                return Some(step);
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn search_fish(
    start: usize,
    order: usize,
    row_based: bool,
    sym: u16,
    base_lines: &[(usize, Vec<usize>)],
    board: &TutorBoard,
    technique: TechniqueKind,
    step_idx: usize,
    combo: &mut Vec<usize>,
) -> Option<DeductionStep> {
    if combo.len() == order {
        let mut cover_union: Vec<usize> = Vec::new();
        let mut chosen_base = Vec::with_capacity(order);
        let mut highlight_cells = Vec::new();
        for &idx in combo.iter() {
            let (base, ref covers) = base_lines[idx];
            chosen_base.push(base);
            for &cov in covers {
                if !cover_union.contains(&cov) {
                    cover_union.push(cov);
                    if cover_union.len() > order {
                        return None;
                    }
                }
                let cell = if row_based {
                    base * board.size + cov
                } else {
                    cov * board.size + base
                };
                highlight_cells.push(cell);
            }
        }
        if cover_union.len() != order {
            return None;
        }

        let mut elims = Vec::new();
        for &cov in &cover_union {
            for pos in 0..board.size {
                if chosen_base.contains(&pos) {
                    continue;
                }
                let cell = if row_based {
                    pos * board.size + cov
                } else {
                    cov * board.size + pos
                };
                if board.grid[cell] == 0 && board.candidates[cell].contains(sym) {
                    elims.push(CandidateElimination { cell, symbol: sym });
                }
            }
        }
        if !elims.is_empty() {
            let (tier, weight) = technique.weight();
            let base_kind = if row_based { "Rows" } else { "Cols" };
            let cover_kind = if row_based { "Cols" } else { "Rows" };
            let base_list = chosen_base
                .iter()
                .map(|x| (x + 1).to_string())
                .collect::<Vec<_>>()
                .join(",");
            let cov_list = cover_union
                .iter()
                .map(|x| (x + 1).to_string())
                .collect::<Vec<_>>()
                .join(",");
            return Some(DeductionStep {
                step_index: step_idx,
                technique,
                tier,
                weight,
                placements: Vec::new(),
                eliminations: elims,
                highlight_cells,
                highlight_houses: Vec::new(),
                links: Vec::new(),
                explanation: format!(
                    "{} on symbol {sym}: {base_kind} [{base_list}] lock {sym} into {cover_kind} [{cov_list}], eliminating {sym} elsewhere in those cover lines.",
                    technique.display_name()
                ),
            });
        }
        return None;
    }

    for i in start..base_lines.len() {
        combo.push(i);
        if let Some(found) = search_fish(
            i + 1,
            order,
            row_based,
            sym,
            base_lines,
            board,
            technique,
            step_idx,
            combo,
        ) {
            return Some(found);
        }
        combo.pop();
    }
    None
}

/// Finds an XY-Wing: pivot cell {X, Y} sees pincer1 {X, Z} and pincer2 {Y, Z},
/// eliminating Z from all cells seeing both pincer1 and pincer2.
pub fn find_xy_wing(board: &TutorBoard, graph: &RuleGraph, step_idx: usize) -> Option<DeductionStep> {
    let bivalue: Vec<usize> = (0..board.cell_count)
        .filter(|&c| board.grid[c] == 0 && board.candidates[c].len() == 2)
        .collect();

    for &pivot in &bivalue {
        let p_syms = board.candidates[pivot].to_vec();
        let (x, y) = (p_syms[0], p_syms[1]);
        let wing_peers: Vec<usize> = graph.cell_membership[pivot]
            .all_inequality_peers
            .iter()
            .copied()
            .filter(|&c| board.grid[c] == 0 && board.candidates[c].len() == 2)
            .collect();

        for i in 0..wing_peers.len() {
            let p1 = wing_peers[i];
            let s1 = &board.candidates[p1];
            let z_opt = if s1.contains(x) && !s1.contains(y) {
                s1.iter().find(|&v| v != x)
            } else if s1.contains(y) && !s1.contains(x) {
                s1.iter().find(|&v| v != y)
            } else {
                None
            };
            let Some(z) = z_opt else { continue };
            let shared_with_p1 = if s1.contains(x) { x } else { y };
            let needed_from_pivot = if shared_with_p1 == x { y } else { x };

            for &p2 in wing_peers.iter().skip(i + 1) {
                let s2 = &board.candidates[p2];
                if !(s2.contains(needed_from_pivot) && s2.contains(z)) {
                    continue;
                }
                let elims: Vec<CandidateElimination> = (0..board.cell_count)
                    .filter(|&c| {
                        c != pivot
                            && c != p1
                            && c != p2
                            && board.grid[c] == 0
                            && board.candidates[c].contains(z)
                            && board.are_peers(graph, c, p1)
                            && board.are_peers(graph, c, p2)
                    })
                    .map(|c| CandidateElimination { cell: c, symbol: z })
                    .collect();
                if !elims.is_empty() {
                    let (tier, weight) = TechniqueKind::XyWing.weight();
                    return Some(DeductionStep {
                        step_index: step_idx,
                        technique: TechniqueKind::XyWing,
                        tier,
                        weight,
                        placements: Vec::new(),
                        eliminations: elims,
                        highlight_cells: vec![pivot, p1, p2],
                        highlight_houses: Vec::new(),
                        links: vec![
                            InferenceLink {
                                from_cell: pivot,
                                to_cell: p1,
                                symbol: shared_with_p1,
                                strong: false,
                            },
                            InferenceLink {
                                from_cell: pivot,
                                to_cell: p2,
                                symbol: needed_from_pivot,
                                strong: false,
                            },
                        ],
                        explanation: format!(
                            "XY-Wing: pivot {} {{{x},{y}}} with wings {} and {} forces {z} in one of the wings, eliminating {z} from common peers.",
                            board.format_cell(pivot),
                            board.format_cell(p1),
                            board.format_cell(p2)
                        ),
                    });
                }
            }
        }
    }
    None
}

/// Finds an XYZ-Wing: pivot {X, Y, Z} sees pincer1 {X, Z} and pincer2 {Y, Z},
/// eliminating Z from all cells seeing pivot, pincer1, and pincer2.
pub fn find_xyz_wing(board: &TutorBoard, graph: &RuleGraph, step_idx: usize) -> Option<DeductionStep> {
    for pivot in 0..board.cell_count {
        if board.grid[pivot] != 0 || board.candidates[pivot].len() != 3 {
            continue;
        }
        let p_syms = board.candidates[pivot].to_vec();
        let wing_peers: Vec<usize> = graph.cell_membership[pivot]
            .all_inequality_peers
            .iter()
            .copied()
            .filter(|&c| {
                board.grid[c] == 0
                    && board.candidates[c].len() == 2
                    && board.candidates[c].is_subset_of(&board.candidates[pivot])
            })
            .collect();

        for i in 0..wing_peers.len() {
            let p1 = wing_peers[i];
            for &p2 in wing_peers.iter().skip(i + 1) {
                let mut union = board.candidates[p1].clone();
                union.union_with(&board.candidates[p2]);
                if union != board.candidates[pivot] {
                    continue;
                }
                let mut inter = board.candidates[p1].clone();
                inter.intersect_with(&board.candidates[p2]);
                let Some(z) = inter.as_singleton() else {
                    continue;
                };
                let elims: Vec<CandidateElimination> = (0..board.cell_count)
                    .filter(|&c| {
                        c != pivot
                            && c != p1
                            && c != p2
                            && board.grid[c] == 0
                            && board.candidates[c].contains(z)
                            && board.are_peers(graph, c, pivot)
                            && board.are_peers(graph, c, p1)
                            && board.are_peers(graph, c, p2)
                    })
                    .map(|c| CandidateElimination { cell: c, symbol: z })
                    .collect();
                if !elims.is_empty() {
                    let (tier, weight) = TechniqueKind::XyzWing.weight();
                    return Some(DeductionStep {
                        step_index: step_idx,
                        technique: TechniqueKind::XyzWing,
                        tier,
                        weight,
                        placements: Vec::new(),
                        eliminations: elims,
                        highlight_cells: vec![pivot, p1, p2],
                        highlight_houses: Vec::new(),
                        links: Vec::new(),
                        explanation: format!(
                            "XYZ-Wing: pivot {} {{{},{},{}}} with wings {} and {} eliminates {z} from peers seeing all three cells.",
                            board.format_cell(pivot),
                            p_syms[0],
                            p_syms[1],
                            p_syms[2],
                            board.format_cell(p1),
                            board.format_cell(p2)
                        ),
                    });
                }
            }
        }
    }
    None
}

/// Finds a W-Wing: two identical bivalue cells {X, Y} linked via a strong link on X in some house,
/// eliminating Y from all common peers of the two endpoints.
pub fn find_w_wing(board: &TutorBoard, graph: &RuleGraph, step_idx: usize) -> Option<DeductionStep> {
    let bivalue: Vec<usize> = (0..board.cell_count)
        .filter(|&c| board.grid[c] == 0 && board.candidates[c].len() == 2)
        .collect();

    for i in 0..bivalue.len() {
        let a = bivalue[i];
        let syms = board.candidates[a].to_vec();
        let (x, y) = (syms[0], syms[1]);
        for &b in bivalue.iter().skip(i + 1) {
            if board.candidates[b] != board.candidates[a] || board.are_peers(graph, a, b) {
                continue;
            }
            // Try strong link on X (eliminating Y), then strong link on Y (eliminating X)
            for (link_sym, elim_sym) in [(x, y), (y, x)] {
                let mut found_link: Option<(String, usize, usize)> = None;
                for house in graph.full_houses() {
                    let holders: Vec<usize> = house
                        .cells
                        .iter()
                        .copied()
                        .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(link_sym))
                        .collect();
                    if holders.len() == 2 {
                        let (h0, h1) = (holders[0], holders[1]);
                        if (board.are_peers(graph, a, h0) && board.are_peers(graph, b, h1))
                            || (board.are_peers(graph, a, h1) && board.are_peers(graph, b, h0))
                        {
                            found_link = Some((house.label.clone(), h0, h1));
                            break;
                        }
                    }
                }
                if let Some((house_lbl, h0, h1)) = found_link {
                    let elims: Vec<CandidateElimination> = (0..board.cell_count)
                        .filter(|&c| {
                            c != a
                                && c != b
                                && board.grid[c] == 0
                                && board.candidates[c].contains(elim_sym)
                                && board.are_peers(graph, c, a)
                                && board.are_peers(graph, c, b)
                        })
                        .map(|c| CandidateElimination {
                            cell: c,
                            symbol: elim_sym,
                        })
                        .collect();
                    if !elims.is_empty() {
                        let (tier, weight) = TechniqueKind::WWing.weight();
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::WWing,
                            tier,
                            weight,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: vec![a, b, h0, h1],
                            highlight_houses: vec![house_lbl.clone()],
                            links: vec![InferenceLink {
                                from_cell: h0,
                                to_cell: h1,
                                symbol: link_sym,
                                strong: true,
                            }],
                            explanation: format!(
                                "W-Wing: bivalue cells {} and {} {{{x},{y}}} bridged by strong link on {link_sym} in {house_lbl} eliminate {elim_sym} from common peers.",
                                board.format_cell(a),
                                board.format_cell(b)
                            ),
                        });
                    }
                }
            }
        }
    }
    None
}
