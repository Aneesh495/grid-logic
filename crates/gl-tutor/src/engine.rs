//! Human deduction tutor engine orchestrating step discovery, replay, and bifurcation reporting.

use crate::aic::{find_aic, find_finned_x_wing};
use crate::als::find_als_xz;
use crate::basic::{
    find_hidden_single, find_hidden_subset, find_locked_candidates, find_naked_single,
    find_naked_subset,
};
use crate::chains::{find_simple_coloring, find_x_chain, find_xy_chain};
use crate::coloring_3d_medusa::find_3d_medusa;
use crate::finned_swordfish::find_finned_swordfish;
use crate::fish_wings::{find_basic_fish, find_w_wing, find_xy_wing, find_xyz_wing};
use crate::grouped_aic::find_empty_rectangle;
use crate::hidden_fish_wings::{
    find_remote_pairs, find_sashimi_x_wing, find_skyscraper, find_two_string_kite,
};
use crate::killer_advanced::{find_killer_locked_digits, find_killer_two_house_innie};
use crate::model::{
    BifurcationAdvice, DeductionStep, TechniqueKind, TechniqueTier, TutorBoard, TutorStatus,
};
use crate::sue_de_coq::find_sue_de_coq;
use crate::variants::{
    find_anti_knight_locked, find_arrow_bounds, find_killer_combination,
    find_killer_innies_outies, find_thermometer_bounds,
};
use gl_core::{validate_puzzle_spec, PuzzleSpec, RuleGraph};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Complete replayable trace and difficulty summary from a human tutor run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TutorReport {
    pub status: TutorStatus,
    pub steps: Vec<DeductionStep>,
    pub max_tier: TechniqueTier,
    pub max_technique: Option<TechniqueKind>,
    pub total_weight: u32,
    pub technique_counts: BTreeMap<String, usize>,
    pub final_grid: Vec<u16>,
    pub remaining_unassigned: usize,
    pub bifurcation: Option<BifurcationAdvice>,
}

/// Stateless human reasoning orchestrator operating purely on local candidate state.
pub struct HumanTutor;

impl HumanTutor {
    /// Discovers the single lowest-difficulty valid deduction step on `board`.
    pub fn next_step(
        board: &TutorBoard,
        graph: &RuleGraph,
        step_index: usize,
    ) -> Option<DeductionStep> {
        if board.is_solved() || board.has_contradiction() {
            return None;
        }
        // Ordered strictly from simplest to most advanced human reasoning tier
        find_naked_single(board, graph, step_index)
            .or_else(|| find_hidden_single(board, graph, step_index))
            .or_else(|| find_thermometer_bounds(board, graph, step_index))
            .or_else(|| find_arrow_bounds(board, graph, step_index))
            .or_else(|| find_killer_combination(board, graph, step_index))
            .or_else(|| find_locked_candidates(board, graph, step_index))
            .or_else(|| find_anti_knight_locked(board, graph, step_index))
            .or_else(|| find_naked_subset(board, graph, 2, step_index))
            .or_else(|| find_hidden_subset(board, graph, 2, step_index))
            .or_else(|| find_killer_innies_outies(board, graph, step_index))
            .or_else(|| find_killer_locked_digits(board, graph, step_index))
            .or_else(|| find_killer_two_house_innie(board, graph, step_index))
            .or_else(|| find_naked_subset(board, graph, 3, step_index))
            .or_else(|| find_hidden_subset(board, graph, 3, step_index))
            .or_else(|| find_basic_fish(board, graph, 2, step_index))
            .or_else(|| find_naked_subset(board, graph, 4, step_index))
            .or_else(|| find_hidden_subset(board, graph, 4, step_index))
            .or_else(|| find_xy_wing(board, graph, step_index))
            .or_else(|| find_w_wing(board, graph, step_index))
            .or_else(|| find_xyz_wing(board, graph, step_index))
            .or_else(|| find_basic_fish(board, graph, 3, step_index))
            .or_else(|| find_simple_coloring(board, graph, step_index))
            .or_else(|| find_basic_fish(board, graph, 4, step_index))
            .or_else(|| find_finned_x_wing(board, graph, step_index))
            .or_else(|| find_sashimi_x_wing(board, graph, step_index))
            .or_else(|| find_finned_swordfish(board, graph, step_index))
            .or_else(|| find_skyscraper(board, graph, step_index))
            .or_else(|| find_two_string_kite(board, graph, step_index))
            .or_else(|| find_empty_rectangle(board, graph, step_index))
            .or_else(|| find_remote_pairs(board, graph, step_index))
            .or_else(|| find_3d_medusa(board, graph, step_index))
            .or_else(|| find_x_chain(board, graph, step_index))
            .or_else(|| find_xy_chain(board, graph, step_index))
            .or_else(|| find_aic(board, graph, step_index))
            .or_else(|| find_als_xz(board, graph, step_index))
            .or_else(|| find_sue_de_coq(board, graph, step_index))
    }

    /// Runs the human tutor up to `max_steps` (or until solved / fixpoint / contradiction).
    pub fn solve_human(spec: &PuzzleSpec, max_steps: usize) -> Result<TutorReport, String> {
        let val = validate_puzzle_spec(spec);
        if !val.valid {
            return Err("invalid puzzle specification".into());
        }
        let graph = RuleGraph::from_spec(spec);
        let mut board = TutorBoard::from_spec(spec, &graph)?;
        let mut steps = Vec::new();
        let mut max_tier = TechniqueTier::Basic;
        let mut max_technique: Option<TechniqueKind> = None;
        let mut max_weight = 0u32;
        let mut total_weight = 0u32;
        let mut technique_counts: BTreeMap<String, usize> = BTreeMap::new();

        while !board.is_solved() && steps.len() < max_steps {
            let Some(step) = Self::next_step(&board, &graph, steps.len() + 1) else {
                break;
            };
            board.apply_step(&graph, &step)?;
            total_weight = total_weight.saturating_add(step.weight);
            if step.weight >= max_weight {
                max_weight = step.weight;
                max_tier = step.tier;
                max_technique = Some(step.technique);
            }
            *technique_counts
                .entry(step.technique.display_name().to_string())
                .or_insert(0) += 1;
            steps.push(step);
        }

        let remaining_unassigned = board.grid.iter().filter(|&&v| v == 0).count();
        let (status, bifurcation) = if board.has_contradiction() {
            (TutorStatus::Contradiction, None)
        } else if board.is_solved() {
            (TutorStatus::Solved, None)
        } else {
            max_tier = TechniqueTier::Bifurcation;
            let advice = Self::explain_bifurcation(&board, &graph);
            (TutorStatus::BifurcationRequired, advice)
        };

        Ok(TutorReport {
            status,
            steps,
            max_tier,
            max_technique,
            total_weight,
            technique_counts,
            final_grid: board.grid,
            remaining_unassigned,
            bifurcation,
        })
    }

    /// Explains why an exact branch is needed and recommends the sharpest MRV/bivalue pivot cell.
    pub fn explain_bifurcation(board: &TutorBoard, graph: &RuleGraph) -> Option<BifurcationAdvice> {
        let mut best: Option<(usize, usize, usize)> = None; // (cell, cand_len, peer_deg)
        for c in 0..board.cell_count {
            if board.grid[c] == 0 {
                let len = board.candidates[c].len();
                let deg = graph.cell_membership[c]
                    .all_inequality_peers
                    .iter()
                    .filter(|&&p| board.grid[p] == 0)
                    .count();
                match best {
                    None => best = Some((c, len, deg)),
                    Some((_, bl, bd)) if len < bl || (len == bl && deg > bd) => {
                        best = Some((c, len, deg));
                    }
                    _ => {}
                }
            }
        }
        let (cell, len, deg) = best?;
        let cands = board.candidates[cell].to_vec();
        let label = board.format_cell(cell);
        Some(BifurcationAdvice {
            recommended_cell: cell,
            cell_label: label.clone(),
            candidates: cands.clone(),
            reason: format!(
                "All local deduction tiers (singles, subsets, locked candidates, fish, wings, coloring/chains, and variant reductions) reached a fixpoint with {} unassigned cell(s). Exact branching (trial hypothesis) is required; {} has minimum {len} candidates {:?} and {deg} open peers.",
                board.grid.iter().filter(|&&v| v == 0).count(),
                label,
                cands
            ),
        })
    }
}
