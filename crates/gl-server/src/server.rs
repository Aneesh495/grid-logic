//! HTTP server wiring API endpoints and static SPA assets for the Interactive Puzzle Lab.

use crate::api::*;
use crate::batch_api::*;
use crate::extra_routes::*;
use gl_core::{CancellationToken, PuzzleSpec};
use gl_generator::GenerateConfig;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

/// Starts the blocking HTTP server on `bind_addr` serving `static_dir` and `/api/v1/*`.
pub fn run_server(
    bind_addr: &str,
    static_dir: PathBuf,
    session_dir: PathBuf,
    shutdown: CancellationToken,
) -> Result<(), String> {
    let server = Server::http(bind_addr).map_err(|e| format!("failed to bind {bind_addr}: {e}"))?;
    let state = AppState::new(session_dir);
    let static_root = Arc::new(static_dir);

    while !shutdown.is_cancelled() {
        match server.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(Some(req)) => {
                let st = state.clone();
                let sr = Arc::clone(&static_root);
                std::thread::spawn(move || {
                    dispatch_request(req, &st, &sr);
                });
            }
            Ok(None) => {}
            Err(e) => {
                return Err(format!("server receive error: {e}"));
            }
        }
    }
    Ok(())
}

/// Dispatches a single HTTP request (exposed for embedded tests as well as the live loop).
pub fn dispatch_request(mut req: Request, state: &AppState, static_dir: &Path) {
    let url = req.url().split('?').next().unwrap_or("/").to_string();
    let method = req.method().clone();

    if method == Method::Options {
        let resp = with_cors(Response::empty(StatusCode(204)));
        let _ = req.respond(resp);
        return;
    }

    if url.starts_with("/api/v1/") {
        let mut body = Vec::new();
        if req.as_reader().take(8 * 1024 * 1024).read_to_end(&mut body).is_err() {
            let _ = req.respond(json_error(400, "failed to read request body"));
            return;
        }
        let resp = match (method, url.as_str()) {
            (Method::Get, "/api/v1/health") => json_ok(&handle_health()),
            (Method::Get, "/api/v1/presets") => json_ok(&handle_presets()),
            (Method::Get, "/api/v1/holdouts") => json_ok(&handle_list_holdouts()),
            (Method::Get, "/api/v1/sessions") => json_ok(&list_sessions(&state.session_dir)),
            (Method::Post, "/api/v1/sessions") => match serde_json::from_slice::<SavedSession>(&body) {
                Ok(sess) => match save_session(&state.session_dir, &sess) {
                    Ok(()) => json_ok(&serde_json::json!({ "saved": true, "session_id": sess.session_id })),
                    Err(e) => json_error(400, &e),
                },
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/validate") => match serde_json::from_slice::<PuzzleSpec>(&body) {
                Ok(spec) => json_ok(&handle_validate(&spec)),
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/solve") => match serde_json::from_slice::<SolveRequest>(&body) {
                Ok(sr) => json_ok(&handle_solve(state, sr)),
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/cancel") => match serde_json::from_slice::<CancelRequest>(&body) {
                Ok(cr) => {
                    let cancelled = state.cancel_request(&cr.request_id);
                    json_ok(&serde_json::json!({ "cancelled": cancelled }))
                }
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/tutor/step") => {
                match serde_json::from_slice::<TutorStepRequest>(&body) {
                    Ok(tr) => json_ok(&handle_tutor_step(tr)),
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/tutor/solve") => match serde_json::from_slice::<PuzzleSpec>(&body) {
                Ok(spec) => match handle_tutor_solve(&spec) {
                    Ok(rep) => json_ok(&rep),
                    Err(e) => json_error(400, &e),
                },
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/verify") => match serde_json::from_slice::<VerifyRequest>(&body) {
                Ok(vr) => json_ok(&handle_verify(vr)),
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/generate") => match serde_json::from_slice::<GenerateConfig>(&body) {
                Ok(gc) => match handle_generate(gc) {
                    Ok(gp) => json_ok(&gp),
                    Err(e) => json_error(400, &e),
                },
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/compare-heuristics") => {
                match serde_json::from_slice::<PuzzleSpec>(&body) {
                    Ok(spec) => json_ok(&handle_compare_heuristics(&spec)),
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/ocr") => match serde_json::from_slice::<OcrRequest>(&body) {
                Ok(or) => match handle_ocr(or) {
                    Ok(res) => json_ok(&res),
                    Err(e) => json_error(400, &e),
                },
                Err(e) => json_error(400, &e.to_string()),
            },
            (Method::Post, "/api/v1/ocr/sample-png") => {
                match serde_json::from_slice::<OcrSampleRequest>(&body) {
                    Ok(sr) => match handle_ocr_sample(sr) {
                        Ok(res) => json_ok(&res),
                        Err(e) => json_error(400, &e),
                    },
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/export-svg") => {
                match serde_json::from_slice::<ExportSvgRequest>(&body) {
                    Ok(er) => json_ok(&handle_export_svg(er)),
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/cost-estimate") => {
                match serde_json::from_slice::<PuzzleSpec>(&body) {
                    Ok(spec) => json_ok(&handle_cost_estimate(&spec)),
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/rule-graph") => {
                match serde_json::from_slice::<PuzzleSpec>(&body) {
                    Ok(spec) => json_ok(&handle_inspect_rule_graph(&spec)),
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/sukaku/parse") => {
                match serde_json::from_slice::<SukakuParseRequest>(&body) {
                    Ok(sr) => match handle_parse_sukaku(sr) {
                        Ok(res) => json_ok(&res),
                        Err(e) => json_error(400, &e),
                    },
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/simple-sudoku/parse") => {
                match serde_json::from_slice::<SukakuParseRequest>(&body) {
                    Ok(sr) => match handle_parse_simple_sudoku(sr) {
                        Ok(res) => json_ok(&res),
                        Err(e) => json_error(400, &e),
                    },
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/format-text") => {
                match serde_json::from_slice::<PuzzleSpec>(&body) {
                    Ok(spec) => json_ok(&handle_format_text_variants(&spec)),
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            (Method::Post, "/api/v1/batch-solve") => {
                match serde_json::from_slice::<BatchSolveRequest>(&body) {
                    Ok(br) => match handle_batch_solve(state, br) {
                        Ok(res) => json_ok(&res),
                        Err(e) => json_error(400, &e),
                    },
                    Err(e) => json_error(400, &e.to_string()),
                }
            }
            _ => json_error(404, "unknown API endpoint"),
        };
        let _ = req.respond(resp);
        return;
    }

    // Serve static frontend assets with SPA index.html fallback
    let rel = url.trim_start_matches('/');
    let safe_rel = if rel.is_empty() { "index.html" } else { rel };
    let candidate = static_dir.join(safe_rel);
    let target = if candidate.is_file() && !safe_rel.contains("..") {
        candidate
    } else {
        static_dir.join("index.html")
    };

    if let Ok(bytes) = fs::read(&target) {
        let ct = content_type_for(&target);
        let mut resp = Response::from_data(bytes);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], ct.as_bytes()) {
            resp = resp.with_header(h);
        }
        let _ = req.respond(with_cors(resp));
    } else {
        let fallback = "<!doctype html><html><body><h1>Grid Logic API</h1><p>Static UI bundle not built yet. Run <code>make build</code> or <code>cd web && npm run build</code>.</p></body></html>";
        let mut resp = Response::from_string(fallback).with_status_code(StatusCode(200));
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]) {
            resp = resp.with_header(h);
        }
        let _ = req.respond(with_cors(resp));
    }
}

fn content_type_for(path: &Path) -> &'static str {
    match path.extension().and_then(|s| s.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn json_ok<T: serde::Serialize>(val: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    let data = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    let mut resp = Response::from_data(data).with_status_code(StatusCode(200));
    if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]) {
        resp = resp.with_header(h);
    }
    with_cors(resp)
}

fn json_error(code: u16, msg: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let data = serde_json::to_vec(&serde_json::json!({ "error": msg })).unwrap_or_default();
    let mut resp = Response::from_data(data).with_status_code(StatusCode(code));
    if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]) {
        resp = resp.with_header(h);
    }
    with_cors(resp)
}

fn with_cors<R: std::io::Read>(mut resp: Response<R>) -> Response<R> {
    if let Ok(h) = Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]) {
        resp = resp.with_header(h);
    }
    if let Ok(h) = Header::from_bytes(
        &b"Access-Control-Allow-Methods"[..],
        &b"GET, POST, OPTIONS"[..],
    ) {
        resp = resp.with_header(h);
    }
    if let Ok(h) = Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type"[..]) {
        resp = resp.with_header(h);
    }
    resp
}
