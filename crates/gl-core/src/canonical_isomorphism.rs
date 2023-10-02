//! Canonical puzzle isomorphism, deduplication index, and band/stack signature matching.

use crate::canonical::canonical_puzzle_digest;
use crate::coords::RegionLayout;
use crate::spec::PuzzleSpec;
use std::collections::HashSet;

/// Signature summarizing a puzzle's structural and given fingerprint for fast deduplication.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IsomorphismKey {
    pub size: usize,
    pub given_count: usize,
    pub canonical_digest: String,
}

impl IsomorphismKey {
    /// Computes the canonical isomorphism key for `spec`.
    pub fn from_spec(spec: &PuzzleSpec) -> Self {
        let given_count = spec.givens.iter().filter(|&&v| v != 0).count();
        Self {
            size: spec.dims.size,
            given_count,
            canonical_digest: canonical_puzzle_digest(spec),
        }
    }
}

/// Deduplicating registry tracking seen canonical puzzle forms across generated corpora.
#[derive(Debug, Default)]
pub struct CanonicalDeduplicator {
    seen: HashSet<IsomorphismKey>,
    duplicates_rejected: usize,
}

impl CanonicalDeduplicator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `spec` into the registry, returning `true` if canonically novel.
    pub fn insert_if_novel(&mut self, spec: &PuzzleSpec) -> bool {
        let key = IsomorphismKey::from_spec(spec);
        if self.seen.insert(key) {
            true
        } else {
            self.duplicates_rejected += 1;
            false
        }
    }

    pub fn unique_count(&self) -> usize {
        self.seen.len()
    }

    pub fn duplicates_rejected(&self) -> usize {
        self.duplicates_rejected
    }
}

/// Computes a row-band and column-stack given-density signature for rectangular puzzles.
pub fn band_stack_given_profile(spec: &PuzzleSpec) -> Option<(Vec<usize>, Vec<usize>)> {
    let size = spec.dims.size;
    let (br, bc) = match spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => (block_rows, block_cols),
        _ => return None,
    };
    let bands = size / br;
    let stacks = size / bc;
    let mut band_counts = vec![0usize; bands];
    let mut stack_counts = vec![0usize; stacks];
    for r in 0..size {
        for c in 0..size {
            if spec.givens[r * size + c] != 0 {
                band_counts[r / br] += 1;
                stack_counts[c / bc] += 1;
            }
        }
    }
    band_counts.sort_unstable();
    stack_counts.sort_unstable();
    Some((band_counts, stack_counts))
}
