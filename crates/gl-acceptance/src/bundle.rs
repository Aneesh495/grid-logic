//! Common manifest and bundle integrity schemas shared between acceptance runner and verifier.

use gl_core::{hex_encode, PuzzleSpec, SolveStatus, TypedCertificate};
use gl_tutor::DeductionStep;
use gl_verifier::HoldoutCheckRecord;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactFileEntry {
    pub relative_path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateRollup {
    pub gate_id: String,
    pub attempted: usize,
    pub completed: usize,
    pub passed: usize,
    pub failed: usize,
    pub elapsed_ms: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleManifest {
    pub schema_version: String,
    pub run_id: String,
    pub seed: u64,
    pub os: String,
    pub arch: String,
    pub cpu_threads: usize,
    pub total_elapsed_ms: u64,
    pub gates: Vec<GateRollup>,
    pub files: Vec<ArtifactFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoldoutArtifactItem {
    pub id: String,
    pub title: String,
    pub attribution: String,
    pub spec: PuzzleSpec,
    pub status: SolveStatus,
    pub certificates: Vec<TypedCertificate>,
    pub check_record: HoldoutCheckRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoArtifactBundle {
    pub spec: PuzzleSpec,
    pub deductions: Vec<DeductionStep>,
    pub solve_status: SolveStatus,
    pub certificates: Vec<TypedCertificate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossCheckSummary {
    pub total_attempted: usize,
    pub total_completed: usize,
    pub agreed: usize,
    pub disagreed: usize,
    pub unresolved_or_cancelled: usize,
    pub elapsed_ms: u64,
    pub by_category: BTreeMap<String, usize>,
    /// Deep sample covers complete generator phases; these are observed counts.
    #[serde(default)]
    pub deep_by_category: BTreeMap<String, usize>,
    #[serde(default)]
    pub independent_agreement: usize,
    #[serde(default)]
    pub inconclusive_boards: usize,
    #[serde(default)]
    pub board_disagreements: usize,
    #[serde(default)]
    pub oracle_attempted: usize,
    #[serde(default)]
    pub oracle_conclusive: usize,
    #[serde(default)]
    pub oracle_inconclusive: usize,
    pub large_and_cancellation_checks: Vec<LargeCheckRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeCheckRecord {
    pub label: String,
    pub size: usize,
    pub status: SolveStatus,
    pub elapsed_ms: u64,
    pub nodes: u64,
}

pub fn sha256_file(path: &Path) -> Result<(String, u64), String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let len = bytes.len() as u64;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok((hex_encode(&hasher.finalize()), len))
}

pub fn build_file_entries(root: &Path, rel_paths: &[&str]) -> Result<Vec<ArtifactFileEntry>, String> {
    let mut out = Vec::with_capacity(rel_paths.len());
    for &rel in rel_paths {
        let full = root.join(rel);
        let (sha256, bytes) = sha256_file(&full)?;
        out.push(ArtifactFileEntry {
            relative_path: rel.to_string(),
            sha256,
            bytes,
        });
    }
    Ok(out)
}
