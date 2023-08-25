//! Publication-ready pure-Rust SVG board renderer for puzzles, variants, solutions, and hints.

use crate::coords::RegionLayout;
use crate::spec::PuzzleSpec;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt::Write as _;

/// Styling and content options for SVG board export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgRenderOptions {
    pub cell_px: usize,
    pub margin_px: usize,
    pub show_coords: bool,
    pub show_diagonals: bool,
    pub highlight_cells: Vec<usize>,
    pub solution_overlay: Option<Vec<u16>>,
}

impl Default for SvgRenderOptions {
    fn default() -> Self {
        Self {
            cell_px: 52,
            margin_px: 28,
            show_coords: true,
            show_diagonals: true,
            highlight_cells: Vec::new(),
            solution_overlay: None,
        }
    }
}

const JIGSAW_FILLS: &[&str] = &[
    "#eef5fb", "#fdf3e7", "#eef9f0", "#f6effb", "#fef0f3", "#f1f7ed", "#eaf6f6", "#fbf5e9",
    "#f2f2fa",
];

/// Renders a [`PuzzleSpec`] (and optional solution/highlights) to a standalone SVG document.
pub fn render_puzzle_svg(spec: &PuzzleSpec, opts: &SvgRenderOptions) -> String {
    let size = spec.dims.size;
    let cell = opts.cell_px.max(24);
    let margin = opts.margin_px;
    let board_px = size * cell;
    let total_w = board_px + margin * 2;
    let total_h = board_px + margin * 2;
    let hl_set: HashSet<usize> = opts.highlight_cells.iter().copied().collect();

    let mut svg = String::with_capacity(8192);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="{total_h}" viewBox="0 0 {total_w} {total_h}" font-family="Helvetica, Arial, sans-serif">"#
    );
    let _ = writeln!(
        svg,
        r##"  <rect x="0" y="0" width="{total_w}" height="{total_h}" fill="#ffffff"/>"##
    );

    // 1. Cell backgrounds
    for r in 0..size {
        for c in 0..size {
            let idx = r * size + c;
            let x = margin + c * cell;
            let y = margin + r * cell;
            let reg = spec.dims.region_of(r, c).unwrap_or(0);
            let is_diag = spec.variants.diagonal && (r == c || r + c == size - 1);
            let fill = if hl_set.contains(&idx) {
                "#fef3c7"
            } else if matches!(spec.dims.layout, RegionLayout::Jigsaw { .. }) {
                JIGSAW_FILLS[reg % JIGSAW_FILLS.len()]
            } else if is_diag {
                "#f4f6fb"
            } else {
                "#ffffff"
            };
            let _ = writeln!(
                svg,
                r##"  <rect x="{x}" y="{y}" width="{cell}" height="{cell}" fill="{fill}" stroke="#cbd5e1" stroke-width="1"/>"##
            );
        }
    }

    // 2. Diagonals
    if opts.show_diagonals && spec.variants.diagonal {
        let x0 = margin;
        let y0 = margin;
        let x1 = margin + board_px;
        let y1 = margin + board_px;
        let _ = writeln!(
            svg,
            r##"  <line x1="{x0}" y1="{y0}" x2="{x1}" y2="{y1}" stroke="#94a3b8" stroke-width="1.5" stroke-dasharray="6 4"/>"##
        );
        let _ = writeln!(
            svg,
            r##"  <line x1="{x1}" y1="{y0}" x2="{x0}" y2="{y1}" stroke="#94a3b8" stroke-width="1.5" stroke-dasharray="6 4"/>"##
        );
    }

    // 3. Thermometers
    for thermo in &spec.thermometers {
        if thermo.cells.len() < 2 {
            continue;
        }
        let pts: Vec<(f64, f64)> = thermo
            .cells
            .iter()
            .map(|&idx| cell_center(idx, size, cell, margin))
            .collect();
        let bulb_r = cell as f64 * 0.34;
        let stroke_w = cell as f64 * 0.22;
        let _ = writeln!(
            svg,
            r#"  <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="rgba(148,163,184,0.45)"/>"#,
            pts[0].0, pts[0].1, bulb_r
        );
        let d = pts
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{} {x:.1} {y:.1}", if i == 0 { "M" } else { "L" }))
            .collect::<Vec<_>>()
            .join(" ");
        let _ = writeln!(
            svg,
            r#"  <path d="{d}" fill="none" stroke="rgba(148,163,184,0.45)" stroke-width="{stroke_w:.1}" stroke-linecap="round" stroke-linejoin="round"/>"#
        );
    }

    // 4. Arrows
    for arrow in &spec.arrows {
        if arrow.bulb_cells.is_empty() || arrow.shaft_cells.is_empty() {
            continue;
        }
        let bulb_r = cell as f64 * 0.36;
        for &b in &arrow.bulb_cells {
            let (bx, by) = cell_center(b, size, cell, margin);
            let _ = writeln!(
                svg,
                r##"  <circle cx="{bx:.1}" cy="{by:.1}" r="{bulb_r:.1}" fill="rgba(59,130,246,0.12)" stroke="#3b82f6" stroke-width="2"/>"##
            );
        }
        let start = cell_center(*arrow.bulb_cells.last().unwrap(), size, cell, margin);
        let mut path_pts = vec![start];
        for &s in &arrow.shaft_cells {
            path_pts.push(cell_center(s, size, cell, margin));
        }
        let d = path_pts
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{} {x:.1} {y:.1}", if i == 0 { "M" } else { "L" }))
            .collect::<Vec<_>>()
            .join(" ");
        let _ = writeln!(
            svg,
            r##"  <path d="{d}" fill="none" stroke="#3b82f6" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>"##
        );
    }

    // 5. Killer Cages
    for cage in &spec.killer_cages {
        if cage.cells.is_empty() {
            continue;
        }
        let cset: HashSet<usize> = cage.cells.iter().copied().collect();
        let inset = 4usize;
        let mut segs = Vec::new();
        for &idx in &cage.cells {
            let r = idx / size;
            let c = idx % size;
            let x = margin + c * cell;
            let y = margin + r * cell;
            if r == 0 || !cset.contains(&(idx - size)) {
                segs.push(format!("M {} {} L {} {}", x + inset, y + inset, x + cell - inset, y + inset));
            }
            if r + 1 == size || !cset.contains(&(idx + size)) {
                segs.push(format!(
                    "M {} {} L {} {}",
                    x + inset,
                    y + cell - inset,
                    x + cell - inset,
                    y + cell - inset
                ));
            }
            if c == 0 || !cset.contains(&(idx - 1)) {
                segs.push(format!("M {} {} L {} {}", x + inset, y + inset, x + inset, y + cell - inset));
            }
            if c + 1 == size || !cset.contains(&(idx + 1)) {
                segs.push(format!(
                    "M {} {} L {} {}",
                    x + cell - inset,
                    y + inset,
                    x + cell - inset,
                    y + cell - inset
                ));
            }
        }
        let _ = writeln!(
            svg,
            r##"  <path d="{}" fill="none" stroke="#475569" stroke-width="1.3" stroke-dasharray="3 3"/>"##,
            segs.join(" ")
        );
        let anchor = *cage.cells.iter().min().unwrap();
        let ar = anchor / size;
        let ac = anchor % size;
        let tx = margin + ac * cell + 6;
        let ty = margin + ar * cell + 14;
        let _ = writeln!(
            svg,
            r##"  <text x="{tx}" y="{ty}" font-size="11" font-weight="700" fill="#334155">{}</text>"##,
            cage.target
        );
    }

    // 6. Thick region boundaries
    let mut region_lines = Vec::new();
    for r in 0..size {
        for c in 0..size {
            let reg = spec.dims.region_of(r, c).unwrap_or(0);
            let x = margin + c * cell;
            let y = margin + r * cell;
            if r == 0 || spec.dims.region_of(r - 1, c).unwrap_or(reg) != reg {
                region_lines.push(format!("M {x} {y} L {} {y}", x + cell));
            }
            if r + 1 == size || spec.dims.region_of(r + 1, c).unwrap_or(reg) != reg {
                region_lines.push(format!("M {x} {} L {} {}", y + cell, x + cell, y + cell));
            }
            if c == 0 || spec.dims.region_of(r, c - 1).unwrap_or(reg) != reg {
                region_lines.push(format!("M {x} {y} L {x} {}", y + cell));
            }
            if c + 1 == size || spec.dims.region_of(r, c + 1).unwrap_or(reg) != reg {
                region_lines.push(format!("M {} {y} L {} {}", x + cell, x + cell, y + cell));
            }
        }
    }
    let _ = writeln!(
        svg,
        r##"  <path d="{}" fill="none" stroke="#0f172a" stroke-width="2.5" stroke-linecap="square"/>"##,
        region_lines.join(" ")
    );

    // 7. Givens & optional solution digits
    let font_sz = (cell as f64 * 0.48).round() as usize;
    for r in 0..size {
        for c in 0..size {
            let idx = r * size + c;
            let given = spec.givens[idx];
            let sol_v = opts
                .solution_overlay
                .as_ref()
                .and_then(|s| s.get(idx).copied())
                .unwrap_or(0);
            let val = if given > 0 { given } else { sol_v };
            if val == 0 {
                continue;
            }
            let (cx, cy) = cell_center(idx, size, cell, margin);
            let color = if given > 0 { "#0f172a" } else { "#1d4ed8" };
            let weight = if given > 0 { "700" } else { "500" };
            let label = format_symbol(val, size);
            let _ = writeln!(
                svg,
                r#"  <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="{font_sz}" font-weight="{weight}" fill="{color}">{label}</text>"#,
                cy + font_sz as f64 * 0.35
            );
        }
    }

    // 8. Coordinate margin labels
    if opts.show_coords && size <= 25 {
        for i in 0..size {
            let cx = margin + i * cell + cell / 2;
            let cy = margin + i * cell + cell / 2 + 4;
            let _ = writeln!(
                svg,
                r##"  <text x="{cx}" y="{}" text-anchor="middle" font-size="11" fill="#64748b">C{}</text>"##,
                margin.saturating_sub(8),
                i + 1
            );
            let _ = writeln!(
                svg,
                r##"  <text x="{}" y="{cy}" text-anchor="middle" font-size="11" fill="#64748b">R{}</text>"##,
                margin / 2,
                i + 1
            );
        }
    }

    svg.push_str("</svg>\n");
    svg
}

fn cell_center(idx: usize, size: usize, cell: usize, margin: usize) -> (f64, f64) {
    let r = idx / size;
    let c = idx % size;
    (
        (margin + c * cell) as f64 + cell as f64 / 2.0,
        (margin + r * cell) as f64 + cell as f64 / 2.0,
    )
}

fn format_symbol(val: u16, size: usize) -> String {
    if size <= 9 || val <= 9 {
        val.to_string()
    } else if val <= 35 {
        ((b'A' + (val - 10) as u8) as char).to_string()
    } else {
        val.to_string()
    }
}
