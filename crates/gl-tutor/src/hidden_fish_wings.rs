//! Extended human-logic deduction patterns: Skyscraper, 2-String Kite, Remote Pairs, and Sashimi X-Wing.

use crate::model::{
    CandidateElimination, DeductionStep, InferenceLink, TechniqueKind, TechniqueTier, TutorBoard,
};
use gl_core::{HouseKind, RuleGraph};
use std::collections::VecDeque;

fn cell_label(cell: usize, size: usize) -> String {
    format!("R{}C{}", cell / size + 1, cell % size + 1)
}

fn region_house_id(graph: &RuleGraph, cell: usize) -> Option<usize> {
    graph.cell_membership[cell]
        .houses
        .iter()
        .copied()
        .find(|&hid| matches!(graph.houses[hid].kind, HouseKind::Block | HouseKind::JigsawRegion))
}

/// Finds a Skyscraper pattern for candidate `sym`:
/// Two conjugate pairs in parallel rows (or columns) sharing one aligned column (or row),
/// eliminating `sym` from cells seeing both unaligned roof cells.
pub fn find_skyscraper(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    for row_mode in [true, false] {
        let target_kind = if row_mode { HouseKind::Row } else { HouseKind::Column };
        for sym in 1..=(size as u16) {
            let mut pairs: Vec<(usize, usize, usize, usize)> = Vec::new();
            for h in &graph.houses {
                if h.kind != target_kind {
                    continue;
                }
                let mut holders = Vec::new();
                for &c in &h.cells {
                    if board.grid[c] == 0 && board.candidates[c].contains(sym) {
                        holders.push(c);
                    }
                }
                if holders.len() == 2 {
                    let a = holders[0];
                    let b = holders[1];
                    let pos_a = if row_mode { a % size } else { a / size };
                    let pos_b = if row_mode { b % size } else { b / size };
                    pairs.push((a, b, pos_a, pos_b));
                }
            }

            for i in 0..pairs.len() {
                for j in (i + 1)..pairs.len() {
                    let (a1, b1, p1, q1) = pairs[i];
                    let (a2, b2, p2, q2) = pairs[j];
                    // Exactly one orthogonal coordinate must align, and the other must differ
                    let (base1, roof1, base2, roof2) = if p1 == p2 && q1 != q2 {
                        (a1, b1, a2, b2)
                    } else if p1 == q2 && q1 != p2 {
                        (a1, b1, b2, a2)
                    } else if q1 == p2 && p1 != q2 {
                        (b1, a1, a2, b2)
                    } else if q1 == q2 && p1 != p2 {
                        (b1, a1, b2, a2)
                    } else {
                        continue;
                    };

                    let mut eliminations = Vec::new();
                    for cell in 0..board.cell_count {
                        if cell == roof1 || cell == roof2 || cell == base1 || cell == base2 {
                            continue;
                        }
                        if board.grid[cell] == 0
                            && board.candidates[cell].contains(sym)
                            && board.are_peers(graph, cell, roof1)
                            && board.are_peers(graph, cell, roof2)
                        {
                            eliminations.push(CandidateElimination { cell, symbol: sym });
                        }
                    }

                    if !eliminations.is_empty() {
                        let (_, w) = TechniqueKind::XChain.weight();
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::XChain,
                            tier: TechniqueTier::Chains,
                            weight: w.saturating_sub(15),
                            placements: Vec::new(),
                            eliminations,
                            highlight_cells: vec![base1, base2, roof1, roof2],
                            highlight_houses: Vec::new(),
                            links: vec![
                                InferenceLink {
                                    from_cell: base1,
                                    to_cell: roof1,
                                    symbol: sym,
                                    strong: true,
                                },
                                InferenceLink {
                                    from_cell: base1,
                                    to_cell: base2,
                                    symbol: sym,
                                    strong: false,
                                },
                                InferenceLink {
                                    from_cell: base2,
                                    to_cell: roof2,
                                    symbol: sym,
                                    strong: true,
                                },
                            ],
                            explanation: format!(
                                "Skyscraper on digit {} with base {}--{} and roofs {}, {} eliminates {} from cells seeing both roofs.",
                                sym,
                                cell_label(base1, size),
                                cell_label(base2, size),
                                cell_label(roof1, size),
                                cell_label(roof2, size),
                                sym
                            ),
                        });
                    }
                }
            }
        }
    }
    None
}

/// Finds a 2-String Kite on digit `sym` combining one row conjugate pair and one column conjugate pair
/// whose inner endpoints share the same region, eliminating `sym` from the outer intersection.
pub fn find_two_string_kite(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    for sym in 1..=(size as u16) {
        let mut row_pairs = Vec::new();
        let mut col_pairs = Vec::new();
        for h in &graph.houses {
            let mut holders = Vec::new();
            for &c in &h.cells {
                if board.grid[c] == 0 && board.candidates[c].contains(sym) {
                    holders.push(c);
                }
            }
            if holders.len() == 2 {
                match h.kind {
                    HouseKind::Row => row_pairs.push((holders[0], holders[1])),
                    HouseKind::Column => col_pairs.push((holders[0], holders[1])),
                    _ => {}
                }
            }
        }

        for &(ra, rb) in &row_pairs {
            for &(ca, cb) in &col_pairs {
                if ra == ca || ra == cb || rb == ca || rb == cb {
                    continue;
                }
                for &(r_in, r_out) in &[(ra, rb), (rb, ra)] {
                    for &(c_in, c_out) in &[(ca, cb), (cb, ca)] {
                        let Some(r_reg) = region_house_id(graph, r_in) else { continue; };
                        let Some(c_reg) = region_house_id(graph, c_in) else { continue; };
                        if r_reg != c_reg {
                            continue;
                        }
                        if board.are_peers(graph, r_out, c_out) {
                            continue;
                        }
                        let mut eliminations = Vec::new();
                        for target in 0..board.cell_count {
                            if target == r_out || target == c_out || target == r_in || target == c_in {
                                continue;
                            }
                            if board.grid[target] == 0
                                && board.candidates[target].contains(sym)
                                && board.are_peers(graph, target, r_out)
                                && board.are_peers(graph, target, c_out)
                            {
                                eliminations.push(CandidateElimination { cell: target, symbol: sym });
                            }
                        }
                        if !eliminations.is_empty() {
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::XChain,
                                tier: TechniqueTier::Chains,
                                weight: 95,
                                placements: Vec::new(),
                                eliminations,
                                highlight_cells: vec![r_out, r_in, c_in, c_out],
                                highlight_houses: Vec::new(),
                                links: vec![
                                    InferenceLink {
                                        from_cell: r_out,
                                        to_cell: r_in,
                                        symbol: sym,
                                        strong: true,
                                    },
                                    InferenceLink {
                                        from_cell: r_in,
                                        to_cell: c_in,
                                        symbol: sym,
                                        strong: false,
                                    },
                                    InferenceLink {
                                        from_cell: c_in,
                                        to_cell: c_out,
                                        symbol: sym,
                                        strong: true,
                                    },
                                ],
                                explanation: format!(
                                    "2-String Kite on digit {} via region-linked {} and {} forces one of {}, {} to hold {}.",
                                    sym,
                                    cell_label(r_in, size),
                                    cell_label(c_in, size),
                                    cell_label(r_out, size),
                                    cell_label(c_out, size),
                                    sym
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

/// Finds Remote Pairs chains of identical bivalue cells `{a, b}` at odd parity distance (`len >= 4` cells),
/// eliminating `a` and `b` from any cell seeing both chain endpoints.
pub fn find_remote_pairs(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    let mut bivalue_groups: Vec<((u16, u16), Vec<usize>)> = Vec::new();

    for cell in 0..board.cell_count {
        if board.grid[cell] != 0 || board.candidates[cell].len() != 2 {
            continue;
        }
        let mut iter = board.candidates[cell].iter();
        let a = iter.next()?;
        let b = iter.next()?;
        let key = (a, b);
        if let Some((_, list)) = bivalue_groups.iter_mut().find(|(k, _)| *k == key) {
            list.push(cell);
        } else {
            bivalue_groups.push((key, vec![cell]));
        }
    }

    for ((a, b), cells) in bivalue_groups {
        if cells.len() < 4 {
            continue;
        }
        for &start in &cells {
            let mut color = vec![0i8; board.cell_count];
            let mut parent = vec![usize::MAX; board.cell_count];
            let mut queue = VecDeque::new();
            color[start] = 1;
            queue.push_back((start, 0usize));

            let mut component = Vec::new();
            while let Some((curr, depth)) = queue.pop_front() {
                component.push((curr, depth));
                for &next in &cells {
                    if color[next] == 0 && board.are_peers(graph, curr, next) {
                        color[next] = -color[curr];
                        parent[next] = curr;
                        queue.push_back((next, depth + 1));
                    }
                }
            }

            for &(end, depth) in &component {
                if depth < 3 || color[end] != -color[start] {
                    continue;
                }
                let mut eliminations = Vec::new();
                for target in 0..board.cell_count {
                    if board.grid[target] != 0 || color[target] != 0 {
                        continue;
                    }
                    if board.are_peers(graph, target, start) && board.are_peers(graph, target, end) {
                        if board.candidates[target].contains(a) {
                            eliminations.push(CandidateElimination { cell: target, symbol: a });
                        }
                        if board.candidates[target].contains(b) {
                            eliminations.push(CandidateElimination { cell: target, symbol: b });
                        }
                    }
                }
                if !eliminations.is_empty() {
                    let mut links = Vec::new();
                    let mut highlight = Vec::new();
                    let mut cur = end;
                    while cur != usize::MAX {
                        highlight.push(cur);
                        let p = parent[cur];
                        if p != usize::MAX {
                            links.push(InferenceLink {
                                from_cell: p,
                                to_cell: cur,
                                symbol: a,
                                strong: true,
                            });
                        }
                        cur = p;
                    }
                    return Some(DeductionStep {
                        step_index: step_idx,
                        technique: TechniqueKind::XyChain,
                        tier: TechniqueTier::Chains,
                        weight: 105,
                        placements: Vec::new(),
                        eliminations,
                        highlight_cells: highlight,
                        highlight_houses: Vec::new(),
                        links,
                        explanation: format!(
                            "Remote Pairs chain of {{{}, {}}} between opposite-parity endpoints {} and {} eliminates both digits from shared peers.",
                            a,
                            b,
                            cell_label(start, size),
                            cell_label(end, size)
                        ),
                    });
                }
            }
        }
    }
    None
}

/// Finds a Sashimi X-Wing on digit `sym` where two parallel lines align one cover line cleanly
/// while the second cover corner is incomplete and balanced by fins inside a single region.
pub fn find_sashimi_x_wing(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    let size = board.size;
    if size < 4 {
        return None;
    }

    for row_based in [true, false] {
        for sym in 1..=(size as u16) {
            let mut exact2: Vec<(usize, usize, usize)> = Vec::new();
            let mut finned_lines: Vec<(usize, Vec<usize>)> = Vec::new();

            for line in 0..size {
                let mut coords = Vec::new();
                for cross in 0..size {
                    let cell = if row_based { line * size + cross } else { cross * size + line };
                    if board.grid[cell] == 0 && board.candidates[cell].contains(sym) {
                        coords.push(cross);
                    }
                }
                if coords.len() == 2 {
                    exact2.push((line, coords[0], coords[1]));
                } else if coords.len() >= 2 && coords.len() <= 4 {
                    finned_lines.push((line, coords));
                }
            }

            for &(base_l, c1, c2) in &exact2 {
                for (fin_l, fin_coords) in &finned_lines {
                    if *fin_l == base_l {
                        continue;
                    }
                    // Sashimi: fin_line hits either c1 or c2 (or both), leaving extras only in one region
                    for &(anchor_c, target_c) in &[(c1, c2), (c2, c1)] {
                        if !fin_coords.contains(&anchor_c) {
                            continue;
                        }
                        let fins: Vec<usize> = fin_coords
                            .iter()
                            .copied()
                            .filter(|&x| x != anchor_c && x != target_c)
                            .collect();
                        if fins.is_empty() {
                            continue;
                        }
                        let fin_cells: Vec<usize> = fins
                            .iter()
                            .map(|&fc| if row_based { fin_l * size + fc } else { fc * size + fin_l })
                            .collect();
                        let Some(fin_reg) = region_house_id(graph, fin_cells[0]) else {
                            continue;
                        };
                        if fin_cells.iter().any(|&fc| region_house_id(graph, fc) != Some(fin_reg)) {
                            continue;
                        }
                        let target_corner = if row_based {
                            fin_l * size + target_c
                        } else {
                            target_c * size + fin_l
                        };
                        if region_house_id(graph, target_corner) != Some(fin_reg) {
                            continue;
                        }

                        let mut eliminations = Vec::new();
                        for &cand in &graph.houses[fin_reg].cells {
                            if fin_cells.contains(&cand) || board.grid[cand] != 0 || !board.candidates[cand].contains(sym) {
                                continue;
                            }
                            let aligned_with_target = if row_based {
                                cand % size == target_c
                            } else {
                                cand / size == target_c
                            };
                            if aligned_with_target && cand != (if row_based { base_l * size + target_c } else { target_c * size + base_l }) {
                                eliminations.push(CandidateElimination { cell: cand, symbol: sym });
                            }
                        }

                        if !eliminations.is_empty() {
                            let mut hl = vec![
                                if row_based { base_l * size + c1 } else { c1 * size + base_l },
                                if row_based { base_l * size + c2 } else { c2 * size + base_l },
                                if row_based { fin_l * size + anchor_c } else { anchor_c * size + fin_l },
                            ];
                            hl.extend(fin_cells.iter().copied());
                            return Some(DeductionStep {
                                step_index: step_idx,
                                technique: TechniqueKind::XWing,
                                tier: TechniqueTier::FishAndWings,
                                weight: 72,
                                placements: Vec::new(),
                                eliminations,
                                highlight_cells: hl,
                                highlight_houses: Vec::new(),
                                links: Vec::new(),
                                explanation: format!(
                                    "Sashimi X-Wing on digit {} with fin(s) confined to Region {} eliminates {} in cover line cells.",
                                    sym,
                                    fin_reg + 1,
                                    sym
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
