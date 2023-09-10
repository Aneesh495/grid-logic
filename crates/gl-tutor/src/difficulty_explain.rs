//! Explainable narrative summary of a puzzle's human-reasoning path and bottlenecks.

use crate::engine::TutorReport;
use crate::model::TutorStatus;
use serde::{Deserialize, Serialize};

/// Structured explanation summarizing a [`TutorReport`] for UI cards and docs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorNarrativeSummary {
    pub headline: String,
    pub bottleneck_technique: String,
    pub total_placements: usize,
    pub total_eliminations: usize,
    pub requires_exact_branching: bool,
    pub bullet_points: Vec<String>,
}

/// Builds a concise, accurate narrative summary directly from an observed [`TutorReport`].
pub fn summarize_tutor_report(report: &TutorReport) -> TutorNarrativeSummary {
    let total_placements: usize = report.steps.iter().map(|s| s.placements.len()).sum();
    let total_eliminations: usize = report.steps.iter().map(|s| s.eliminations.len()).sum();
    let bottleneck = report
        .max_technique
        .map(|t| t.display_name().to_string())
        .unwrap_or_else(|| "None".to_string());

    let requires_exact_branching = report.status == TutorStatus::BifurcationRequired;
    let headline = match report.status {
        TutorStatus::Solved => format!(
            "Solved completely via local human deduction ({} steps, peak: {bottleneck}).",
            report.steps.len()
        ),
        TutorStatus::BifurcationRequired => format!(
            "Local rules stalled after {} steps ({} cells left); exact branching required.",
            report.steps.len(),
            report.remaining_unassigned
        ),
        TutorStatus::ProgressMade => format!(
            "Completed {} step(s); {} cells remain.",
            report.steps.len(),
            report.remaining_unassigned
        ),
        TutorStatus::Contradiction => {
            "Local propagation encountered an empty candidate domain (contradiction).".to_string()
        }
    };

    let mut bullets = vec![
        format!("Placements applied: {total_placements}"),
        format!("Candidate eliminations applied: {total_eliminations}"),
        format!("Weighted reasoning score: {}", report.total_weight),
    ];
    if let Some(ref b) = report.bifurcation {
        bullets.push(format!(
            "Recommended branch pivot: {} with candidates {:?}",
            b.cell_label, b.candidates
        ));
    }

    TutorNarrativeSummary {
        headline,
        bottleneck_technique: bottleneck,
        total_placements,
        total_eliminations,
        requires_exact_branching,
        bullet_points: bullets,
    }
}
