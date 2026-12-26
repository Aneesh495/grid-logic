//! `gl-core`: Canonical coordinate contract, typed rule graph, static validation,
//! deterministic PRNG, resource budgets, and certificate types for Grid Logic.

pub mod bitset;
pub mod budget;
pub mod canonical;
pub mod canonical_isomorphism;
pub mod canonical_transform;
pub mod certificate;
pub mod codec;
pub mod coords;
pub mod cost_model;
pub mod equivalence;
pub mod error;
pub mod hodoku_codec;
pub mod human_notation;
pub mod human_profile;
pub mod latin_trade_study;
pub mod notes_state;
pub mod plugin;
pub mod rng;
pub mod rule_graph;
pub mod rule_presets_builder;
pub mod spec;
pub mod svg_render;
pub mod symmetry_group;
pub mod validator;

pub use bitset::CandidateSet;
pub use budget::{BudgetGuard, CancellationToken, SolverBudget, TerminationReason};
pub use canonical::{apply_d4_transform, canonical_puzzle_digest, canonicalize_puzzle, relabel_symbols_canonical};
pub use canonical_isomorphism::{band_stack_given_profile, CanonicalDeduplicator, IsomorphismKey};
pub use canonical_transform::{
    analyze_dihedral_orbits, apply_transform_mapping, audit_transform_preservation,
    build_band_stack_permutation, build_d4_mapping, build_symbol_relabel_mapping,
    canonical_band_stack_key, DihedralOrbitProfile, TransformInvariantAudit, TransformMapping,
};
pub use certificate::{
    CheckpointLabel, CountCertificate, ExistenceCertificate, ProofCoverage, ProofTrace,
    SolveStats, SolveStatus, SolverBackend, TraceCheckpoint, TypedCertificate,
    UniquenessCertificate, UnresolvedReport, UnsatisfiabilityCertificate,
};
pub use codec::{
    format_compact_grid, format_sdk_document, parse_compact_grid, parse_sdk_document,
    read_verified_json, write_atomic_json, IntegrityEnvelope,
};
pub use coords::{
    is_region_connected, CellCoord, ConnectivityPolicy, D4Transform, GridDims, ProfileConfig,
    ProfileTier, RegionLayout, SymmetryKind, EXTENDED_MAX_SIZE, STANDARD_MAX_SIZE,
};
pub use cost_model::{estimate_formulation_cost, FormulationCostEstimate};
pub use equivalence::{audit_rule_graph, diff_puzzle_specs, PuzzleDiff, RuleGraphAudit};
pub use error::{CoreError, CoreResult, ValidationCode, ValidationDiagnostic, ValidationReport};
pub use hodoku_codec::{
    format_simple_sudoku, format_sukaku_candidates, migrate_spec_json, parse_sdm_collection,
    parse_simple_sudoku, parse_sukaku_candidates, SukakuState,
};
pub use human_notation::{
    format_cell_coord, format_hodoku_eliminations, parse_cell_coord, render_ascii_grid, CoordStyle,
};
pub use human_profile::{
    build_variant_compatibility_matrix, format_validation_summary_markdown,
    inspect_variant_set_interactions, summarize_puzzle_profile, CompatibilityLevel,
    PuzzleProfileSummary, VariantInteractionEntry,
};
pub use notes_state::{BoardMarkup, CellColorTag};
pub use plugin::{FormulationSupport, PluginMetadata, PluginRegistry, VariantPlugin};
pub use rng::DeterministicRng;
pub use rule_graph::{ArithmeticConstraint, CellMembership, House, HouseKind, InequalityEdge, RuleGraph};
pub use rule_presets_builder::PuzzleBuilder;
pub use spec::{
    hex_encode, ArrowConstraint, KillerCage, PuzzleOrigin, PuzzleSpec, Thermometer, VariantSet,
    SCHEMA_VERSION,
};
pub use svg_render::{render_puzzle_svg, SvgRenderOptions};
pub use symmetry_group::{d4_preserves_rule_structure, detect_given_symmetry, permute_band_rows};
pub use validator::validate_puzzle_spec;
