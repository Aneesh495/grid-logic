//! Human-readable Sudoku notation codecs (R1C1, A1, Hodoku elimination syntax)
//! and Unicode/ASCII box-drawing board renderer.

use crate::coords::{CellCoord, RegionLayout};
use crate::spec::PuzzleSpec;
use std::fmt::Write as _;

/// Coordinate formatting style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordStyle {
    /// `R1C1` .. `R9C9`
    RowCol1Based,
    /// `r1c1` .. `r9c9`
    HodokuLower,
    /// Row letter + col digit (`A1` .. `I9`) for `size <= 25`
    AlphaRowCol,
}

/// Formats a cell coordinate according to `style`.
pub fn format_cell_coord(cell: usize, size: usize, style: CoordStyle) -> String {
    let Some(CellCoord { row, col }) = CellCoord::from_index(cell, size) else {
        return format!("cell#{cell}");
    };
    let r = row as usize + 1;
    let c = col as usize + 1;
    match style {
        CoordStyle::RowCol1Based => format!("R{r}C{c}"),
        CoordStyle::HodokuLower => format!("r{r}c{c}"),
        CoordStyle::AlphaRowCol => {
            if r <= 26 {
                let letter = (b'A' + (r - 1) as u8) as char;
                format!("{letter}{c}")
            } else {
                format!("R{r}C{c}")
            }
        }
    }
}

/// Parses a human-readable coordinate token (`R3C4`, `r3c4`, or `C4`) into a flat cell index.
pub fn parse_cell_coord(token: &str, size: usize) -> Option<usize> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let upper = t.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix('R') {
        if let Some((r_str, c_str)) = rest.split_once('C') {
            let r: usize = r_str.parse().ok()?;
            let c: usize = c_str.parse().ok()?;
            if r >= 1 && r <= size && c >= 1 && c <= size {
                return Some((r - 1) * size + (c - 1));
            }
        }
        return None;
    }
    let first = upper.chars().next()?;
    if first.is_ascii_alphabetic() && size <= 25 {
        let r = (first as u8 - b'A') as usize + 1;
        let c: usize = upper[1..].parse().ok()?;
        if r >= 1 && r <= size && c >= 1 && c <= size {
            return Some((r - 1) * size + (c - 1));
        }
    }
    None
}

/// Formats a Hodoku-style elimination string, e.g. `r1c2,r1c3<>4,5`.
pub fn format_hodoku_eliminations(
    cells: &[usize],
    symbols: &[u16],
    size: usize,
) -> String {
    let cell_part = cells
        .iter()
        .map(|&c| format_cell_coord(c, size, CoordStyle::HodokuLower))
        .collect::<Vec<_>>()
        .join(",");
    let sym_part = symbols
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!("{cell_part}<>{sym_part}")
}

/// Renders a puzzle or solution grid with clean ASCII box dividers.
pub fn render_ascii_grid(spec: &PuzzleSpec, values: &[u16]) -> String {
    let size = spec.dims.size;
    let (br, bc) = match spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => (block_rows, block_cols),
        _ => (1, size),
    };

    let cell_w = if size >= 10 { 3 } else { 2 };
    let mut sep = String::from("+");
    for c in 0..size {
        for _ in 0..cell_w {
            sep.push('-');
        }
        if (c + 1) % bc == 0 {
            sep.push_str("-+");
        }
    }

    let mut out = String::new();
    let _ = writeln!(out, "{sep}");
    for r in 0..size {
        out.push('|');
        for c in 0..size {
            let idx = r * size + c;
            let v = values.get(idx).copied().unwrap_or(0);
            if size >= 10 {
                if v == 0 {
                    out.push_str("  .");
                } else {
                    let _ = write!(out, "{v:3}");
                }
            } else if v == 0 {
                out.push_str(" .");
            } else {
                let _ = write!(out, " {v}");
            }
            if (c + 1) % bc == 0 {
                out.push_str(" |");
            }
        }
        out.push('\n');
        if (r + 1) % br == 0 {
            let _ = writeln!(out, "{sep}");
        }
    }
    out
}
