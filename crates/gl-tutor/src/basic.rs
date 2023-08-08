//! Basic and intermediate human techniques: Singles, Locked Candidates, and Naked/Hidden Subsets.

use crate::model::{
    CandidateElimination, CellPlacement, DeductionStep, TechniqueKind, TutorBoard,
};
use gl_core::{CandidateSet, HouseKind, RuleGraph};

/// Finds a Naked Single (cell with exactly one candidate).
pub fn find_naked_single(board: &TutorBoard, graph: &RuleGraph, step_idx: usize) -> Option<DeductionStep> {
    let _ = graph;
    for cell in 0..board.cell_count {
        if board.grid[cell] == 0 && board.candidates[cell].len() == 1 {
            let sym = board.candidates[cell].first()?;
            let (tier, weight) = TechniqueKind::NakedSingle.weight();
            return Some(DeductionStep {
                step_index: step_idx,
                technique: TechniqueKind::NakedSingle,
                tier,
                weight,
                placements: vec![CellPlacement { cell, symbol: sym }],
                eliminations: Vec::new(),
                highlight_cells: vec![cell],
                highlight_houses: Vec::new(),
                links: Vec::new(),
                explanation: format!(
                    "Naked Single: {} has only candidate {sym} remaining.",
                    board.format_cell(cell)
                ),
            });
        }
    }
    None
}

/// Finds a Hidden Single across any full-alphabet house (Row, Column, Block, Jigsaw, Diagonal).
pub fn find_hidden_single(board: &TutorBoard, graph: &RuleGraph, step_idx: usize) -> Option<DeductionStep> {
    for house in graph.full_houses() {
        for sym in 1..=(board.size as u16) {
            let mut already_placed = false;
            let mut holder: Option<usize> = None;
            let mut count = 0usize;
            for &c in &house.cells {
                if board.grid[c] == sym {
                    already_placed = true;
                    break;
                }
                if board.grid[c] == 0 && board.candidates[c].contains(sym) {
                    count += 1;
                    holder = Some(c);
                    if count > 1 {
                        break;
                    }
                }
            }
            if !already_placed && count == 1 {
                if let Some(cell) = holder {
                    let (tier, weight) = TechniqueKind::HiddenSingle.weight();
                    return Some(DeductionStep {
                        step_index: step_idx,
                        technique: TechniqueKind::HiddenSingle,
                        tier,
                        weight,
                        placements: vec![CellPlacement { cell, symbol: sym }],
                        eliminations: Vec::new(),
                        highlight_cells: vec![cell],
                        highlight_houses: vec![house.label.clone()],
                        links: Vec::new(),
                        explanation: format!(
                            "Hidden Single in {}: {} is the only cell where symbol {sym} can go.",
                            house.label,
                            board.format_cell(cell)
                        ),
                    });
                }
            }
        }
    }
    None
}

/// Finds Locked Candidates:
/// - Pointing: all candidates of `sym` in a Block/Jigsaw/Diagonal lie in one Row or Column -> eliminate from rest of Row/Col.
/// - Claiming: all candidates of `sym` in a Row or Column lie in one Block/Jigsaw -> eliminate from rest of Block/Jigsaw.
pub fn find_locked_candidates(
    board: &TutorBoard,
    graph: &RuleGraph,
    step_idx: usize,
) -> Option<DeductionStep> {
    // Pass 1: Pointing (Region -> Line)
    for src in graph.full_houses() {
        if !matches!(
            src.kind,
            HouseKind::Block | HouseKind::JigsawRegion | HouseKind::MainDiagonal | HouseKind::AntiDiagonal
        ) {
            continue;
        }
        for sym in 1..=(board.size as u16) {
            let locs: Vec<usize> = src
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if locs.len() < 2 {
                continue;
            }
            for dst in graph.full_houses() {
                if !matches!(dst.kind, HouseKind::Row | HouseKind::Column) {
                    continue;
                }
                if locs.iter().all(|c| dst.cells.contains(c)) {
                    let elims: Vec<CandidateElimination> = dst
                        .cells
                        .iter()
                        .copied()
                        .filter(|c| !src.cells.contains(c))
                        .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                        .map(|c| CandidateElimination { cell: c, symbol: sym })
                        .collect();
                    if !elims.is_empty() {
                        let (tier, weight) = TechniqueKind::PointingLocked.weight();
                        let elim_desc = board.format_cells(
                            &elims.iter().map(|e| e.cell).collect::<Vec<_>>(),
                        );
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::PointingLocked,
                            tier,
                            weight,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: locs.clone(),
                            highlight_houses: vec![src.label.clone(), dst.label.clone()],
                            links: Vec::new(),
                            explanation: format!(
                                "Pointing Candidates: in {}, all {sym} candidates ({}) lie in {}, eliminating {sym} from {}.",
                                src.label,
                                board.format_cells(&locs),
                                dst.label,
                                elim_desc
                            ),
                        });
                    }
                }
            }
        }
    }

    // Pass 2: Claiming (Line -> Block/Region)
    for src in graph.full_houses() {
        if !matches!(src.kind, HouseKind::Row | HouseKind::Column) {
            continue;
        }
        for sym in 1..=(board.size as u16) {
            let locs: Vec<usize> = src
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if locs.len() < 2 {
                continue;
            }
            for dst in graph.full_houses() {
                if !matches!(dst.kind, HouseKind::Block | HouseKind::JigsawRegion) {
                    continue;
                }
                if locs.iter().all(|c| dst.cells.contains(c)) {
                    let elims: Vec<CandidateElimination> = dst
                        .cells
                        .iter()
                        .copied()
                        .filter(|c| !src.cells.contains(c))
                        .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                        .map(|c| CandidateElimination { cell: c, symbol: sym })
                        .collect();
                    if !elims.is_empty() {
                        let (tier, weight) = TechniqueKind::ClaimingLocked.weight();
                        let elim_desc = board.format_cells(
                            &elims.iter().map(|e| e.cell).collect::<Vec<_>>(),
                        );
                        return Some(DeductionStep {
                            step_index: step_idx,
                            technique: TechniqueKind::ClaimingLocked,
                            tier,
                            weight,
                            placements: Vec::new(),
                            eliminations: elims,
                            highlight_cells: locs.clone(),
                            highlight_houses: vec![src.label.clone(), dst.label.clone()],
                            links: Vec::new(),
                            explanation: format!(
                                "Claiming Candidates: in {}, all {sym} candidates ({}) belong to {}, eliminating {sym} from {}.",
                                src.label,
                                board.format_cells(&locs),
                                dst.label,
                                elim_desc
                            ),
                        });
                    }
                }
            }
        }
    }
    None
}

/// Finds Naked Subsets of size `subset_len` (`2` = Pair, `3` = Triple, `4` = Quad).
pub fn find_naked_subset(
    board: &TutorBoard,
    graph: &RuleGraph,
    subset_len: usize,
    step_idx: usize,
) -> Option<DeductionStep> {
    let technique = match subset_len {
        2 => TechniqueKind::NakedPair,
        3 => TechniqueKind::NakedTriple,
        4 => TechniqueKind::NakedQuad,
        _ => return None,
    };

    for house in &graph.houses {
        let open: Vec<usize> = house
            .cells
            .iter()
            .copied()
            .filter(|&c| {
                board.grid[c] == 0
                    && board.candidates[c].len() >= 2
                    && board.candidates[c].len() <= subset_len
            })
            .collect();
        if open.len() < subset_len {
            continue;
        }
        let all_open: Vec<usize> = house
            .cells
            .iter()
            .copied()
            .filter(|&c| board.grid[c] == 0)
            .collect();

        let mut combo = Vec::with_capacity(subset_len);
        if let Some(step) = search_naked_combo(
            0,
            subset_len,
            &open,
            &all_open,
            board,
            &house.label,
            technique,
            step_idx,
            &mut combo,
        ) {
            return Some(step);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn search_naked_combo(
    start: usize,
    k: usize,
    open: &[usize],
    all_open: &[usize],
    board: &TutorBoard,
    house_label: &str,
    technique: TechniqueKind,
    step_idx: usize,
    combo: &mut Vec<usize>,
) -> Option<DeductionStep> {
    if combo.len() == k {
        let mut union = CandidateSet::empty(board.size);
        for &c in combo.iter() {
            union.union_with(&board.candidates[c]);
            if union.len() > k {
                return None;
            }
        }
        if union.len() != k {
            return None;
        }
        let mut elims = Vec::new();
        for &other in all_open {
            if combo.contains(&other) {
                continue;
            }
            for sym in union.iter() {
                if board.candidates[other].contains(sym) {
                    elims.push(CandidateElimination {
                        cell: other,
                        symbol: sym,
                    });
                }
            }
        }
        if !elims.is_empty() {
            let (tier, weight) = technique.weight();
            let syms = union
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(",");
            return Some(DeductionStep {
                step_index: step_idx,
                technique,
                tier,
                weight,
                placements: Vec::new(),
                eliminations: elims,
                highlight_cells: combo.clone(),
                highlight_houses: vec![house_label.to_string()],
                links: Vec::new(),
                explanation: format!(
                    "{} in {}: cells {} lock candidates {{{syms}}}, eliminating them from other cells in {house_label}.",
                    technique.display_name(),
                    house_label,
                    board.format_cells(combo)
                ),
            });
        }
        return None;
    }

    for i in start..open.len() {
        combo.push(open[i]);
        if let Some(found) = search_naked_combo(
            i + 1,
            k,
            open,
            all_open,
            board,
            house_label,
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

/// Finds Hidden Subsets of size `subset_len` (`2` = Pair, `3` = Triple, `4` = Quad).
pub fn find_hidden_subset(
    board: &TutorBoard,
    graph: &RuleGraph,
    subset_len: usize,
    step_idx: usize,
) -> Option<DeductionStep> {
    let technique = match subset_len {
        2 => TechniqueKind::HiddenPair,
        3 => TechniqueKind::HiddenTriple,
        4 => TechniqueKind::HiddenQuad,
        _ => return None,
    };

    for house in graph.full_houses() {
        let mut cand_symbols: Vec<(u16, Vec<usize>)> = Vec::new();
        for sym in 1..=(board.size as u16) {
            let cells: Vec<usize> = house
                .cells
                .iter()
                .copied()
                .filter(|&c| board.grid[c] == 0 && board.candidates[c].contains(sym))
                .collect();
            if cells.len() >= 2 && cells.len() <= subset_len {
                cand_symbols.push((sym, cells));
            }
        }
        if cand_symbols.len() < subset_len {
            continue;
        }
        let mut combo = Vec::with_capacity(subset_len);
        if let Some(step) = search_hidden_combo(
            0,
            subset_len,
            &cand_symbols,
            board,
            &house.label,
            technique,
            step_idx,
            &mut combo,
        ) {
            return Some(step);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn search_hidden_combo(
    start: usize,
    k: usize,
    cand_symbols: &[(u16, Vec<usize>)],
    board: &TutorBoard,
    house_label: &str,
    technique: TechniqueKind,
    step_idx: usize,
    combo: &mut Vec<usize>,
) -> Option<DeductionStep> {
    if combo.len() == k {
        let mut cell_union: Vec<usize> = Vec::new();
        let mut sym_set = CandidateSet::empty(board.size);
        for &idx in combo.iter() {
            let (sym, ref cells) = cand_symbols[idx];
            sym_set.insert(sym);
            for &c in cells {
                if !cell_union.contains(&c) {
                    cell_union.push(c);
                    if cell_union.len() > k {
                        return None;
                    }
                }
            }
        }
        if cell_union.len() != k {
            return None;
        }
        let mut elims = Vec::new();
        for &c in &cell_union {
            for sym in board.candidates[c].iter() {
                if !sym_set.contains(sym) {
                    elims.push(CandidateElimination { cell: c, symbol: sym });
                }
            }
        }
        if !elims.is_empty() {
            let (tier, weight) = technique.weight();
            let syms = sym_set
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(",");
            return Some(DeductionStep {
                step_index: step_idx,
                technique,
                tier,
                weight,
                placements: Vec::new(),
                eliminations: elims,
                highlight_cells: cell_union.clone(),
                highlight_houses: vec![house_label.to_string()],
                links: Vec::new(),
                explanation: format!(
                    "{} in {}: symbols {{{syms}}} appear only in {}, eliminating other candidates from those cells.",
                    technique.display_name(),
                    house_label,
                    board.format_cells(&cell_union)
                ),
            });
        }
        return None;
    }

    for i in start..cand_symbols.len() {
        combo.push(i);
        if let Some(found) = search_hidden_combo(
            i + 1,
            k,
            cand_symbols,
            board,
            house_label,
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
