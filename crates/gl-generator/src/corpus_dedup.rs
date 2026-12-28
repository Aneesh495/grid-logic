//! Canonical isomorphism deduplication and diversity auditing for generated corpora.

use crate::builder::{generate_puzzle, GenerateConfig, GeneratedPuzzle};
use gl_core::{canonical_puzzle_digest, PuzzleSpec};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Detailed report of canonical uniqueness and structural diversity across a puzzle batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpusDiversityReport {
    pub total_examined: usize,
    pub unique_canonical_specs: usize,
    pub duplicate_isomorphs_skipped: usize,
    pub avg_given_count_tenths: u32,
    pub min_given_count: usize,
    pub max_given_count: usize,
    pub difficulty_distribution: BTreeMap<String, usize>,
    pub variants_distribution: BTreeMap<String, usize>,
}

/// Incremental registry of structural D4/permitted-symbol canonical keys.
#[derive(Debug, Default)]
pub struct CorpusDedupIndex {
    strict_digests: HashSet<String>,
    accepted: usize,
    duplicates_rejected: usize,
}

impl CorpusDedupIndex {
    /// Constructs an empty deduplication index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if the puzzle is novel within its declared D4/symbol orbit.
    /// Does not claim classification over arbitrary band/stack permutations.
    pub fn insert_if_novel(&mut self, spec: &PuzzleSpec) -> bool {
        let strict = canonical_puzzle_digest(spec);
        if !self.strict_digests.insert(strict) {
            self.duplicates_rejected += 1;
            return false;
        }
        self.accepted += 1;
        true
    }

    /// Number of unique canonical specs admitted so far.
    pub fn accepted_count(&self) -> usize {
        self.accepted
    }

    /// Number of isomorphic duplicate candidates filtered out so far.
    pub fn duplicate_count(&self) -> usize {
        self.duplicates_rejected
    }
}

/// Generates a requested number of verified puzzles distinct under the declared D4/symbol key
/// using deterministic seed stepping until `count` unique items are collected or attempts hit cap.
pub fn generate_deduplicated_batch(
    config: &GenerateConfig,
    count: usize,
    max_attempts: usize,
    index: &mut CorpusDedupIndex,
) -> (Vec<GeneratedPuzzle>, CorpusDiversityReport) {
    let mut puzzles = Vec::with_capacity(count);
    let mut skipped = 0usize;
    let mut examined = 0usize;

    let mut diff_dist: BTreeMap<String, usize> = BTreeMap::new();
    let mut var_dist: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_givens = 0usize;
    let mut min_givens = usize::MAX;
    let mut max_givens = 0usize;

    for attempt in 0..max_attempts {
        if puzzles.len() >= count {
            break;
        }
        examined += 1;
        let mut cfg = config.clone();
        cfg.seed = config.seed.wrapping_add((attempt as u64).wrapping_mul(7919));

        if let Ok(gp) = generate_puzzle(&cfg) {
            if !index.insert_if_novel(&gp.spec) {
                skipped += 1;
                continue;
            }
            let g_cnt = gp.spec.givens.iter().filter(|&&v| v > 0).count();
            total_givens += g_cnt;
            min_givens = min_givens.min(g_cnt);
            max_givens = max_givens.max(g_cnt);

            let band_key = format!("{:?}", gp.difficulty.band);
            *diff_dist.entry(band_key).or_insert(0) += 1;
            for name in gp.spec.variants.enabled_names() {
                *var_dist.entry(name.to_string()).or_insert(0) += 1;
            }
            puzzles.push(gp);
        }
    }

    let n = puzzles.len();
    let report = CorpusDiversityReport {
        total_examined: examined,
        unique_canonical_specs: n,
        duplicate_isomorphs_skipped: skipped,
        avg_given_count_tenths: if n == 0 { 0 } else { ((total_givens * 10) / n) as u32 },
        min_given_count: if n == 0 { 0 } else { min_givens },
        max_given_count: max_givens,
        difficulty_distribution: diff_dist,
        variants_distribution: var_dist,
    };

    (puzzles, report)
}

/// Computes band balance stats on an existing list of generated puzzles without mutating them.
pub fn audit_batch_diversity(puzzles: &[GeneratedPuzzle]) -> CorpusDiversityReport {
    let mut idx = CorpusDedupIndex::new();
    let mut unique = 0usize;
    let mut dupes = 0usize;
    let mut diff_dist: BTreeMap<String, usize> = BTreeMap::new();
    let mut var_dist: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_givens = 0usize;
    let mut min_givens = usize::MAX;
    let mut max_givens = 0usize;

    for gp in puzzles {
        if idx.insert_if_novel(&gp.spec) {
            unique += 1;
        } else {
            dupes += 1;
        }
        let g_cnt = gp.spec.givens.iter().filter(|&&v| v > 0).count();
        total_givens += g_cnt;
        min_givens = min_givens.min(g_cnt);
        max_givens = max_givens.max(g_cnt);

        let band_label = format!("{:?}", gp.difficulty.band);
        *diff_dist.entry(band_label).or_insert(0) += 1;
        for name in gp.spec.variants.enabled_names() {
            *var_dist.entry(name.to_string()).or_insert(0) += 1;
        }
    }

    let n = puzzles.len();
    CorpusDiversityReport {
        total_examined: n,
        unique_canonical_specs: unique,
        duplicate_isomorphs_skipped: dupes,
        avg_given_count_tenths: if n == 0 { 0 } else { ((total_givens * 10) / n) as u32 },
        min_given_count: if n == 0 { 0 } else { min_givens },
        max_given_count: max_givens,
        difficulty_distribution: diff_dist,
        variants_distribution: var_dist,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gl_core::{apply_d4_transform, D4Transform, SymmetryKind, VariantSet};

    #[test]
    fn generator_registry_does_not_treat_provenance_as_a_new_puzzle() {
        let cfg = GenerateConfig { seed: 73, block_rows: 2, block_cols: 2, ..Default::default() };
        let first = generate_puzzle(&cfg).unwrap().spec;
        let mut second = first.clone();
        second.origin.as_mut().unwrap().seed = Some(9876);
        let mut registry = CorpusDedupIndex::new();
        assert_ne!(first.content_hash(), second.content_hash());
        assert!(registry.insert_if_novel(&first));
        assert!(!registry.insert_if_novel(&second));
        assert_eq!(registry.accepted_count(), 1);
    }

    #[test]
    fn dedup_index_detects_dihedral_isomorphs_and_audits_batch() {
        let cfg = GenerateConfig {
            seed: 42,
            block_rows: 2,
            block_cols: 2,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            ..Default::default()
        };
        let mut idx = CorpusDedupIndex::new();
        let (batch, rep) = generate_deduplicated_batch(&cfg, 3, 25, &mut idx);
        assert_eq!(batch.len(), 3);
        assert_eq!(rep.unique_canonical_specs, 3);

        // Rotating an already-inserted puzzle by 90 degrees must be rejected as an isomorph
        let rotated = apply_d4_transform(&batch[0].spec, D4Transform::Rotate90);
        assert!(!idx.insert_if_novel(&rotated));
        assert!(idx.duplicate_count() >= 1);

        let audit = audit_batch_diversity(&batch);
        assert_eq!(audit.unique_canonical_specs, 3);
    }
}
