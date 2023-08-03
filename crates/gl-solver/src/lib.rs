//! `gl-solver`: Domain propagation, reversible trail, Dancing Links (DLX),
//! built-in CDCL SAT solver, parameterized CP solver, and certificate orchestration.

pub mod cp;
pub mod dlx;
pub mod engine;
pub mod propagator;
pub mod sat;
pub mod trail;

pub use cp::{
    solve_cp, CpConfig, CpResult, RestartSchedule, ValueOrdering, VariableHeuristic,
};
pub use dlx::{verify_exact_cover_equivalence, DlxResult, DlxSolver, ExactCoverColumn, ExactCoverMapping};
pub use engine::{EngineResponse, HeuristicComparisonRow, SolverEngine, SolverStrategy};
pub use propagator::{propagate_to_fixpoint, PropOutcome};
pub use sat::{verify_sat_equivalence, CdclSolver, CnfFormula, Lit, SatMapping, SatResult};
pub use trail::TrailState;
