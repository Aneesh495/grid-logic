//! `gl-solver`: Domain propagation, reversible trail, Dancing Links (DLX),
//! built-in CDCL SAT solver, parameterized CP solver, and certificate orchestration.

pub mod all_different_matching;
pub mod cdcl_rup_emitter;
pub mod cnf_cardinality;
pub mod cp;
pub mod dlx;
pub mod dlx_audit;
pub mod engine;
pub mod killer_dp_exact;
pub mod killer_sum;
pub mod portfolio;
pub mod propagator;
pub mod restarts_analysis;
pub mod sat;
pub mod sat_audit;
pub mod sat_rup;
pub mod thermo_chain;
pub mod trail;

pub use all_different_matching::propagate_all_different_matching;
pub use cdcl_rup_emitter::{solve_cnf_with_rup, SatWithRupOutcome};
pub use cnf_cardinality::{
    evaluate_cnf_clauses, CardinalityCnfBuilder, CnfBuilderStats,
};
pub use cp::{
    solve_cp, CpConfig, CpResult, RestartSchedule, ValueOrdering, VariableHeuristic,
};
pub use dlx::{verify_exact_cover_equivalence, DlxResult, DlxSolver, ExactCoverColumn, ExactCoverMapping};
pub use dlx_audit::{audit_exact_cover_bijection, build_and_audit_dlx, DlxMatrixDiagnostics};
pub use engine::{EngineResponse, HeuristicComparisonRow, SolverEngine, SolverStrategy};
pub use killer_dp_exact::propagate_arithmetic_exact_dp;
pub use killer_sum::{derive_killer_residual_cages, DerivedSubCage};
pub use portfolio::{cross_validate_backends, solve_portfolio, CrossBackendAgreement, PortfolioOutcome};
pub use propagator::{propagate_to_fixpoint, PropOutcome};
pub use restarts_analysis::{
    analyze_proof_trace, luby_multiplier, recommend_search_profile, AdaptiveSearchRecommendation,
    ConflictClauseStats, DepthTelemetryBucket, GlucoseEmaRestartController, TraceSearchAnalytics,
};
pub use sat::{verify_sat_equivalence, CdclSolver, CnfFormula, Lit, SatMapping, SatResult};
pub use sat_audit::{audit_cnf_formula, format_dimacs_cnf, CnfAuditReport};
pub use sat_rup::{dimacs_to_lit, lit_to_dimacs, verify_rup_proof, RupProof};
pub use thermo_chain::propagate_thermometer_transitive_closure;
pub use trail::TrailState;
