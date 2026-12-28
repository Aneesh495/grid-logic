//! Unified solver engine emitting separate typed certificates for existence, count, uniqueness, and UNSAT.

use crate::cp::{solve_cp, CpConfig, RestartSchedule, ValueOrdering, VariableHeuristic};
use crate::dlx::DlxSolver;
use crate::sat::{CdclSolver, CnfFormula};
use gl_core::{
    validate_puzzle_spec, BudgetGuard, CancellationToken, CountCertificate, ExistenceCertificate,
    PluginRegistry, ProofTrace, PuzzleSpec, RuleGraph, SolveStats, SolveStatus, SolverBackend,
    SolverBudget, TerminationReason, TypedCertificate, UniquenessCertificate, UnresolvedReport,
    UnsatisfiabilityCertificate, ValidationReport, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};

/// Strategy selection for [`SolverEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SolverStrategy {
    /// Selects DLX for pure exact-cover variants without arithmetic, and CP+Propagation or CDCL SAT otherwise.
    #[default]
    Auto,
    /// Forces Knuth's Dancing Links (falls back to CP if arithmetic rules exist unless strict).
    Dlx,
    /// Forces built-in CDCL SAT solver via CNF translation.
    Sat,
    /// Forces CP trail solver with explicit heuristic configuration.
    CpTrail,
}

/// Complete response from an exact solver request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineResponse {
    pub status: SolveStatus,
    pub validation: ValidationReport,
    pub certificates: Vec<TypedCertificate>,
    pub stats: SolveStats,
}

/// Heuristic comparison benchmark row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeuristicComparisonRow {
    pub label: String,
    pub backend: SolverBackend,
    pub status: SolveStatus,
    pub elapsed_ms: u64,
    pub nodes: u64,
    pub conflicts: u64,
    pub propagations: u64,
}

/// Main solver engine orchestrating validation, backend selection, budgets, and certificate sealing.
pub struct SolverEngine;

impl SolverEngine {
    /// Solves the puzzle and proves uniqueness (or reports `Multiple`, `Unsat`, `BudgetExceeded`, `Cancelled`, `InvalidSpec`).
    pub fn solve_and_prove_uniqueness(
        spec: &PuzzleSpec,
        strategy: SolverStrategy,
        budget: SolverBudget,
        token: CancellationToken,
    ) -> EngineResponse {
        Self::count_with_certificates(spec, 2, strategy, budget, token)
    }

    /// Finds at least one solution (`ExistenceCertificate`) or proves UNSAT (`UnsatisfiabilityCertificate`).
    pub fn solve_existence(
        spec: &PuzzleSpec,
        strategy: SolverStrategy,
        budget: SolverBudget,
        token: CancellationToken,
    ) -> EngineResponse {
        Self::count_with_certificates(spec, 1, strategy, budget, token)
    }

    /// Counts solutions up to `limit` and emits separate existence, count, uniqueness, and UNSAT certificates.
    pub fn count_with_certificates(
        spec: &PuzzleSpec,
        limit: usize,
        strategy: SolverStrategy,
        budget: SolverBudget,
        token: CancellationToken,
    ) -> EngineResponse {
        let validation = validate_puzzle_spec(spec);
        if !validation.valid {
            return EngineResponse {
                status: SolveStatus::InvalidSpec,
                validation,
                certificates: Vec::new(),
                stats: SolveStats::default(),
            };
        }

        let limit = limit.max(1);
        let graph = RuleGraph::from_spec(spec);
        let puzzle_hash = spec.content_hash();
        let backend = Self::choose_backend(spec, &graph, strategy);
        let mut guard = BudgetGuard::new(budget, token);

        let (solutions, exhaustive, termination, trace) =
            Self::run_backend(spec, &graph, backend, limit, &[], true, &mut guard);

        let mut stats = SolveStats {
            backend: Some(backend),
            elapsed_ms: guard.elapsed_ms(),
            nodes: guard.nodes,
            conflicts: guard.conflicts,
            propagations: guard.propagations,
            peak_estimated_bytes: guard.peak_estimated_bytes,
            termination: Some(termination),
        };

        let mut certificates = Vec::new();
        let status = match (solutions.len(), exhaustive, termination) {
            (0, true, TerminationReason::Completed) => {
                let mut cert = UnsatisfiabilityCertificate {
                    schema_version: SCHEMA_VERSION.to_string(),
                    puzzle_hash: puzzle_hash.clone(),
                    backend,
                    unsat_trace: trace.clone(),
                    stats: stats.clone(),
                    cert_hash: String::new(),
                };
                cert.cert_hash = cert.compute_hash();
                certificates.push(TypedCertificate::Unsat(cert));

                let mut c_cert = CountCertificate {
                    schema_version: SCHEMA_VERSION.to_string(),
                    puzzle_hash,
                    backend,
                    limit,
                    count: 0,
                    exhaustive: true,
                    witnesses: Vec::new(),
                    exhaustion_trace: Some(trace),
                    stats: stats.clone(),
                    cert_hash: String::new(),
                };
                c_cert.cert_hash = c_cert.compute_hash();
                certificates.push(TypedCertificate::Count(c_cert));
                SolveStatus::Unsat
            }
            (1, true, TerminationReason::Completed) if limit >= 2 => {
                let sol = solutions[0].clone();
                certificates.push(TypedCertificate::Existence(ExistenceCertificate::new(
                    puzzle_hash.clone(),
                    backend,
                    sol.clone(),
                    stats.clone(),
                )));

                // Run an explicit blocked-solution proof search confirming no alternative exists
                // The caller owns one cancellation token and one resource budget
                // for this request, including the explicit proof search.
                let (alt_sols, alt_exh, alt_reason, blocked_trace) = Self::run_backend(
                    spec,
                    &graph,
                    backend,
                    1,
                    std::slice::from_ref(&sol),
                    true,
                    &mut guard,
                );
                stats = SolveStats {
                    backend: Some(backend),
                    elapsed_ms: guard.elapsed_ms(),
                    nodes: guard.nodes,
                    conflicts: guard.conflicts,
                    propagations: guard.propagations,
                    peak_estimated_bytes: guard.peak_estimated_bytes,
                    termination: Some(alt_reason),
                };
                if alt_exh && alt_sols.is_empty() && alt_reason == TerminationReason::Completed {
                    let mut u_cert = UniquenessCertificate {
                        schema_version: SCHEMA_VERSION.to_string(),
                        puzzle_hash: puzzle_hash.clone(),
                        backend,
                        solution: sol.clone(),
                        blocked_search_trace: blocked_trace,
                        stats: stats.clone(),
                        cert_hash: String::new(),
                    };
                    u_cert.cert_hash = u_cert.compute_hash();
                    certificates.push(TypedCertificate::Uniqueness(u_cert));

                    let mut c_cert = CountCertificate {
                        schema_version: SCHEMA_VERSION.to_string(),
                        puzzle_hash,
                        backend,
                        limit,
                        count: 1,
                        exhaustive: true,
                        witnesses: vec![sol],
                        exhaustion_trace: Some(trace),
                        stats: stats.clone(),
                        cert_hash: String::new(),
                    };
                    c_cert.cert_hash = c_cert.compute_hash();
                    certificates.push(TypedCertificate::Count(c_cert));
                    SolveStatus::Unique
                } else if let Some(alternative) = alt_sols.into_iter().find(|other| other != &sol) {
                    // A real alternative establishes non-uniqueness, regardless
                    // of whether the blocked search exhausted its space.
                    let mut count = CountCertificate {
                        schema_version: SCHEMA_VERSION.to_string(),
                        puzzle_hash,
                        backend,
                        limit,
                        count: 2,
                        exhaustive: false,
                        witnesses: vec![sol, alternative],
                        exhaustion_trace: None,
                        stats: stats.clone(),
                        cert_hash: String::new(),
                    };
                    count.cert_hash = count.compute_hash();
                    certificates.push(TypedCertificate::Count(count));
                    SolveStatus::Multiple
                } else {
                    // No alternative was found, but that is not a proof that
                    // none exists. Retain the existing witness and exact stop.
                    certificates.push(TypedCertificate::Unresolved(UnresolvedReport {
                        schema_version: SCHEMA_VERSION.to_string(),
                        puzzle_hash,
                        reason: alt_reason,
                        partial_witnesses: vec![sol],
                        stats: stats.clone(),
                        message: format!(
                            "blocked proof did not establish uniqueness: {:?} ({} total nodes, {} ms)",
                            alt_reason, stats.nodes, stats.elapsed_ms
                        ),
                    }));
                    if alt_reason == TerminationReason::Cancelled {
                        SolveStatus::Cancelled
                    } else {
                        SolveStatus::BudgetExceeded
                    }
                }
            }
            (n, _, _) if n == 1 && limit == 1 => {
                let sol = solutions[0].clone();
                certificates.push(TypedCertificate::Existence(ExistenceCertificate::new(
                    puzzle_hash.clone(),
                    backend,
                    sol.clone(),
                    stats.clone(),
                )));
                let mut c_cert = CountCertificate {
                    schema_version: SCHEMA_VERSION.to_string(),
                    puzzle_hash,
                    backend,
                    limit,
                    count: 1,
                    exhaustive: false,
                    witnesses: vec![sol],
                    exhaustion_trace: None,
                    stats: stats.clone(),
                    cert_hash: String::new(),
                };
                c_cert.cert_hash = c_cert.compute_hash();
                certificates.push(TypedCertificate::Count(c_cert));
                SolveStatus::Unique
            }
            (n, exh, _) if n >= 2 => {
                certificates.push(TypedCertificate::Existence(ExistenceCertificate::new(
                    puzzle_hash.clone(),
                    backend,
                    solutions[0].clone(),
                    stats.clone(),
                )));
                let mut c_cert = CountCertificate {
                    schema_version: SCHEMA_VERSION.to_string(),
                    puzzle_hash,
                    backend,
                    limit,
                    count: n,
                    exhaustive: exh,
                    witnesses: solutions,
                    exhaustion_trace: if exh { Some(trace) } else { None },
                    stats: stats.clone(),
                    cert_hash: String::new(),
                };
                c_cert.cert_hash = c_cert.compute_hash();
                certificates.push(TypedCertificate::Count(c_cert));
                SolveStatus::Multiple
            }
            (_, false, reason) => {
                if !solutions.is_empty() {
                    certificates.push(TypedCertificate::Existence(ExistenceCertificate::new(
                        puzzle_hash.clone(),
                        backend,
                        solutions[0].clone(),
                        stats.clone(),
                    )));
                }
                certificates.push(TypedCertificate::Unresolved(UnresolvedReport {
                    schema_version: SCHEMA_VERSION.to_string(),
                    puzzle_hash,
                    reason,
                    partial_witnesses: solutions,
                    stats: stats.clone(),
                    message: format!(
                        "search stopped before complete proof under {:?} ({} nodes, {} ms)",
                        reason, stats.nodes, stats.elapsed_ms
                    ),
                }));
                if reason == TerminationReason::Cancelled {
                    SolveStatus::Cancelled
                } else {
                    SolveStatus::BudgetExceeded
                }
            }
            _ => SolveStatus::BudgetExceeded,
        };

        EngineResponse {
            status,
            validation,
            certificates,
            stats,
        }
    }

    fn choose_backend(
        spec: &PuzzleSpec,
        graph: &RuleGraph,
        strategy: SolverStrategy,
    ) -> SolverBackend {
        let registry = PluginRegistry::builtin();
        let pure_ec = registry.supports_pure_exact_cover(&spec.variants)
            && graph.arithmetic_constraints.is_empty();

        match strategy {
            SolverStrategy::Auto => {
                if pure_ec && spec.dims.size <= 16 {
                    SolverBackend::ExactCoverDlx
                } else {
                    SolverBackend::CpTrail
                }
            }
            SolverStrategy::Dlx => {
                if pure_ec {
                    SolverBackend::ExactCoverDlx
                } else {
                    SolverBackend::CpTrail
                }
            }
            SolverStrategy::Sat => SolverBackend::CdclSat,
            SolverStrategy::CpTrail => SolverBackend::CpTrail,
        }
    }

    fn run_backend(
        spec: &PuzzleSpec,
        graph: &RuleGraph,
        backend: SolverBackend,
        limit: usize,
        blocked: &[Vec<u16>],
        record_checkpoints: bool,
        guard: &mut BudgetGuard,
    ) -> (Vec<Vec<u16>>, bool, TerminationReason, ProofTrace) {
        match backend {
            SolverBackend::ExactCoverDlx => {
                if let Ok((mut dlx, _mapping)) = DlxSolver::build(spec, graph) {
                    let res = dlx.search(limit, blocked, record_checkpoints, guard);
                    return (res.solutions, res.exhaustive, res.termination, res.trace);
                }
                let cfg = CpConfig {
                    record_checkpoints,
                    ..CpConfig::default()
                };
                let res = solve_cp(spec, graph, limit, blocked, &cfg, guard);
                (res.solutions, res.exhaustive, res.termination, res.trace)
            }
            SolverBackend::CdclSat => {
                let formula = CnfFormula::encode(spec, graph).expect("validated spec encodes to CNF");
                let mut sat = CdclSolver::from_formula(&formula, spec.content_hash());
                let res = sat.search(limit, blocked, record_checkpoints, guard);
                (res.solutions, res.exhaustive, res.termination, res.trace)
            }
            _ => {
                let cfg = CpConfig {
                    record_checkpoints,
                    ..CpConfig::default()
                };
                let res = solve_cp(spec, graph, limit, blocked, &cfg, guard);
                (res.solutions, res.exhaustive, res.termination, res.trace)
            }
        }
    }

    /// Benchmarks and compares multiple heuristics (MRV, Degree, MRV+Degree, LCV, Restarts, Canonicalization, DLX, CDCL SAT) on `spec`.
    pub fn compare_heuristics(
        spec: &PuzzleSpec,
        budget: SolverBudget,
    ) -> Vec<HeuristicComparisonRow> {
        let mut rows = Vec::new();
        let graph = RuleGraph::from_spec(spec);

        let cp_variants = [
            (
                "CP: MRV + Ascending",
                CpConfig {
                    variable_heuristic: VariableHeuristic::Mrv,
                    value_ordering: ValueOrdering::Ascending,
                    restarts: RestartSchedule::None,
                    canonicalize: false,
                    record_checkpoints: false,
                    seed: 1,
                },
            ),
            (
                "CP: Degree + Ascending",
                CpConfig {
                    variable_heuristic: VariableHeuristic::Degree,
                    value_ordering: ValueOrdering::Ascending,
                    restarts: RestartSchedule::None,
                    canonicalize: false,
                    record_checkpoints: false,
                    seed: 1,
                },
            ),
            (
                "CP: MRV+Degree + LCV",
                CpConfig {
                    variable_heuristic: VariableHeuristic::MrvThenDegree,
                    value_ordering: ValueOrdering::LeastConstraining,
                    restarts: RestartSchedule::None,
                    canonicalize: false,
                    record_checkpoints: false,
                    seed: 1,
                },
            ),
            (
                "CP: MRV+Degree + Luby Restarts",
                CpConfig {
                    variable_heuristic: VariableHeuristic::MrvThenDegree,
                    value_ordering: ValueOrdering::Ascending,
                    restarts: RestartSchedule::Luby { unit: 32 },
                    canonicalize: false,
                    record_checkpoints: false,
                    seed: 1,
                },
            ),
            (
                "CP: Canonicalized + MRV+Degree",
                CpConfig {
                    variable_heuristic: VariableHeuristic::MrvThenDegree,
                    value_ordering: ValueOrdering::Ascending,
                    restarts: RestartSchedule::None,
                    canonicalize: true,
                    record_checkpoints: false,
                    seed: 1,
                },
            ),
        ];

        for (label, cfg) in cp_variants {
            let mut guard = BudgetGuard::new(budget, CancellationToken::new());
            let res = solve_cp(spec, &graph, 2, &[], &cfg, &mut guard);
            let status = classify_result(res.solutions.len(), res.exhaustive, res.termination);
            rows.push(HeuristicComparisonRow {
                label: label.to_string(),
                backend: SolverBackend::CpTrail,
                status,
                elapsed_ms: guard.elapsed_ms(),
                nodes: guard.nodes,
                conflicts: guard.conflicts,
                propagations: guard.propagations,
            });
        }

        if let Ok((mut dlx, _)) = DlxSolver::build(spec, &graph) {
            let mut guard = BudgetGuard::new(budget, CancellationToken::new());
            let res = dlx.search(2, &[], false, &mut guard);
            rows.push(HeuristicComparisonRow {
                label: "DLX: Algorithm X (MRV column)".to_string(),
                backend: SolverBackend::ExactCoverDlx,
                status: classify_result(res.solutions.len(), res.exhaustive, res.termination),
                elapsed_ms: guard.elapsed_ms(),
                nodes: guard.nodes,
                conflicts: guard.conflicts,
                propagations: guard.propagations,
            });
        }

        if spec.dims.size <= 16 {
            if let Ok(formula) = CnfFormula::encode(spec, &graph) {
                let mut guard = BudgetGuard::new(budget, CancellationToken::new());
                let mut sat = CdclSolver::from_formula(&formula, spec.content_hash());
                let res = sat.search(2, &[], false, &mut guard);
                rows.push(HeuristicComparisonRow {
                    label: "SAT: CDCL (1-UIP + VSIDS + Luby)".to_string(),
                    backend: SolverBackend::CdclSat,
                    status: classify_result(res.solutions.len(), res.exhaustive, res.termination),
                    elapsed_ms: guard.elapsed_ms(),
                    nodes: guard.nodes,
                    conflicts: guard.conflicts,
                    propagations: guard.propagations,
                });
            }
        }

        rows
    }
}

fn classify_result(count: usize, exhaustive: bool, term: TerminationReason) -> SolveStatus {
    match (count, exhaustive, term) {
        (0, true, TerminationReason::Completed) => SolveStatus::Unsat,
        (1, true, TerminationReason::Completed) => SolveStatus::Unique,
        (n, _, _) if n >= 2 => SolveStatus::Multiple,
        (_, false, TerminationReason::Cancelled) => SolveStatus::Cancelled,
        _ => SolveStatus::BudgetExceeded,
    }
}
