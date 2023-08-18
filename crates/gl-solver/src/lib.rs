//! `gl-solver`: Domain propagation, reversible trail, Dancing Links (DLX),
//! built-in CDCL SAT solver, parameterized CP solver, and certificate orchestration.

pub mod cp;
pub mod dlx;
pub mod engine;
pub mod killer_sum;
pub mod portfolio;
pub mod propagator;
pub mod sat;
pub mod sat_rup;
pub mod trail;

pub use cp::{
    solve_cp, CpConfig, CpResult, RestartSchedule, ValueOrdering, VariableHeuristic,
};
pub use dlx::{verify_exact_cover_equivalence, DlxResult, DlxSolver, ExactCoverColumn, ExactCoverMapping};
pub use engine::{EngineResponse, HeuristicComparisonRow, SolverEngine, SolverStrategy};
pub use killer_sum::{derive_killer_residual_cages, DerivedSubCage};
pub use portfolio::{cross_validate_backends, solve_portfolio, CrossBackendAgreement, PortfolioOutcome};
pub use propagator::{propagate_to_fixpoint, PropOutcome};
pub use sat::{verify_sat_equivalence, CdclSolver, CnfFormula, Lit, SatMapping, SatResult};
pub use sat_rup::{dimacs_to_lit, lit_to_dimacs, verify_rup_proof, RupProof};
pub use trail::TrailState;
