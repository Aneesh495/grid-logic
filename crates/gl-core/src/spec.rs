//! Canonical puzzle specification types and SHA-256 identity hashing.

use crate::coords::{GridDims, ProfileConfig, SymmetryKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Current canonical schema identifier for serialized specs and certificates.
pub const SCHEMA_VERSION: &str = "grid-logic/v1";

/// Bitmask-style struct declaring active Sudoku rule plugins on a puzzle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct VariantSet {
    pub classic: bool,
    pub diagonal: bool,
    pub jigsaw: bool,
    pub anti_knight: bool,
    pub killer: bool,
    pub thermometer: bool,
    pub arrow: bool,
}

impl VariantSet {
    /// Standard 9x9 or rectangular classic Sudoku.
    pub const fn classic_only() -> Self {
        Self {
            classic: true,
            diagonal: false,
            jigsaw: false,
            anti_knight: false,
            killer: false,
            thermometer: false,
            arrow: false,
        }
    }

    /// Returns canonical list of enabled variant names in fixed order.
    pub fn enabled_names(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        if self.classic {
            names.push("classic");
        }
        if self.diagonal {
            names.push("diagonal");
        }
        if self.jigsaw {
            names.push("jigsaw");
        }
        if self.anti_knight {
            names.push("anti_knight");
        }
        if self.killer {
            names.push("killer");
        }
        if self.thermometer {
            names.push("thermometer");
        }
        if self.arrow {
            names.push("arrow");
        }
        names
    }
}

/// Killer Sudoku cage constraint: cells sum to `target` with optional distinctness (default true).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KillerCage {
    pub id: String,
    pub cells: Vec<usize>,
    pub target: u32,
    #[serde(default = "default_true")]
    pub distinct: bool,
}

const fn default_true() -> bool {
    true
}

/// Thermometer constraint: ordered cells from bulb (`[0]`) to tip (`[k-1]`) strictly increasing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Thermometer {
    pub id: String,
    pub cells: Vec<usize>,
}

/// Arrow constraint: sum of `shaft_cells` equals the base-10 (or base-N) value formed by `bulb_cells`.
///
/// When `bulb_cells.len() == 1`, the bulb value is simply `grid[bulb_cells[0]]`.
/// When `bulb_cells.len() == 2`, the bulb forms a two-digit number in base 10 (`10 * d0 + d1` for `size <= 9`)
/// or base `size` (`size * d0 + d1` when `base_size_pill` is enabled).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArrowConstraint {
    pub id: String,
    pub bulb_cells: Vec<usize>,
    pub shaft_cells: Vec<usize>,
    #[serde(default)]
    pub base_size_pill: bool,
}

/// Provenance and license attribution for external or generated puzzles.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct PuzzleOrigin {
    pub source: String,
    pub license: Option<String>,
    pub seed: Option<u64>,
    pub symmetry: Option<SymmetryKind>,
    pub author: Option<String>,
}

/// Canonical puzzle specification consumed by the kernel, solver, tutor, and independent verifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleSpec {
    pub schema_version: String,
    pub id: Option<String>,
    pub dims: GridDims,
    pub variants: VariantSet,
    /// Flat row-major grid of length `dims.cell_count()`. Zero (`0`) means empty cell.
    pub givens: Vec<u16>,
    #[serde(default)]
    pub killer_cages: Vec<KillerCage>,
    #[serde(default)]
    pub thermometers: Vec<Thermometer>,
    #[serde(default)]
    pub arrows: Vec<ArrowConstraint>,
    #[serde(default)]
    pub allow_overlapping_cages: bool,
    #[serde(default)]
    pub profile: ProfileConfig,
    #[serde(default)]
    pub origin: Option<PuzzleOrigin>,
}

impl PuzzleSpec {
    /// Creates an empty classic puzzle specification for `dims`.
    pub fn new_classic(dims: GridDims) -> Self {
        let count = dims.cell_count();
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            id: None,
            dims,
            variants: VariantSet::classic_only(),
            givens: vec![0; count],
            killer_cages: Vec::new(),
            thermometers: Vec::new(),
            arrows: Vec::new(),
            allow_overlapping_cages: false,
            profile: ProfileConfig::default(),
            origin: None,
        }
    }

    /// Computes a deterministic SHA-256 hex digest over the normalized specification content.
    pub fn content_hash(&self) -> String {
        let mut normalized = self.clone();
        normalized.id = None;
        let bytes = serde_json::to_vec(&normalized).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex_encode(&hasher.finalize())
    }

    /// Ensures `id` is populated using the deterministic content hash if absent.
    pub fn ensure_id(&mut self) -> String {
        if let Some(ref existing) = self.id {
            if !existing.is_empty() {
                return existing.clone();
            }
        }
        let h = format!("gl-{}", &self.content_hash()[..16]);
        self.id = Some(h.clone());
        h
    }
}

/// Encodes a byte slice as lowercase hexadecimal.
pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
