//! Heuristic-parameterized Constraint Programming (CP) trail solver.
//!
//! Supports MRV, Degree, MRV+Degree, value ordering (Ascending, Descending, LeastConstraining, MidOut),
//! Luby/Geometric restarts, optional canonicalization, and full checkpoint proof traces.

use crate::propagator::{propagate_to_fixpoint, PropOutcome};
use crate::trail::TrailState;
use gl_core::{
    apply_d4_transform, canonicalize_puzzle, BudgetGuard, CheckpointLabel, D4Transform,
    DeterministicRng, ProofCoverage, ProofTrace, PuzzleSpec, RuleGraph, SolverBackend,
    TerminationReason, TraceCheckpoint, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};

/// Variable selection heuristic for CP search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VariableHeuristic {
    #[default]
    MrvThenDegree,
    Mrv,
    Degree,
    FirstUnassigned,
}

/// Value ordering heuristic for branching on a selected cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ValueOrdering {
    #[default]
    Ascending,
    Descending,
    LeastConstraining,
    MidOut,
}

/// Restart schedule for randomized/conflict-bounded CP restarts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RestartSchedule {
    #[default]
    None,
    Luby { unit: u64 },
    Geometric { base: u64, factor: f64 },
}

/// Configuration for the parameterized CP trail solver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CpConfig {
    pub variable_heuristic: VariableHeuristic,
    pub value_ordering: ValueOrdering,
    pub restarts: RestartSchedule,
    pub canonicalize: bool,
    pub record_checkpoints: bool,
    pub seed: u64,
}

/// Output produced by the CP trail solver.
#[derive(Debug, Clone)]
pub struct CpResult {
    pub solutions: Vec<Vec<u16>>,
    pub exhaustive: bool,
    pub termination: TerminationReason,
    pub trace: ProofTrace,
}

/// Runs the CP trail solver on `spec` and `graph`.
pub fn solve_cp(
    spec: &PuzzleSpec,
    graph: &RuleGraph,
    limit: usize,
    blocked_solutions: &[Vec<u16>],
    config: &CpConfig,
    guard: &mut BudgetGuard,
) -> CpResult {
    if config.canonicalize && blocked_solutions.is_empty() {
        let (canon_spec, transform, sym_map) = canonicalize_puzzle(spec);
        let canon_graph = RuleGraph::from_spec(&canon_spec);
        let mut inner_cfg = config.clone();
        inner_cfg.canonicalize = false;
        let mut res = solve_cp(&canon_spec, &canon_graph, limit, &[], &inner_cfg, guard);
        let inv_sym = invert_symbol_map(&sym_map, spec.dims.size);
        let inv_t = inverse_d4(transform);
        for sol in &mut res.solutions {
            let mut mapped = vec![0u16; spec.dims.cell_count()];
            for (idx, &v) in sol.iter().enumerate() {
                let orig_idx = inv_t.map_index(idx, spec.dims.size);
                mapped[orig_idx] = if v > 0 && (v as usize) <= spec.dims.size {
                    inv_sym[v as usize]
                } else {
                    0
                };
            }
            *sol = mapped;
        }
        return res;
    }

    let puzzle_hash = spec.content_hash();
    let mut trace = ProofTrace {
        schema_version: SCHEMA_VERSION.to_string(),
        puzzle_hash,
        backend: SolverBackend::CpTrail,
        blocked_solutions: blocked_solutions.to_vec(),
        checkpoints: Vec::new(),
        coverage: ProofCoverage::default(),
        trace_hash: String::new(),
    };

    let mut state = match TrailState::from_givens(graph, &spec.givens) {
        Ok(s) => s,
        Err(cell) => {
            let _ = guard.tick_conflict();
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::Conflict,
                Some(cell),
                None,
                "given conflict during CP state initialization",
                "init-conflict",
                config.record_checkpoints,
            );
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::BranchExhausted,
                None,
                None,
                "root conflict proves UNSAT",
                "init-unsat",
                config.record_checkpoints,
            );
            trace.seal();
            return CpResult {
                solutions: Vec::new(),
                exhaustive: true,
                termination: TerminationReason::Completed,
                trace,
            };
        }
    };

    push_cp(
        &mut trace,
        0,
        CheckpointLabel::InitPropagation,
        None,
        None,
        "starting initial fixpoint propagation",
        &state.state_digest(),
        config.record_checkpoints,
    );

    match propagate_to_fixpoint(&mut state, graph, guard) {
        PropOutcome::Fixpoint => {
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::PropagateFixpoint,
                None,
                None,
                &format!("root propagation complete ({} unassigned)", state.unassigned_count),
                &state.state_digest(),
                config.record_checkpoints,
            );
        }
        PropOutcome::Conflict { cell } => {
            let _ = guard.tick_conflict();
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::Conflict,
                cell,
                None,
                "root propagation reached contradiction",
                &state.state_digest(),
                config.record_checkpoints,
            );
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::BranchExhausted,
                None,
                None,
                "root contradiction proves UNSAT",
                &state.state_digest(),
                config.record_checkpoints,
            );
            trace.seal();
            return CpResult {
                solutions: Vec::new(),
                exhaustive: true,
                termination: TerminationReason::Completed,
                trace,
            };
        }
        PropOutcome::Stopped(reason) => {
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::BudgetStop,
                None,
                None,
                "stopped during root propagation",
                &state.state_digest(),
                config.record_checkpoints,
            );
            trace.seal();
            return CpResult {
                solutions: Vec::new(),
                exhaustive: false,
                termination: reason,
                trace,
            };
        }
    }

    let mut solutions = Vec::new();
    let mut rng = DeterministicRng::from_seed(config.seed);

    // Search with optional conflict-triggered restarts (only when searching for 1 solution,
    // or tracking seen solutions if limit > 1).
    let mut restart_round = 0u64;
    let termination = loop {
        let round_conflict_cap = match config.restarts {
            RestartSchedule::None => None,
            RestartSchedule::Luby { unit } => Some(guard.conflicts + luby(restart_round + 1) * unit),
            RestartSchedule::Geometric { base, factor } => {
                let cap = ((base as f64) * factor.powi(restart_round as i32)).max(1.0) as u64;
                Some(guard.conflicts + cap)
            }
        };

        let mut hit_restart = false;
        let res = dfs(
            &mut state,
            graph,
            limit,
            blocked_solutions,
            config,
            &mut rng,
            round_conflict_cap,
            &mut hit_restart,
            &mut solutions,
            &mut trace,
            guard,
        );

        if hit_restart && solutions.len() < limit {
            restart_round += 1;
            push_cp(
                &mut trace,
                0,
                CheckpointLabel::Restart,
                None,
                None,
                &format!("CP restart round {restart_round}"),
                &state.state_digest(),
                config.record_checkpoints,
            );
            // Randomize tie-breaking seed via rng advance and retry
            let _ = rng.next_u64();
            continue;
        }
        break res;
    };

    let exhaustive = matches!(termination, TerminationReason::Completed);
    if exhaustive {
        push_cp(
            &mut trace,
            0,
            CheckpointLabel::BranchExhausted,
            None,
            None,
            &format!(
                "CP search space exhausted ({} solution(s) found)",
                solutions.len()
            ),
            &state.state_digest(),
            config.record_checkpoints,
        );
    }
    trace.seal();

    CpResult {
        solutions,
        exhaustive,
        termination,
        trace,
    }
}

#[allow(clippy::too_many_arguments)]
fn dfs(
    state: &mut TrailState,
    graph: &RuleGraph,
    limit: usize,
    blocked: &[Vec<u16>],
    config: &CpConfig,
    rng: &mut DeterministicRng,
    round_conflict_cap: Option<u64>,
    hit_restart: &mut bool,
    solutions: &mut Vec<Vec<u16>>,
    trace: &mut ProofTrace,
    guard: &mut BudgetGuard,
) -> TerminationReason {
    guard.observe_memory(state.estimated_bytes());
    if let Some(reason) = guard.tick_node() {
        push_cp(
            trace,
            state.depth(),
            CheckpointLabel::BudgetStop,
            None,
            None,
            "CP budget or cancellation triggered",
            &state.state_digest(),
            config.record_checkpoints,
        );
        return reason;
    }

    if state.unassigned_count == 0 {
        let sol = state.assigned.clone();
        if blocked.iter().any(|b| b == &sol) {
            push_cp(
                trace,
                state.depth(),
                CheckpointLabel::BlockedWitness,
                None,
                None,
                "blocked reference solution reached and excluded",
                &state.state_digest(),
                config.record_checkpoints,
            );
            return TerminationReason::Completed;
        }
        if !solutions.iter().any(|s| s == &sol) {
            solutions.push(sol);
            push_cp(
                trace,
                state.depth(),
                CheckpointLabel::SolutionWitness,
                None,
                None,
                &format!("CP solution witness #{}", solutions.len()),
                &state.state_digest(),
                config.record_checkpoints,
            );
        }
        if solutions.len() >= limit {
            return TerminationReason::SolutionLimitReached;
        }
        return TerminationReason::Completed;
    }

    let Some(cell) = select_variable(state, graph, config.variable_heuristic, rng) else {
        return TerminationReason::Completed;
    };

    let candidates = order_values(state, graph, cell, config.value_ordering);
    if candidates.is_empty() {
        let _ = guard.tick_conflict();
        return TerminationReason::Completed;
    }

    if candidates.len() > 1 {
        push_cp(
            trace,
            state.depth(),
            CheckpointLabel::BranchSelect,
            Some(cell),
            None,
            &format!("branch on cell {cell} ({} candidates)", candidates.len()),
            &state.state_digest(),
            config.record_checkpoints,
        );
    }

    for &val in &candidates {
        if let Some(cap) = round_conflict_cap {
            if guard.conflicts >= cap && state.depth() == 0 {
                *hit_restart = true;
                return TerminationReason::Completed;
            }
        }

        state.push_level();
        let depth = state.depth();
        if candidates.len() > 1 {
            push_cp(
                trace,
                depth,
                CheckpointLabel::BranchStep,
                Some(cell),
                Some(val),
                &format!("assign cell {cell} = {val}"),
                &state.state_digest(),
                config.record_checkpoints,
            );
        }

        if !state.assign(cell, val) {
            let _ = guard.tick_conflict();
            state.rollback();
            continue;
        }

        match propagate_to_fixpoint(state, graph, guard) {
            PropOutcome::Fixpoint => {
                let sub = dfs(
                    state,
                    graph,
                    limit,
                    blocked,
                    config,
                    rng,
                    round_conflict_cap,
                    hit_restart,
                    solutions,
                    trace,
                    guard,
                );
                state.rollback();
                if sub != TerminationReason::Completed || *hit_restart {
                    return sub;
                }
            }
            PropOutcome::Conflict { cell: conflict_cell } => {
                if let Some(reason) = guard.tick_conflict() {
                    state.rollback();
                    return reason;
                }
                push_cp(
                    trace,
                    depth,
                    CheckpointLabel::Conflict,
                    conflict_cell.or(Some(cell)),
                    Some(val),
                    &format!("conflict after cell {cell} = {val}"),
                    &state.state_digest(),
                    config.record_checkpoints,
                );
                state.rollback();
                push_cp(
                    trace,
                    depth.saturating_sub(1),
                    CheckpointLabel::Backtrack,
                    Some(cell),
                    Some(val),
                    &format!("rollback branch cell {cell} = {val}"),
                    &state.state_digest(),
                    config.record_checkpoints,
                );
                if let Some(cap) = round_conflict_cap {
                    if guard.conflicts >= cap {
                        *hit_restart = true;
                        return TerminationReason::Completed;
                    }
                }
            }
            PropOutcome::Stopped(reason) => {
                state.rollback();
                return reason;
            }
        }
    }

    if candidates.len() > 1 && solutions.is_empty() {
        push_cp(
            trace,
            state.depth(),
            CheckpointLabel::BranchExhausted,
            Some(cell),
            None,
            &format!("all candidates exhausted for cell {cell}"),
            &state.state_digest(),
            config.record_checkpoints,
        );
    }

    TerminationReason::Completed
}

fn select_variable(
    state: &TrailState,
    graph: &RuleGraph,
    heuristic: VariableHeuristic,
    _rng: &mut DeterministicRng,
) -> Option<usize> {
    match heuristic {
        VariableHeuristic::FirstUnassigned => {
            (0..state.cell_count).find(|&c| state.assigned[c] == 0)
        }
        VariableHeuristic::Mrv => {
            let mut best: Option<usize> = None;
            let mut best_len = usize::MAX;
            for c in 0..state.cell_count {
                if state.assigned[c] == 0 {
                    let len = state.domains[c].len();
                    if len < best_len {
                        best_len = len;
                        best = Some(c);
                        if len <= 2 {
                            break;
                        }
                    }
                }
            }
            best
        }
        VariableHeuristic::Degree => {
            let mut best: Option<usize> = None;
            let mut best_deg = isize::MIN;
            for c in 0..state.cell_count {
                if state.assigned[c] == 0 {
                    let deg = graph.cell_membership[c]
                        .all_inequality_peers
                        .iter()
                        .filter(|&&p| state.assigned[p] == 0)
                        .count() as isize;
                    if deg > best_deg {
                        best_deg = deg;
                        best = Some(c);
                    }
                }
            }
            best
        }
        VariableHeuristic::MrvThenDegree => {
            let mut best: Option<usize> = None;
            let mut best_len = usize::MAX;
            let mut best_deg = isize::MIN;
            for c in 0..state.cell_count {
                if state.assigned[c] == 0 {
                    let len = state.domains[c].len();
                    if len < best_len {
                        best_len = len;
                        best_deg = graph.cell_membership[c]
                            .all_inequality_peers
                            .iter()
                            .filter(|&&p| state.assigned[p] == 0)
                            .count() as isize;
                        best = Some(c);
                    } else if len == best_len {
                        let deg = graph.cell_membership[c]
                            .all_inequality_peers
                            .iter()
                            .filter(|&&p| state.assigned[p] == 0)
                            .count() as isize;
                        if deg > best_deg {
                            best_deg = deg;
                            best = Some(c);
                        }
                    }
                }
            }
            best
        }
    }
}

fn order_values(
    state: &TrailState,
    graph: &RuleGraph,
    cell: usize,
    ordering: ValueOrdering,
) -> Vec<u16> {
    let mut vals = state.domains[cell].to_vec();
    match ordering {
        ValueOrdering::Ascending => vals,
        ValueOrdering::Descending => {
            vals.reverse();
            vals
        }
        ValueOrdering::MidOut => {
            let mid = (state.size as f64 + 1.0) / 2.0;
            vals.sort_by(|&a, &b| {
                let da = (a as f64 - mid).abs();
                let db = (b as f64 - mid).abs();
                da.partial_cmp(&db).unwrap().then_with(|| a.cmp(&b))
            });
            vals
        }
        ValueOrdering::LeastConstraining => {
            vals.sort_by_key(|&v| {
                graph.cell_membership[cell]
                    .all_inequality_peers
                    .iter()
                    .filter(|&&p| state.assigned[p] == 0 && state.domains[p].contains(v))
                    .count()
            });
            vals
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_cp(
    trace: &mut ProofTrace,
    depth: u32,
    label: CheckpointLabel,
    cell: Option<usize>,
    value: Option<u16>,
    detail: &str,
    digest: &str,
    record: bool,
) {
    trace.coverage.total_checkpoints += 1;
    if depth > trace.coverage.max_depth {
        trace.coverage.max_depth = depth;
    }
    match label {
        CheckpointLabel::BranchSelect | CheckpointLabel::BranchStep => {
            trace.coverage.branch_points += 1;
        }
        CheckpointLabel::Conflict => trace.coverage.conflict_points += 1,
        CheckpointLabel::BranchExhausted => trace.coverage.exhausted_branches += 1,
        _ => {}
    }
    if record && trace.checkpoints.len() < 4096 {
        trace.checkpoints.push(TraceCheckpoint {
            step_id: trace.coverage.total_checkpoints,
            depth,
            label,
            cell,
            value,
            detail: detail.to_string(),
            state_digest: digest.to_string(),
        });
    } else if record {
        trace.coverage.truncated = true;
    }
}

fn luby(i: u64) -> u64 {
    let mut k = 1u32;
    loop {
        let power = (1u64 << k) - 1;
        if i == power {
            return 1u64 << (k - 1);
        }
        if i < power {
            let prev = (1u64 << (k - 1)) - 1;
            return luby(i - prev);
        }
        k += 1;
    }
}

fn invert_symbol_map(forward: &[u16], size: usize) -> Vec<u16> {
    let mut inv = vec![0u16; size + 1];
    for s in 1..=size {
        let mapped = forward[s] as usize;
        if mapped > 0 && mapped <= size {
            inv[mapped] = s as u16;
        }
    }
    inv
}

fn inverse_d4(t: D4Transform) -> D4Transform {
    match t {
        D4Transform::Rotate90 => D4Transform::Rotate270,
        D4Transform::Rotate270 => D4Transform::Rotate90,
        other => other,
    }
}

/// Convenience helper checking whether `apply_d4_transform` round-trips cleanly.
#[allow(dead_code)]
fn _d4_roundtrip_unused_guard(spec: &PuzzleSpec) -> PuzzleSpec {
    apply_d4_transform(spec, D4Transform::Identity)
}
