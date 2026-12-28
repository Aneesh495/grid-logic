//! Parallel deterministic corpus generation and verification across variants and grid sizes.

use crate::builder::{generate_puzzle, GenerateConfig, GeneratedPuzzle};
use crate::difficulty::DifficultyBand;
use gl_core::{hex_encode, ConnectivityPolicy, SymmetryKind, VariantSet, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

/// Weighted template defining a slice of a generated puzzle corpus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusSliceSpec {
    pub label: String,
    pub count: usize,
    pub block_rows: usize,
    pub block_cols: usize,
    pub variants: VariantSet,
    pub symmetry: SymmetryKind,
    pub target_given_ratio: Option<f32>,
}

/// Compact summary row written to the corpus manifest alongside the full JSONL dataset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusEntrySummary {
    pub index: usize,
    pub puzzle_id: String,
    pub seed: u64,
    pub slice: String,
    pub size: usize,
    pub variants: Vec<String>,
    pub difficulty_band: DifficultyBand,
    pub difficulty_score: u32,
    pub given_count: usize,
    pub uniqueness_cert_hash: String,
    pub puzzle_hash: String,
}

/// Top-level manifest describing a generated corpus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusManifest {
    pub schema_version: String,
    pub base_seed: u64,
    pub total_requested: usize,
    pub total_verified: usize,
    pub elapsed_ms: u64,
    pub dataset_sha256: String,
    pub by_slice: BTreeMap<String, usize>,
    pub by_difficulty: BTreeMap<String, usize>,
}

/// Default 5,000-puzzle corpus distribution spanning sizes 4x4..=25x25, extended 36x36, and all variants.
pub fn default_5000_corpus_plan() -> Vec<CorpusSliceSpec> {
    vec![
        CorpusSliceSpec {
            label: "classic_4x4".into(),
            count: 350,
            block_rows: 2,
            block_cols: 2,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "classic_6x6".into(),
            count: 500,
            block_rows: 2,
            block_cols: 3,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "classic_9x9".into(),
            count: 1400,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "diagonal_9x9".into(),
            count: 550,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet {
                classic: true,
                diagonal: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "jigsaw_6x6".into(),
            count: 450,
            block_rows: 2,
            block_cols: 3,
            variants: VariantSet {
                classic: false,
                jigsaw: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::None,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "anti_knight_9x9".into(),
            count: 450,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet {
                classic: true,
                anti_knight: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "killer_9x9".into(),
            count: 450,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet {
                classic: true,
                killer: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::None,
            target_given_ratio: Some(0.18),
        },
        CorpusSliceSpec {
            label: "thermometer_9x9".into(),
            count: 400,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet {
                classic: true,
                thermometer: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: None,
        },
        CorpusSliceSpec {
            label: "arrow_9x9".into(),
            count: 300,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet {
                classic: true,
                arrow: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::None,
            target_given_ratio: Some(0.28),
        },
        CorpusSliceSpec {
            label: "diagonal_killer_9x9".into(),
            count: 100,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet {
                classic: true,
                diagonal: true,
                killer: true,
                ..VariantSet::default()
            },
            symmetry: SymmetryKind::None,
            target_given_ratio: Some(0.22),
        },
        CorpusSliceSpec {
            label: "rect_12x12".into(),
            count: 35,
            block_rows: 3,
            block_cols: 4,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: Some(0.45),
        },
        CorpusSliceSpec {
            label: "hex_16x16".into(),
            count: 20,
            block_rows: 4,
            block_cols: 4,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: Some(0.55),
        },
        CorpusSliceSpec {
            label: "mega_25x25".into(),
            count: 8,
            block_rows: 5,
            block_cols: 5,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: Some(0.65),
        },
        CorpusSliceSpec {
            label: "extended_36x36".into(),
            count: 2,
            block_rows: 6,
            block_cols: 6,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_given_ratio: Some(0.75),
        },
    ]
}

/// Generates and verifies a complete seeded corpus, writing `corpus.jsonl` and `manifest.json` under `out_dir`.
pub fn generate_verified_corpus(
    base_seed: u64,
    slices: &[CorpusSliceSpec],
    out_dir: &Path,
) -> Result<CorpusManifest, String> {
    let started = Instant::now();
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let mut tasks: Vec<(usize, String, GenerateConfig)> = Vec::new();
    let mut global_idx = 0usize;
    for slice in slices {
        for _ in 0..slice.count {
            let seed = base_seed
                ^ (global_idx as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15);
            tasks.push((
                global_idx,
                slice.label.clone(),
                GenerateConfig {
                    seed,
                    block_rows: slice.block_rows,
                    block_cols: slice.block_cols,
                    variants: slice.variants,
                    symmetry: slice.symmetry,
                    target_difficulty: None,
                    connectivity: ConnectivityPolicy::Orthogonal4,
                    target_given_ratio: slice.target_given_ratio,
                    max_attempts: 1,
                },
            ));
            global_idx += 1;
        }
    }

    let total_requested = tasks.len();
    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(total_requested.max(1));

    let mut results: Vec<Option<(String, u64, GeneratedPuzzle)>> = vec![None; total_requested];
    let chunk_size = total_requested.div_ceil(worker_count);

    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (chunk_idx, chunk) in tasks.chunks(chunk_size).enumerate() {
            handles.push(s.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for (idx, slice_label, cfg) in chunk {
                    // Retry with incremented salt if rare variant carving fails on first seed
                    let mut out = None;
                    for salt in 0..8u64 {
                        let mut c = cfg.clone();
                        c.seed = cfg.seed.wrapping_add(salt.wrapping_mul(0x517cc1b727220a95));
                        if let Ok(gp) = generate_puzzle(&c) {
                            out = Some((*idx, slice_label.clone(), c.seed, gp));
                            break;
                        }
                    }
                    if let Some(item) = out {
                        local.push(item);
                    }
                }
                let _ = chunk_idx;
                local
            }));
        }
        for h in handles {
            if let Ok(items) = h.join() {
                for (idx, slice_label, seed, gp) in items {
                    results[idx] = Some((slice_label, seed, gp));
                }
            }
        }
    });

    let corpus_path = out_dir.join("corpus.jsonl");
    let file = File::create(&corpus_path).map_err(|e| e.to_string())?;
    let mut writer = BufWriter::new(file);
    let mut hasher = Sha256::new();

    let mut by_slice: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_difficulty: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_verified = 0usize;

    #[derive(Serialize)]
    struct JsonlRecord<'a> {
        record_version: u32,
        index: usize,
        slice: &'a str,
        seed: u64,
        spec: &'a gl_core::PuzzleSpec,
        solution: &'a [u16],
        uniqueness_cert_hash: &'a str,
        uniqueness_certificate: &'a gl_core::UniquenessCertificate,
        difficulty: &'a DifficultyBand,
        difficulty_score: u32,
        tutor_steps: usize,
    }

    for (idx, item_opt) in results.iter().enumerate() {
        let Some((slice_label, seed, gp)) = item_opt else {
            continue;
        };
        total_verified += 1;
        *by_slice.entry(slice_label.clone()).or_insert(0) += 1;
        *by_difficulty
            .entry(format!("{:?}", gp.difficulty.band))
            .or_insert(0) += 1;

        let rec = JsonlRecord {
            record_version: 2,
            index: idx,
            slice: slice_label,
            seed: *seed,
            spec: &gp.spec,
            solution: &gp.solution,
            uniqueness_cert_hash: &gp.uniqueness.cert_hash,
            uniqueness_certificate: &gp.uniqueness,
            difficulty: &gp.difficulty.band,
            difficulty_score: gp.difficulty.score,
            tutor_steps: gp.difficulty.tutor_steps,
        };
        let line = serde_json::to_string(&rec).map_err(|e| e.to_string())?;
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
        writeln!(writer, "{line}").map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())?;

    let dataset_sha256 = hex_encode(&hasher.finalize());
    let manifest = CorpusManifest {
        schema_version: SCHEMA_VERSION.to_string(),
        base_seed,
        total_requested,
        total_verified,
        elapsed_ms: started.elapsed().as_millis() as u64,
        dataset_sha256,
        by_slice,
        by_difficulty,
    };
    gl_core::write_atomic_json(&out_dir.join("manifest.json"), &manifest)
        .map_err(|e| e.to_string())?;

    Ok(manifest)
}
