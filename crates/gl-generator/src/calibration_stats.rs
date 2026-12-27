//! Statistical calibration analyzer over difficulty assessments in a generated corpus.

use crate::difficulty::{DifficultyAssessment, DifficultyBand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Aggregated calibration statistics across a set of difficulty assessments.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationSummary {
    pub count: usize,
    pub mean_score: f64,
    pub median_score: u32,
    pub p95_score: u32,
    pub mean_givens: f64,
    pub mean_tutor_steps: f64,
    pub branching_fraction: f64,
    pub band_histogram: BTreeMap<String, usize>,
}

/// Computes calibration summary metrics across a slice of [`DifficultyAssessment`] records.
pub fn summarize_calibration(items: &[DifficultyAssessment]) -> CalibrationSummary {
    if items.is_empty() {
        return CalibrationSummary {
            count: 0,
            mean_score: 0.0,
            median_score: 0,
            p95_score: 0,
            mean_givens: 0.0,
            mean_tutor_steps: 0.0,
            branching_fraction: 0.0,
            band_histogram: BTreeMap::new(),
        };
    }

    let mut scores: Vec<u32> = items.iter().map(|x| x.score).collect();
    scores.sort_unstable();
    let n = items.len();
    let mean_score = scores.iter().map(|&s| s as f64).sum::<f64>() / n as f64;
    // Preserve the existing integer upper-median convention. For p95, use
    // the empirical nearest rank ceil(0.95*n), without overflowing n*95.
    let median_score = scores[n / 2];
    let p95_idx = n - n / 20 - 1;
    let p95_score = scores[p95_idx];

    let mean_givens = items.iter().map(|x| x.given_count as f64).sum::<f64>() / n as f64;
    let mean_tutor_steps = items.iter().map(|x| x.tutor_steps as f64).sum::<f64>() / n as f64;
    let branching_count = items.iter().filter(|x| x.requires_branching).count();
    let branching_fraction = branching_count as f64 / n as f64;

    let mut band_histogram: BTreeMap<String, usize> = BTreeMap::new();
    for b in [
        DifficultyBand::Beginner,
        DifficultyBand::Easy,
        DifficultyBand::Medium,
        DifficultyBand::Hard,
        DifficultyBand::Expert,
        DifficultyBand::Master,
    ] {
        band_histogram.insert(format!("{:?}", b), 0);
    }
    for x in items {
        *band_histogram.entry(format!("{:?}", x.band)).or_insert(0) += 1;
    }

    CalibrationSummary {
        count: n,
        mean_score,
        median_score,
        p95_score,
        mean_givens,
        mean_tutor_steps,
        branching_fraction,
        band_histogram,
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use gl_tutor::TechniqueTier;

    fn assessment(score: u32) -> DifficultyAssessment {
        DifficultyAssessment {
            band: DifficultyBand::Easy,
            score,
            max_tier: TechniqueTier::Basic,
            max_technique: None,
            tutor_steps: 0,
            tutor_weight: 0,
            requires_branching: false,
            branch_width: 1,
            solver_nodes: 0,
            solver_conflicts: 0,
            given_count: 0,
            given_percent: 0,
        }
    }

    #[test]
    fn empirical_p95_uses_the_smallest_rank_covering_95_percent() {
        for n in 1..=100 {
            let items: Vec<_> = (1..=n).rev().map(assessment).collect();
            let summary = summarize_calibration(&items);
            let expected = (1..=n).find(|rank| 100 * rank >= 95 * n).unwrap();
            assert_eq!(summary.p95_score, expected);
            assert_eq!(summary.median_score, n / 2 + 1);
        }
        assert_eq!(summarize_calibration(&[]).p95_score, 0);
    }
}
