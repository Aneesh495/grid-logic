//! Printable HTML/SVG puzzle booklet generator and CSV catalog exporter for generated puzzles.

use crate::builder::GeneratedPuzzle;
use gl_core::{format_compact_grid, render_puzzle_svg, SvgRenderOptions};
use std::fmt::Write as _;

/// Renders a collection of verified [`GeneratedPuzzle`] records into a self-contained
/// printable HTML booklet with embedded vector SVG boards and verified answer keys.
pub fn render_html_booklet(title: &str, puzzles: &[GeneratedPuzzle]) -> String {
    let mut html = String::with_capacity(puzzles.len() * 4096);
    let _ = writeln!(
        html,
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <title>{title}</title>
  <style>
    body {{ font-family: Helvetica, Arial, sans-serif; margin: 24px; color: #0f172a; }}
    h1 {{ border-bottom: 2px solid #0f172a; padding-bottom: 8px; }}
    .grid-pack {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 24px; }}
    .card {{ border: 1px solid #cbd5e1; border-radius: 8px; padding: 14px; page-break-inside: avoid; }}
    .meta {{ font-size: 12px; color: #475569; margin-bottom: 8px; }}
    .answer-row {{ font-family: monospace; font-size: 11px; word-break: break-all; margin-top: 6px; }}
  </style>
</head>
<body>
  <h1>{title}</h1>
  <p>Total verified puzzles: {}</p>
  <div class="grid-pack">"#,
        puzzles.len()
    );

    let svg_opts = SvgRenderOptions {
        cell_px: 36,
        margin_px: 20,
        show_coords: false,
        show_diagonals: true,
        highlight_cells: Vec::new(),
        solution_overlay: None,
    };

    for (idx, p) in puzzles.iter().enumerate() {
        let variants = p.spec.variants.enabled_names().join(", ");
        let seed = p.spec.origin.as_ref().and_then(|o| o.seed).unwrap_or(0);
        let svg = render_puzzle_svg(&p.spec, &svg_opts);
        let _ = writeln!(
            html,
            r#"    <article class="card">
      <h3>Puzzle #{} ({}x{})</h3>
      <div class="meta">Difficulty: <strong>{:?}</strong> (score {}) | Variants: {} | Seed: {}</div>
      {}
    </article>"#,
            idx + 1,
            p.spec.dims.size,
            p.spec.dims.size,
            p.difficulty.band,
            p.difficulty.score,
            variants,
            seed,
            svg
        );
    }

    let _ = writeln!(html, "  </div>\n  <h2>Verified Answer Key</h2>");
    for (idx, p) in puzzles.iter().enumerate() {
        let compact = format_compact_grid(&p.solution, p.spec.dims.size);
        let _ = writeln!(
            html,
            r#"  <div class="answer-row"><strong>#{}:</strong> {} (cert: {}...)</div>"#,
            idx + 1,
            compact,
            &p.uniqueness.cert_hash[..12.min(p.uniqueness.cert_hash.len())]
        );
    }
    html.push_str("</body>\n</html>\n");
    html
}

/// Exports a tabular CSV summary of a puzzle collection for calibration spreadsheets.
pub fn export_catalog_csv(puzzles: &[GeneratedPuzzle]) -> String {
    let mut csv = String::from(
        "index,puzzle_id,size,variants,difficulty_band,score,max_tier,tutor_steps,branch_width,given_count,uniqueness_cert_hash\n",
    );
    for (idx, p) in puzzles.iter().enumerate() {
        let id = p.spec.id.as_deref().unwrap_or("unknown");
        let vars = p.spec.variants.enabled_names().join("+");
        let _ = writeln!(
            csv,
            "{},{},{},{},{:?},{},{:?},{},{},{},{}",
            idx + 1,
            id,
            p.spec.dims.size,
            vars,
            p.difficulty.band,
            p.difficulty.score,
            p.difficulty.max_tier,
            p.difficulty.tutor_steps,
            p.difficulty.branch_width,
            p.difficulty.given_count,
            p.uniqueness.cert_hash
        );
    }
    csv
}
