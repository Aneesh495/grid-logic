//! Request/response payloads and core JSON API handlers for the Puzzle Lab backend.

use crate::presets::{builtin_presets, PuzzlePreset};
use gl_core::{
    read_verified_json, validate_puzzle_spec, write_atomic_json, CancellationToken, GridDims,
    PluginMetadata, PluginRegistry, ProfileConfig, PuzzleSpec, RuleGraph, SolveStatus,
    SolverBudget, TypedCertificate, ValidationReport,
};
use gl_generator::{generate_puzzle, GenerateConfig, GeneratedPuzzle};
use gl_ocr::{recognize_grid, render_grid_image, LumaImage, OcrImportResult};
use gl_solver::{HeuristicComparisonRow, SolverEngine, SolverStrategy};
use gl_tutor::{BifurcationAdvice, DeductionStep, HumanTutor, TutorBoard, TutorReport};
use gl_verifier::{CertificateVerifier, VerificationVerdict};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Shared backend state managing active cancellation tokens and saved puzzle sessions.
#[derive(Clone)]
pub struct AppState {
    pub session_dir: PathBuf,
    pub active_tokens: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl AppState {
    pub fn new(session_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&session_dir);
        Self {
            session_dir,
            active_tokens: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn register_token(&self, request_id: &str) -> CancellationToken {
        let tok = CancellationToken::new();
        if let Ok(mut map) = self.active_tokens.lock() {
            map.insert(request_id.to_string(), tok.clone());
        }
        tok
    }

    pub fn finish_token(&self, request_id: &str) {
        if let Ok(mut map) = self.active_tokens.lock() {
            map.remove(request_id);
        }
    }

    pub fn cancel_request(&self, request_id: &str) -> bool {
        if let Ok(map) = self.active_tokens.lock() {
            if let Some(tok) = map.get(request_id) {
                tok.cancel();
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub service: &'static str,
    pub version: &'static str,
    pub standard_profile: ProfileConfig,
    pub extended_profile: ProfileConfig,
    pub plugins: Vec<PluginMetadata>,
}

#[derive(Debug, Serialize)]
pub struct PresetsResponse {
    pub presets: Vec<PuzzlePreset>,
}

#[derive(Debug, Serialize)]
pub struct ValidateResponse {
    pub validation: ValidationReport,
    pub rule_graph_summary: Option<RuleGraphSummary>,
}

#[derive(Debug, Serialize)]
pub struct RuleGraphSummary {
    pub houses: usize,
    pub inequality_edges: usize,
    pub arithmetic_constraints: usize,
}

#[derive(Debug, Deserialize)]
pub struct SolveRequest {
    pub spec: PuzzleSpec,
    #[serde(default)]
    pub strategy: SolverStrategy,
    #[serde(default = "default_limit")]
    pub limit: usize,
    pub budget: Option<SolverBudget>,
    pub request_id: Option<String>,
}

const fn default_limit() -> usize {
    2
}

#[derive(Debug, Serialize)]
pub struct SolveApiResponse {
    pub status: SolveStatus,
    pub validation: ValidationReport,
    pub certificates: Vec<TypedCertificate>,
    pub verifier_verdicts: Vec<VerificationVerdict>,
    pub elapsed_ms: u64,
    pub nodes: u64,
    pub conflicts: u64,
}

#[derive(Debug, Deserialize)]
pub struct CancelRequest {
    pub request_id: String,
}

#[derive(Debug, Deserialize)]
pub struct TutorStepRequest {
    pub spec: PuzzleSpec,
    /// Current user-filled values (0 = empty); defaults to `spec.givens` if omitted.
    pub current_grid: Option<Vec<u16>>,
    /// Optional explicit candidate eliminations already applied by the user.
    pub user_eliminations: Option<Vec<(usize, u16)>>,
    pub step_index: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct TutorStepResponse {
    pub valid: bool,
    pub solved: bool,
    pub step: Option<DeductionStep>,
    pub bifurcation: Option<BifurcationAdvice>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VerifyRequest {
    pub spec: PuzzleSpec,
    pub certificate: TypedCertificate,
    pub oracle_node_budget: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct OcrRequest {
    pub image_base64: String,
    pub size: usize,
    pub threshold: Option<f32>,
}

#[derive(Debug, Deserialize)]
pub struct OcrSampleRequest {
    pub givens: Vec<u16>,
    pub size: usize,
}

#[derive(Debug, Serialize)]
pub struct OcrSampleResponse {
    pub png_base64: String,
    pub width: usize,
    pub height: usize,
}

/// Persisted puzzle workspace session including branching undo/redo nodes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub session_id: String,
    pub title: String,
    pub updated_at_epoch_ms: u64,
    pub spec: PuzzleSpec,
    pub history_nodes: serde_json::Value,
    pub active_node_id: String,
}

pub fn handle_health() -> HealthResponse {
    HealthResponse {
        service: "grid-logic-server",
        version: env!("CARGO_PKG_VERSION"),
        standard_profile: ProfileConfig::standard(),
        extended_profile: ProfileConfig::extended(),
        plugins: PluginRegistry::builtin().all_metadata(),
    }
}

pub fn handle_presets() -> PresetsResponse {
    PresetsResponse {
        presets: builtin_presets(),
    }
}

pub fn handle_validate(spec: &PuzzleSpec) -> ValidateResponse {
    let validation = validate_puzzle_spec(spec);
    let summary = if validation.valid {
        let g = RuleGraph::from_spec(spec);
        Some(RuleGraphSummary {
            houses: g.houses.len(),
            inequality_edges: g.inequality_edges.len(),
            arithmetic_constraints: g.arithmetic_constraints.len(),
        })
    } else {
        None
    };
    ValidateResponse {
        validation,
        rule_graph_summary: summary,
    }
}

pub fn handle_solve(state: &AppState, req: SolveRequest) -> SolveApiResponse {
    let budget = req.budget.unwrap_or_else(SolverBudget::interactive);
    let tok = if let Some(ref rid) = req.request_id {
        state.register_token(rid)
    } else {
        CancellationToken::new()
    };

    let resp = SolverEngine::count_with_certificates(
        &req.spec,
        req.limit.clamp(1, 32),
        req.strategy,
        budget,
        tok,
    );

    if let Some(ref rid) = req.request_id {
        state.finish_token(rid);
    }

    let verifier_verdicts = resp
        .certificates
        .iter()
        .map(|c| CertificateVerifier::verify(&req.spec, c, 150_000))
        .collect();

    SolveApiResponse {
        status: resp.status,
        validation: resp.validation,
        certificates: resp.certificates,
        verifier_verdicts,
        elapsed_ms: resp.stats.elapsed_ms,
        nodes: resp.stats.nodes,
        conflicts: resp.stats.conflicts,
    }
}

pub fn handle_tutor_step(req: TutorStepRequest) -> TutorStepResponse {
    let mut working = req.spec.clone();
    if let Some(ref grid) = req.current_grid {
        if grid.len() == working.givens.len() {
            working.givens = grid.clone();
        }
    }
    let val = validate_puzzle_spec(&working);
    if !val.valid {
        return TutorStepResponse {
            valid: false,
            solved: false,
            step: None,
            bifurcation: None,
            error: Some(
                val.diagnostics
                    .into_iter()
                    .map(|d| d.message)
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
        };
    }

    let graph = RuleGraph::from_spec(&working);
    let mut board = match TutorBoard::from_spec(&working, &graph) {
        Ok(b) => b,
        Err(e) => {
            return TutorStepResponse {
                valid: false,
                solved: false,
                step: None,
                bifurcation: None,
                error: Some(e),
            };
        }
    };
    if let Some(elims) = req.user_eliminations {
        for (c, sym) in elims {
            if c < board.cell_count && board.grid[c] == 0 {
                board.candidates[c].remove(sym);
            }
        }
    }

    if board.is_solved() {
        return TutorStepResponse {
            valid: true,
            solved: true,
            step: None,
            bifurcation: None,
            error: None,
        };
    }

    let step = HumanTutor::next_step(&board, &graph, req.step_index.unwrap_or(1));
    let bifurcation = if step.is_none() {
        HumanTutor::explain_bifurcation(&board, &graph)
    } else {
        None
    };

    TutorStepResponse {
        valid: true,
        solved: false,
        step,
        bifurcation,
        error: None,
    }
}

pub fn handle_tutor_solve(spec: &PuzzleSpec) -> Result<TutorReport, String> {
    HumanTutor::solve_human(spec, 1000)
}

pub fn handle_verify(req: VerifyRequest) -> VerificationVerdict {
    CertificateVerifier::verify(
        &req.spec,
        &req.certificate,
        req.oracle_node_budget.unwrap_or(150_000),
    )
}

pub fn handle_generate(cfg: GenerateConfig) -> Result<GeneratedPuzzle, String> {
    generate_puzzle(&cfg)
}

pub fn handle_compare_heuristics(spec: &PuzzleSpec) -> Vec<HeuristicComparisonRow> {
    SolverEngine::compare_heuristics(spec, SolverBudget::interactive())
}

pub fn handle_ocr(req: OcrRequest) -> Result<OcrImportResult, String> {
    let raw = decode_base64(req.image_base64.trim())?;
    let img = LumaImage::decode_bytes(&raw).map_err(|e| e.to_string())?;
    recognize_grid(&img, req.size, req.threshold.unwrap_or(0.70))
}

pub fn handle_ocr_sample(req: OcrSampleRequest) -> Result<OcrSampleResponse, String> {
    if req.givens.len() != req.size * req.size {
        return Err("givens length mismatch".into());
    }
    let img = render_grid_image(&req.givens, req.size, 44);
    let png = img.encode_png().map_err(|e| e.to_string())?;
    Ok(OcrSampleResponse {
        png_base64: encode_base64(&png),
        width: img.width,
        height: img.height,
    })
}

pub fn save_session(dir: &Path, session: &SavedSession) -> Result<(), String> {
    let safe_id: String = session
        .session_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if safe_id.is_empty() {
        return Err("invalid session_id".into());
    }
    let path = dir.join(format!("{safe_id}.json"));
    write_atomic_json(&path, session).map_err(|e| e.to_string())
}

pub fn list_sessions(dir: &Path) -> Vec<SavedSession> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for ent in entries.flatten() {
        let p = ent.path();
        if p.extension().and_then(|s| s.to_str()) == Some("json") {
            if let Ok(sess) = read_verified_json::<SavedSession>(&p) {
                out.push(sess);
            }
        }
    }
    out.sort_by(|a, b| b.updated_at_epoch_ms.cmp(&a.updated_at_epoch_ms));
    out
}

/// Helper to build a [`GridDims`] quickly for external tests.
#[allow(dead_code)]
fn _dims_anchor() -> GridDims {
    GridDims::classic_9x9()
}

/// Minimal standard-alphabet base64 decoder (zero external dependency).
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let s = input.split(',').next_back().unwrap_or(input);
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("invalid base64 length".into());
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    let val = |c: u8| -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("invalid base64 byte {c}")),
        }
    };
    for ch in clean.chunks_exact(4) {
        let a = val(ch[0])?;
        let b = val(ch[1])?;
        out.push((a << 2) | (b >> 4));
        if ch[2] != b'=' {
            let c = val(ch[2])?;
            out.push((b << 4) | (c >> 2));
            if ch[3] != b'=' {
                let d = val(ch[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

/// Minimal base64 encoder.
pub fn encode_base64(bytes: &[u8]) -> String {
    const TAB: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for ch in bytes.chunks(3) {
        let b0 = ch[0] as usize;
        let b1 = *ch.get(1).unwrap_or(&0) as usize;
        let b2 = *ch.get(2).unwrap_or(&0) as usize;
        out.push(TAB[b0 >> 2] as char);
        out.push(TAB[((b0 & 3) << 4) | (b1 >> 4)] as char);
        if ch.len() > 1 {
            out.push(TAB[((b1 & 0x0f) << 2) | (b2 >> 6)] as char);
        } else {
            out.push('=');
        }
        if ch.len() > 2 {
            out.push(TAB[b2 & 0x3f] as char);
        } else {
            out.push('=');
        }
    }
    out
}
