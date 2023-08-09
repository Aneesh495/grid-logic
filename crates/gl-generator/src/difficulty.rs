//! Multi-factor difficulty calibration combining reasoning path, branch width, and solver metrics.

use gl_core::{
    CancellationToken, PuzzleSpec, SolveStatus, SolverBudget, TypedCertificate,
};
use gl_solver::{SolverEngine, SolverStrategy};
use gl_tutor::{HumanTutor, TechniqueKind, TechniqueTier, TutorStatus};
use serde::{Deserialize, Serialize};

/// Calibrated difficulty band assigned from reasoning path and branching outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DifficultyBand {
    Beginner,
    Easy,
    Medium,
    Hard,
    Expert,
    Master,
}

/// Quantitative breakdown justifying a puzzle's difficulty rating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DifficultyAssessment {
    pub band: DifficultyBand,
    pub score: u32,
    pub max_tier: TechniqueTier,
    pub max_technique: Option<TechniqueKind>,
    pub tutor_steps: usize,
    pub tutor_weight: u32,
    pub requires_branching: bool,
    pub branch_width: usize,
    pub solver_nodes: u64,
    pub solver_conflicts: u64,
    pub given_count: usize,
    pub given_percent: u32,
}

/// Calibrates puzzle difficulty from human deduction trace + exact solver search metrics.
pub fn calibrate_difficulty(spec: &PuzzleSpec) -> DifficultyAssessment {
    let cell_count = spec.dims.cell_count().max(1);
    let given_count = spec.givens.iter().filter(|&&v| v != 0).count();
    let given_percent = ((given_count * 100) / cell_count) as u32;

    // Run human tutor (skip expensive chain scans for huge N > 16 by capping steps)
    let (max_tier, max_technique, tutor_steps, tutor_weight, requires_branching, branch_width) =
        if spec.dims.size <= 16 {
            match HumanTutor::solve_human(spec, 600) {
                Ok(rep) => {
                    let bw = rep
                        .bifurcation
                        .as_ref()
                        .map(|b| b.candidates.len())
                        .unwrap_or(1);
                    (
                        rep.max_tier,
                        rep.max_technique,
                        rep.steps.len(),
                        rep.total_weight,
                        rep.status == TutorStatus::BifurcationRequired,
                        bw,
                    )
                }
                Err(_) => (TechniqueTier::Basic, None, 0, 0, true, 2),
            }
        } else {
            (TechniqueTier::Basic, None, 0, 0, true, 2)
        };

    let solver_resp = SolverEngine::solve_and_prove_uniqueness(
        spec,
        SolverStrategy::CpTrail,
        SolverBudget::interactive(),
        CancellationToken::new(),
    );

    let solver_nodes = solver_resp.stats.nodes;
    let solver_conflicts = solver_resp.stats.conflicts;

    // Combine reasoning tier, step weight, branch width, and observed search nodes/conflicts
    let tier_bonus = match max_tier {
        TechniqueTier::Basic => 10,
        TechniqueTier::VariantArithmetic => 25,
        TechniqueTier::SubsetAndLocked => 45,
        TechniqueTier::FishAndWings => 90,
        TechniqueTier::Chains => 150,
        TechniqueTier::Bifurcation => 220,
    };

    let search_penalty = ((solver_conflicts as u32).saturating_mul(18))
        .saturating_add((solver_nodes.saturating_sub(1) as u32) * 2)
        .min(300);

    let branch_penalty = if requires_branching {
        (branch_width as u32) * 25
    } else {
        0
    };

    let mut score = tier_bonus + (tutor_weight / 2) + branch_penalty + search_penalty;
    if solver_resp.status != SolveStatus::Unique {
        score = score.max(100);
    }

    let band = if !requires_branching && max_tier <= TechniqueTier::Basic && score < 55 {
        DifficultyBand::Beginner
    } else if !requires_branching && score < 95 {
        DifficultyBand::Easy
    } else if !requires_branching && score < 175 {
        DifficultyBand::Medium
    } else if !requires_branching && score < 290 {
        DifficultyBand::Hard
    } else if solver_conflicts <= 8 {
        DifficultyBand::Expert
    } else {
        DifficultyBand::Master
    };

    let _ = &TypedCertificate::Unresolved; // keep import clear if needed
    DifficultyAssessment {
        band,
        score,
        max_tier,
        max_technique,
        tutor_steps,
        tutor_weight,
        requires_branching,
        branch_width,
        solver_nodes,
        solver_conflicts,
        given_count,
        given_percent,
    }
}
