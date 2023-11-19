//! Search-tree telemetry, LBD conflict clause analytics, and restart policy recommendation.

use crate::cp::RestartSchedule;
use crate::engine::SolverStrategy;
use gl_core::{CheckpointLabel, ProofTrace, PuzzleSpec, RuleGraph, SolverBackend};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Recommended restart and heuristic tuning profile inferred from a puzzle's constraint structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveSearchRecommendation {
    pub preferred_strategy: SolverStrategy,
    pub preferred_restart: RestartSchedule,
    pub recommended_base_cutoff: u64,
    pub rationale: String,
    pub estimated_constraint_density: u32,
}

/// Depth-indexed branching and conflict telemetry reconstructed from a [`ProofTrace`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthTelemetryBucket {
    pub depth: u32,
    pub branch_selections: u64,
    pub branch_steps: u64,
    pub conflicts: u64,
    pub backtracks: u64,
}

/// Full analytical summary of solver search behavior over a trace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceSearchAnalytics {
    pub backend: SolverBackend,
    pub total_checkpoints: usize,
    pub total_branches: u64,
    pub total_conflicts: u64,
    pub total_restarts: u64,
    pub max_depth_reached: u32,
    pub propagation_to_branch_ratio: f64,
    pub conflict_per_branch_rate: f64,
    pub depth_histogram: Vec<DepthTelemetryBucket>,
    pub dominant_bottleneck_depth: Option<u32>,
}

/// Summarizes Literal Block Distance (LBD) and learned clause compression metrics during CDCL.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ConflictClauseStats {
    pub total_learned_clauses: u64,
    pub unit_clauses_learned: u64,
    pub binary_clauses_learned: u64,
    pub glue_clauses_lbd_le_2: u64,
    pub max_lbd_seen: u32,
    pub lbd_buckets: BTreeMap<u32, u64>,
}

impl ConflictClauseStats {
    /// Records one newly learned conflict clause with length `clause_len` and computed LBD `lbd`.
    pub fn record_learned(&mut self, clause_len: usize, lbd: u32) {
        self.total_learned_clauses += 1;
        if clause_len <= 1 {
            self.unit_clauses_learned += 1;
        } else if clause_len == 2 {
            self.binary_clauses_learned += 1;
        }
        if lbd <= 2 {
            self.glue_clauses_lbd_le_2 += 1;
        }
        if lbd > self.max_lbd_seen {
            self.max_lbd_seen = lbd;
        }
        *self.lbd_buckets.entry(lbd).or_insert(0) += 1;
    }

    /// Computes average LBD across all learned clauses recorded so far.
    pub fn average_lbd(&self) -> f64 {
        if self.total_learned_clauses == 0 {
            return 0.0;
        }
        let sum: u64 = self
            .lbd_buckets
            .iter()
            .map(|(&lbd, &cnt)| (lbd as u64) * cnt)
            .sum();
        sum as f64 / self.total_learned_clauses as f64
    }
}

/// Rolling Glucose-style EMA conflict-LBD restart controller.
#[derive(Debug, Clone)]
pub struct GlucoseEmaRestartController {
    fast_ema_lbd: f64,
    slow_ema_lbd: f64,
    conflicts_since_restart: u64,
    min_conflicts_before_restart: u64,
    margin_ratio: f64,
    restarts_triggered: u64,
}

impl Default for GlucoseEmaRestartController {
    fn default() -> Self {
        Self::new(50, 1.25)
    }
}

impl GlucoseEmaRestartController {
    /// Constructs a controller requiring at least `min_conflicts` between restarts and `margin_ratio` spikes.
    pub fn new(min_conflicts: u64, margin_ratio: f64) -> Self {
        Self {
            fast_ema_lbd: 0.0,
            slow_ema_lbd: 0.0,
            conflicts_since_restart: 0,
            min_conflicts_before_restart: min_conflicts.max(10),
            margin_ratio: margin_ratio.max(1.05),
            restarts_triggered: 0,
        }
    }

    /// Feeds the LBD of a newly derived conflict clause and returns `true` if a restart is warranted.
    pub fn observe_conflict(&mut self, lbd: u32) -> bool {
        self.conflicts_since_restart += 1;
        let x = lbd as f64;
        if self.fast_ema_lbd == 0.0 {
            self.fast_ema_lbd = x;
            self.slow_ema_lbd = x;
        } else {
            // Fast alpha = 1/32, Slow alpha = 1/16384
            self.fast_ema_lbd = self.fast_ema_lbd * (31.0 / 32.0) + x * (1.0 / 32.0);
            self.slow_ema_lbd = self.slow_ema_lbd * (16383.0 / 16384.0) + x * (1.0 / 16384.0);
        }

        if self.conflicts_since_restart >= self.min_conflicts_before_restart
            && self.fast_ema_lbd > self.slow_ema_lbd * self.margin_ratio
        {
            self.conflicts_since_restart = 0;
            self.restarts_triggered += 1;
            return true;
        }
        false
    }

    /// Returns total restarts triggered by this controller.
    pub fn restarts_triggered(&self) -> u64 {
        self.restarts_triggered
    }
}

/// Computes the Luby sequence multiplier `t(k)` for 1-based restart index `k`.
pub fn luby_multiplier(k: u64) -> u64 {
    let mut rem = k.max(1);
    loop {
        let mut size = 1u64;
        let mut seq = 0u32;
        while size < rem {
            seq += 1;
            size = (1u64 << (seq + 1)) - 1;
        }
        if size == rem {
            return 1u64 << seq;
        }
        let prev_size = (1u64 << seq) - 1;
        rem -= prev_size;
    }
}

/// Analyzes a solver [`ProofTrace`] into structured depth and churn metrics.
pub fn analyze_proof_trace(trace: &ProofTrace) -> TraceSearchAnalytics {
    let mut by_depth: BTreeMap<u32, DepthTelemetryBucket> = BTreeMap::new();
    let mut total_branches = 0u64;
    let mut total_conflicts = 0u64;
    let mut total_restarts = 0u64;
    let mut propagations = 0u64;
    let mut max_depth = 0u32;

    for cp in &trace.checkpoints {
        if cp.depth > max_depth {
            max_depth = cp.depth;
        }
        let bucket = by_depth.entry(cp.depth).or_insert(DepthTelemetryBucket {
            depth: cp.depth,
            branch_selections: 0,
            branch_steps: 0,
            conflicts: 0,
            backtracks: 0,
        });

        match cp.label {
            CheckpointLabel::BranchSelect => {
                bucket.branch_selections += 1;
            }
            CheckpointLabel::BranchStep => {
                bucket.branch_steps += 1;
                total_branches += 1;
            }
            CheckpointLabel::Conflict => {
                bucket.conflicts += 1;
                total_conflicts += 1;
            }
            CheckpointLabel::Backtrack => {
                bucket.backtracks += 1;
            }
            CheckpointLabel::Restart => {
                total_restarts += 1;
            }
            CheckpointLabel::InitPropagation | CheckpointLabel::PropagateFixpoint => {
                propagations += 1;
            }
            CheckpointLabel::SolutionWitness
            | CheckpointLabel::BlockedWitness
            | CheckpointLabel::BranchExhausted
            | CheckpointLabel::BudgetStop => {}
        }
    }

    let dominant_bottleneck_depth = by_depth
        .values()
        .max_by_key(|b| b.conflicts)
        .filter(|b| b.conflicts > 0)
        .map(|b| b.depth);

    let depth_histogram: Vec<DepthTelemetryBucket> = by_depth.into_values().collect();
    let propagation_to_branch_ratio = if total_branches == 0 {
        propagations as f64
    } else {
        propagations as f64 / total_branches as f64
    };
    let conflict_per_branch_rate = if total_branches == 0 {
        0.0
    } else {
        total_conflicts as f64 / total_branches as f64
    };

    TraceSearchAnalytics {
        backend: trace.backend,
        total_checkpoints: trace.checkpoints.len(),
        total_branches,
        total_conflicts,
        total_restarts,
        max_depth_reached: max_depth,
        propagation_to_branch_ratio,
        conflict_per_branch_rate,
        depth_histogram,
        dominant_bottleneck_depth,
    }
}

/// Recommends a strategy and restart schedule tailored to `spec`'s [`RuleGraph`].
pub fn recommend_search_profile(spec: &PuzzleSpec) -> AdaptiveSearchRecommendation {
    let graph = RuleGraph::from_spec(spec);
    let size = spec.dims.size;
    let total = spec.dims.cell_count().max(1);
    let givens = spec.givens.iter().filter(|&&v| v > 0).count();
    let openness_pct = ((total - givens) * 100) / total;

    let arithmetic_count = graph.arithmetic_constraints.len();
    let inequality_count = graph.inequality_edges.len();
    let density = ((graph.houses.len() * 10 + inequality_count * 4 + arithmetic_count * 12) / size.max(1)) as u32;

    if arithmetic_count > 0 || inequality_count > 0 {
        return AdaptiveSearchRecommendation {
            preferred_strategy: if size <= 9 && openness_pct < 65 {
                SolverStrategy::CpTrail
            } else {
                SolverStrategy::Auto
            },
            preferred_restart: RestartSchedule::Luby { unit: 64 },
            recommended_base_cutoff: 64,
            rationale: format!(
                "Arithmetic ({arithmetic_count}) or inequality ({inequality_count}) constraints benefit from CP bounds propagation and rapid Luby restarts."
            ),
            estimated_constraint_density: density,
        };
    }

    if size <= 16 && !spec.variants.anti_knight {
        return AdaptiveSearchRecommendation {
            preferred_strategy: SolverStrategy::Dlx,
            preferred_restart: RestartSchedule::None,
            recommended_base_cutoff: 0,
            rationale: format!(
                "Pure exact-cover grid of size {size}x{size} compiles directly to Knuth Dancing Links without restarts."
            ),
            estimated_constraint_density: density,
        };
    }

    AdaptiveSearchRecommendation {
        preferred_strategy: SolverStrategy::CpTrail,
        preferred_restart: RestartSchedule::Geometric {
            base: 100,
            factor: 1.5,
        },
        recommended_base_cutoff: 100,
        rationale: format!(
            "High-size or non-exact-cover constraint structure ({openness_pct}% open) favors geometric restarts and MRV propagation."
        ),
        estimated_constraint_density: density,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gl_core::{GridDims, ProofCoverage, TraceCheckpoint, SCHEMA_VERSION};

    #[test]
    fn luby_sequence_and_glucose_ema_behave_accurately() {
        let first_eight: Vec<u64> = (1..=8).map(luby_multiplier).collect();
        assert_eq!(first_eight, vec![1, 1, 2, 1, 1, 2, 4, 1]);

        let mut ema = GlucoseEmaRestartController::new(15, 1.2);
        for _ in 0..15 {
            assert!(!ema.observe_conflict(3));
        }
        // Sudden LBD spike should trigger restart once past min_conflicts
        let mut triggered = false;
        for _ in 0..30 {
            if ema.observe_conflict(14) {
                triggered = true;
                break;
            }
        }
        assert!(triggered);
        assert!(ema.restarts_triggered() >= 1);
    }

    #[test]
    fn analyze_trace_and_profile_recommendation() {
        let trace = ProofTrace {
            schema_version: SCHEMA_VERSION.into(),
            puzzle_hash: "p1".into(),
            backend: SolverBackend::CpTrail,
            blocked_solutions: Vec::new(),
            checkpoints: vec![
                TraceCheckpoint {
                    step_id: 1,
                    depth: 0,
                    label: CheckpointLabel::InitPropagation,
                    cell: None,
                    value: None,
                    detail: "init".into(),
                    state_digest: "0".into(),
                },
                TraceCheckpoint {
                    step_id: 2,
                    depth: 1,
                    label: CheckpointLabel::BranchStep,
                    cell: Some(0),
                    value: Some(1),
                    detail: "branch".into(),
                    state_digest: "1".into(),
                },
                TraceCheckpoint {
                    step_id: 3,
                    depth: 1,
                    label: CheckpointLabel::Conflict,
                    cell: Some(0),
                    value: Some(1),
                    detail: "conflict".into(),
                    state_digest: "2".into(),
                },
            ],
            coverage: ProofCoverage::default(),
            trace_hash: String::new(),
        };
        let summary = analyze_proof_trace(&trace);
        assert_eq!(summary.total_branches, 1);
        assert_eq!(summary.total_conflicts, 1);
        assert_eq!(summary.dominant_bottleneck_depth, Some(1));

        let spec = PuzzleSpec::new_classic(GridDims::classic_9x9());
        let rec = recommend_search_profile(&spec);
        assert_eq!(rec.preferred_strategy, SolverStrategy::Dlx);
    }
}
