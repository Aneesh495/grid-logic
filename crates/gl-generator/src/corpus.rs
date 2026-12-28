//! Parallel deterministic corpus generation and verification across variants and grid sizes.

use crate::builder::{generate_puzzle, GenerateConfig, GeneratedPuzzle};
use crate::difficulty::DifficultyBand;
use gl_core::canonical::structural_puzzle_digest;
use gl_core::{canonical_puzzle_digest, hex_encode, ConnectivityPolicy, PuzzleSpec, SymmetryKind, VariantSet, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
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

/// Counts distinguish exact proof provenance from mathematical puzzle identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiversityCounts {
    pub records: usize,
    pub distinct_literal: usize,
    pub distinct_d4_symbols: usize,
    pub distinct_proof_hashes: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpusDiversity {
    pub total: DiversityCounts,
    pub by_slice: BTreeMap<String, DiversityCounts>,
}

#[derive(Default)]
struct DiversitySet {
    records: usize,
    literal: HashSet<String>,
    orbit: HashSet<String>,
    proofs: HashSet<String>,
}
impl DiversitySet {
    fn insert(&mut self, literal: &str, orbit: &str, proof: &str) {
        self.records += 1;
        self.literal.insert(literal.to_owned());
        self.orbit.insert(orbit.to_owned());
        self.proofs.insert(proof.to_owned());
    }
    fn counts(&self) -> DiversityCounts {
        DiversityCounts { records: self.records, distinct_literal: self.literal.len(),
            distinct_d4_symbols: self.orbit.len(), distinct_proof_hashes: self.proofs.len() }
    }
}

/// Accumulate mathematically distinct values from actual retained records.
/// The D4 key permits symbol relabeling only for nonnumeric constraints.
#[derive(Default)]
pub struct DiversityAccumulator {
    total: DiversitySet,
    slices: BTreeMap<String, DiversitySet>,
}
impl DiversityAccumulator {
    pub fn observe(&mut self, slice: &str, spec: &PuzzleSpec, proof: &str) {
        let literal = structural_puzzle_digest(spec);
        let orbit = canonical_puzzle_digest(spec);
        self.total.insert(&literal, &orbit, proof);
        self.slices.entry(slice.to_owned()).or_default().insert(&literal, &orbit, proof);
    }
    pub fn report(&self) -> CorpusDiversity {
        CorpusDiversity { total: self.total.counts(),
            by_slice: self.slices.iter().map(|(name, set)| (name.clone(), set.counts())).collect() }
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diversity: Option<CorpusDiversity>,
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

/// Expanded production campaign. The first 5,015 requests and seed positions
/// remain unchanged; the additional classic 9x9 tranche targets at least 5,000
/// distinct D4/symbol classes based on the measured historical deficit.
pub const DIVERSE_FULL_MINIMUM: usize = 5_000;
pub fn diverse_full_corpus_plan() -> Vec<CorpusSliceSpec> {
    let mut plan = default_5000_corpus_plan();
    let mut extra = plan.iter().find(|slice| slice.label == "classic_9x9")
        .expect("classic 9x9 slice is part of the production plan").clone();
    extra.label = "classic_9x9_diversity".into();
    extra.count = 400;
    plan.push(extra);
    plan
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
    let mut diversity = DiversityAccumulator::default();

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
        diversity.observe(slice_label, &gp.spec, &gp.uniqueness.cert_hash);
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
        diversity: Some(diversity.report()),
    };
    gl_core::write_atomic_json(&out_dir.join("manifest.json"), &manifest)
        .map_err(|e| e.to_string())?;

    Ok(manifest)
}


#[cfg(test)]
mod diversity_tests {
    use super::*;
    use gl_core::{GridDims, PuzzleOrigin};

    #[test]
    fn historical_plan_is_preserved_and_expanded_profile_is_explicit() {
        let legacy = default_5000_corpus_plan();
        let diverse = diverse_full_corpus_plan();
        assert_eq!(legacy.iter().map(|s| s.count).sum::<usize>(), 5015);
        assert_eq!(diverse.iter().map(|s| s.count).sum::<usize>(), 5415);
        assert_eq!(serde_json::to_vec(&legacy).unwrap(),
            serde_json::to_vec(&diverse[..legacy.len()]).unwrap());
        assert_eq!(diverse.last().unwrap().label, "classic_9x9_diversity");
    }

    #[test]
    fn diversity_counts_do_not_confuse_proof_hashes_with_puzzles() {
        let mut spec = PuzzleSpec::new_classic(GridDims::rectangular(2, 2));
        spec.givens[0] = 1;
        spec.origin = Some(PuzzleOrigin { seed: Some(1), ..Default::default() });
        let mut renamed = spec.clone();
        renamed.origin.as_mut().unwrap().seed = Some(2);
        let mut stats = DiversityAccumulator::default();
        stats.observe("first", &spec, "proof-one");
        stats.observe("second", &renamed, "proof-two");
        let report = stats.report();
        assert_eq!(report.total.records, 2);
        assert_eq!(report.total.distinct_literal, 1);
        assert_eq!(report.total.distinct_d4_symbols, 1);
        assert_eq!(report.total.distinct_proof_hashes, 2);
        assert_eq!(report.by_slice["first"].records, 1);
        assert_eq!(report.by_slice["second"].records, 1);
    }
}
