//! Error types and structured validation diagnostics for Grid Logic.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Machine-readable validation and kernel error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationCode {
    InvalidDimensions,
    BlockProductMismatch,
    ProfileLimitExceeded,
    IllegalSymbol,
    DuplicateGivenInHouse,
    DuplicateGivenAntiKnight,
    JigsawRegionMismatch,
    JigsawRegionSizeInvalid,
    JigsawDisconnected,
    KillerEmptyCage,
    KillerDuplicateCell,
    KillerImpossibleSum,
    KillerGivenOverflow,
    KillerOverlappingCages,
    ThermometerTooShort,
    ThermometerExceedsAlphabet,
    ThermometerDuplicateCell,
    ThermometerMonotonicityViolation,
    ArrowEmptyBulb,
    ArrowEmptyShaft,
    ArrowInvalidBulbSize,
    ArrowOverlappingBulbShaft,
    ArrowImpossibleSum,
    IncompatibleVariantCombination,
    CoordinateOutOfBounds,
    MalformedSpecification,
}

/// A single structured diagnostic produced during static spec or rule validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationDiagnostic {
    pub code: ValidationCode,
    pub message: String,
    pub cell_indices: Vec<usize>,
    pub constraint_id: Option<String>,
}

impl ValidationDiagnostic {
    /// Creates a diagnostic without a specific constraint identifier.
    pub fn new(code: ValidationCode, message: impl Into<String>, cell_indices: Vec<usize>) -> Self {
        Self {
            code,
            message: message.into(),
            cell_indices,
            constraint_id: None,
        }
    }

    /// Attaches a constraint identifier (such as a cage, thermo, or house ID).
    pub fn with_constraint(mut self, id: impl Into<String>) -> Self {
        self.constraint_id = Some(id.into());
        self
    }
}

impl fmt::Display for ValidationDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(ref cid) = self.constraint_id {
            write!(f, "[{:?} @ {}] {}", self.code, cid, self.message)
        } else {
            write!(f, "[{:?}] {}", self.code, self.message)
        }
    }
}

/// Report returned by static puzzle and rule-graph validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub diagnostics: Vec<ValidationDiagnostic>,
    pub warnings: Vec<String>,
}

impl ValidationReport {
    /// Constructs a passing validation report with optional warnings.
    pub fn ok(warnings: Vec<String>) -> Self {
        Self {
            valid: true,
            diagnostics: Vec::new(),
            warnings,
        }
    }

    /// Constructs a failing validation report from non-empty diagnostics.
    pub fn failed(diagnostics: Vec<ValidationDiagnostic>, warnings: Vec<String>) -> Self {
        Self {
            valid: diagnostics.is_empty(),
            diagnostics,
            warnings,
        }
    }
}

/// Top-level error type for the `gl-core` crate.
#[derive(Debug)]
pub enum CoreError {
    Validation(ValidationReport),
    Codec(String),
    Io(std::io::Error),
    UnsupportedSchema(String),
    IntegrityMismatch { expected: String, actual: String },
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Validation(report) => {
                write!(f, "puzzle validation failed ({} error(s))", report.diagnostics.len())?;
                for d in &report.diagnostics {
                    write!(f, "; {d}")?;
                }
                Ok(())
            }
            CoreError::Codec(msg) => write!(f, "codec error: {msg}"),
            CoreError::Io(err) => write!(f, "io error: {err}"),
            CoreError::UnsupportedSchema(v) => write!(f, "unsupported schema version: {v}"),
            CoreError::IntegrityMismatch { expected, actual } => {
                write!(f, "integrity hash mismatch: expected {expected}, got {actual}")
            }
        }
    }
}

impl std::error::Error for CoreError {}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        CoreError::Io(value)
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(value: serde_json::Error) -> Self {
        CoreError::Codec(value.to_string())
    }
}

pub type CoreResult<T> = Result<T, CoreError>;
