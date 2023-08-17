//! Import/export codecs for SadMan (`.sdm`), Simple Sudoku (`.ss`), Sukaku candidate grids,
//! and schema migration from legacy puzzle specification payloads.

use crate::bitset::CandidateSet;
use crate::coords::GridDims;
use crate::error::{CoreError, CoreResult};
use crate::spec::{PuzzleOrigin, PuzzleSpec, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};

/// Parsed Sukaku candidate state (grid values + explicit per-cell candidate masks).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SukakuState {
    pub spec: PuzzleSpec,
    pub candidates: Vec<CandidateSet>,
}

/// Parses a Simple Sudoku (`.ss`) multi-line text puzzle (with `---` box dividers and `.` or `0` blanks).
pub fn parse_simple_sudoku(text: &str, dims: GridDims) -> CoreResult<PuzzleSpec> {
    let size = dims.size;
    let mut digits = Vec::with_capacity(size * size);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.starts_with('+') {
            continue;
        }
        for ch in trimmed.chars() {
            match ch {
                '|' | ' ' | '\t' => continue,
                '.' | '0' | '_' | '*' => digits.push(0),
                '1'..='9' => digits.push((ch as u16) - ('0' as u16)),
                'A'..='Z' => digits.push((ch as u16) - ('A' as u16) + 10),
                'a'..='z' => digits.push((ch as u16) - ('a' as u16) + 10),
                other => {
                    return Err(CoreError::Codec(format!(
                        "unexpected character '{other}' in Simple Sudoku file"
                    )));
                }
            }
        }
    }

    if digits.len() != size * size {
        return Err(CoreError::Codec(format!(
            "Simple Sudoku parsed {} cells, expected {}",
            digits.len(),
            size * size
        )));
    }
    let mut spec = PuzzleSpec::new_classic(dims);
    spec.givens = digits;
    spec.ensure_id();
    Ok(spec)
}

/// Formats a [`PuzzleSpec`] into human-readable Simple Sudoku (`.ss`) box layout.
pub fn format_simple_sudoku(spec: &PuzzleSpec) -> String {
    let size = spec.dims.size;
    let (br, bc) = match spec.dims.layout {
        crate::coords::RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => (block_rows, block_cols),
        _ => (1, size),
    };
    let mut lines = Vec::new();
    let sep = build_ss_separator(size, bc);
    for r in 0..size {
        if r > 0 && br > 0 && r % br == 0 {
            lines.push(sep.clone());
        }
        let mut row_str = String::new();
        for c in 0..size {
            if c > 0 && bc > 0 && c % bc == 0 {
                row_str.push('|');
            }
            let v = spec.givens[r * size + c];
            if v == 0 {
                row_str.push('.');
            } else if v <= 9 {
                row_str.push(char::from_digit(v as u32, 10).unwrap_or('?'));
            } else if v <= 35 {
                row_str.push((b'A' + (v - 10) as u8) as char);
            } else {
                row_str.push('?');
            }
        }
        lines.push(row_str);
    }
    lines.join("\n")
}

fn build_ss_separator(size: usize, bc: usize) -> String {
    let mut s = String::new();
    for c in 0..size {
        if c > 0 && bc > 0 && c % bc == 0 {
            s.push('+');
        }
        s.push('-');
    }
    s
}

/// Parses a multi-line SadMan (`.sdm`) collection of compact single-line puzzles.
pub fn parse_sdm_collection(text: &str, dims: GridDims, default_source: &str) -> CoreResult<Vec<PuzzleSpec>> {
    let mut specs = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let mut spec = crate::codec::parse_compact_grid(line, dims.clone())?;
        spec.origin = Some(PuzzleOrigin {
            source: format!("{default_source}#line-{}", idx + 1),
            license: None,
            seed: None,
            symmetry: None,
            author: None,
        });
        spec.id = None;
        spec.ensure_id();
        specs.push(spec);
    }
    Ok(specs)
}

/// Parses a Sukaku candidate-grid string (`size*size` whitespace-separated tokens of candidate digits,
/// where single-digit tokens represent fixed givens/values or singleton candidates).
pub fn parse_sukaku_candidates(text: &str, dims: GridDims) -> CoreResult<SukakuState> {
    let size = dims.size;
    let total = size * size;
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.len() != total {
        return Err(CoreError::Codec(format!(
            "Sukaku input has {} tokens, expected {total}",
            tokens.len()
        )));
    }

    let mut spec = PuzzleSpec::new_classic(dims);
    let mut candidates = Vec::with_capacity(total);

    for (idx, tok) in tokens.iter().enumerate() {
        let mut set = CandidateSet::empty(size);
        for ch in tok.chars() {
            let sym = match ch {
                '1'..='9' => (ch as u16) - ('0' as u16),
                'A'..='Z' => (ch as u16) - ('A' as u16) + 10,
                'a'..='z' => (ch as u16) - ('a' as u16) + 10,
                '.' | '-' => continue,
                other => {
                    return Err(CoreError::Codec(format!(
                        "invalid Sukaku candidate char '{other}' at cell {idx}"
                    )));
                }
            };
            if sym == 0 || sym as usize > size {
                return Err(CoreError::Codec(format!(
                    "Sukaku candidate symbol {sym} exceeds size {size} at cell {idx}"
                )));
            }
            set.insert(sym);
        }
        if set.is_empty() {
            return Err(CoreError::Codec(format!(
                "Sukaku cell {idx} has empty candidate set"
            )));
        }
        if let Some(single) = set.as_singleton() {
            spec.givens[idx] = single;
        }
        candidates.push(set);
    }
    spec.ensure_id();
    Ok(SukakuState { spec, candidates })
}

/// Formats a [`SukakuState`] into whitespace-aligned Sukaku candidate notation.
pub fn format_sukaku_candidates(state: &SukakuState) -> String {
    let size = state.spec.dims.size;
    let mut lines = Vec::with_capacity(size);
    for r in 0..size {
        let mut row_tokens = Vec::with_capacity(size);
        for c in 0..size {
            let set = &state.candidates[r * size + c];
            let mut s = String::new();
            for sym in set.iter() {
                if sym <= 9 {
                    s.push(char::from_digit(sym as u32, 10).unwrap_or('?'));
                } else {
                    s.push((b'A' + (sym - 10) as u8) as char);
                }
            }
            row_tokens.push(s);
        }
        lines.push(row_tokens.join(" "));
    }
    lines.join("\n")
}

/// Migrates a legacy or unversioned JSON puzzle specification into canonical `grid-logic/v1`.
pub fn migrate_spec_json(raw_json: &str) -> CoreResult<PuzzleSpec> {
    let mut value: serde_json::Value = serde_json::from_str(raw_json)?;
    let obj = value
        .as_object_mut()
        .ok_or_else(|| CoreError::Codec("expected JSON object for puzzle spec".into()))?;
    let schema = obj
        .get("schema_version")
        .and_then(|v| v.as_str())
        .unwrap_or("legacy/v0");
    match schema {
        SCHEMA_VERSION => {}
        "legacy/v0" | "grid-logic/v0" => {
            obj.insert(
                "schema_version".to_string(),
                serde_json::Value::String(SCHEMA_VERSION.to_string()),
            );
            if !obj.contains_key("allow_overlapping_cages") {
                obj.insert(
                    "allow_overlapping_cages".to_string(),
                    serde_json::Value::Bool(false),
                );
            }
            if !obj.contains_key("profile") {
                obj.insert(
                    "profile".to_string(),
                    serde_json::to_value(crate::coords::ProfileConfig::default())?,
                );
            }
        }
        other => return Err(CoreError::UnsupportedSchema(other.to_string())),
    }
    let mut spec: PuzzleSpec = serde_json::from_value(value)?;
    spec.ensure_id();
    Ok(spec)
}
