//! Extended API handlers for SVG export, formulation cost estimation, rule graph inspection,
//! Sukaku candidate codecs, and server telemetry.

use gl_core::{
    audit_rule_graph, estimate_formulation_cost, format_simple_sudoku, format_sukaku_candidates,
    parse_simple_sudoku, parse_sukaku_candidates, render_puzzle_svg, FormulationCostEstimate,
    GridDims, PuzzleSpec, RuleGraph, RuleGraphAudit, SukakuState, SvgRenderOptions,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

/// Lightweight atomic telemetry counters for the live Puzzle Lab server.
#[derive(Default)]
pub struct ServerTelemetry {
    pub requests_total: AtomicU64,
    pub solve_requests: AtomicU64,
    pub tutor_requests: AtomicU64,
    pub ocr_requests: AtomicU64,
}

impl ServerTelemetry {
    pub fn snapshot(&self) -> TelemetrySnapshot {
        TelemetrySnapshot {
            requests_total: self.requests_total.load(Ordering::Relaxed),
            solve_requests: self.solve_requests.load(Ordering::Relaxed),
            tutor_requests: self.tutor_requests.load(Ordering::Relaxed),
            ocr_requests: self.ocr_requests.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetrySnapshot {
    pub requests_total: u64,
    pub solve_requests: u64,
    pub tutor_requests: u64,
    pub ocr_requests: u64,
}

#[derive(Debug, Deserialize)]
pub struct ExportSvgRequest {
    pub spec: PuzzleSpec,
    #[serde(default)]
    pub options: SvgRenderOptions,
}

#[derive(Debug, Serialize)]
pub struct ExportSvgResponse {
    pub svg: String,
}

#[derive(Debug, Serialize)]
pub struct RuleGraphInspectionResponse {
    pub graph: RuleGraph,
    pub audit: RuleGraphAudit,
    pub cost_estimate: FormulationCostEstimate,
}

#[derive(Debug, Deserialize)]
pub struct SukakuParseRequest {
    pub text: String,
    pub block_rows: usize,
    pub block_cols: usize,
}

#[derive(Debug, Serialize)]
pub struct SukakuFormatResponse {
    pub sukaku: String,
    pub simple_sudoku: String,
}

pub fn handle_export_svg(req: ExportSvgRequest) -> ExportSvgResponse {
    ExportSvgResponse {
        svg: render_puzzle_svg(&req.spec, &req.options),
    }
}

pub fn handle_cost_estimate(spec: &PuzzleSpec) -> FormulationCostEstimate {
    estimate_formulation_cost(spec)
}

pub fn handle_inspect_rule_graph(spec: &PuzzleSpec) -> RuleGraphInspectionResponse {
    let graph = RuleGraph::from_spec(spec);
    let audit = audit_rule_graph(&graph);
    let cost_estimate = estimate_formulation_cost(spec);
    RuleGraphInspectionResponse {
        graph,
        audit,
        cost_estimate,
    }
}

pub fn handle_parse_sukaku(req: SukakuParseRequest) -> Result<SukakuState, String> {
    let dims = GridDims::rectangular(req.block_rows, req.block_cols);
    parse_sukaku_candidates(&req.text, dims).map_err(|e| e.to_string())
}

pub fn handle_parse_simple_sudoku(req: SukakuParseRequest) -> Result<PuzzleSpec, String> {
    let dims = GridDims::rectangular(req.block_rows, req.block_cols);
    parse_simple_sudoku(&req.text, dims).map_err(|e| e.to_string())
}

pub fn handle_format_text_variants(spec: &PuzzleSpec) -> SukakuFormatResponse {
    let mut state = SukakuState {
        spec: spec.clone(),
        candidates: Vec::new(),
    };
    let mut markup = gl_core::BoardMarkup::from_spec(spec);
    markup.autofill_center_notes(spec);
    for cell in 0..spec.dims.cell_count() {
        let mut set = gl_core::CandidateSet::empty(spec.dims.size);
        if spec.givens[cell] != 0 {
            set.insert(spec.givens[cell]);
        } else {
            for &sym in &markup.center_notes[cell] {
                set.insert(sym);
            }
        }
        state.candidates.push(set);
    }
    SukakuFormatResponse {
        sukaku: format_sukaku_candidates(&state),
        simple_sudoku: format_simple_sudoku(spec),
    }
}
