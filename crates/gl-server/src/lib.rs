//! `gl-server`: Local HTTP API and static web asset server for the Grid Logic Puzzle Lab.

pub mod api;
pub mod batch_api;
pub mod extra_routes;
pub mod presets;
pub mod server;
pub mod session_store;

pub use api::{
    handle_compare_heuristics, handle_generate, handle_health, handle_ocr, handle_ocr_sample,
    handle_presets, handle_solve, handle_tutor_solve, handle_tutor_step, handle_validate,
    handle_verify, list_sessions, save_session, AppState, SavedSession, SolveApiResponse,
    SolveRequest,
};
pub use presets::{builtin_presets, integrated_diagonal_killer_demo_spec, PuzzlePreset};
pub use server::run_server;
pub use session_store::{PersistentSessionStore, SessionCatalogMetadata, SessionIndexEntry};
