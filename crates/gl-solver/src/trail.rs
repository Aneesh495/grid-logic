//! Reversible trail-based domain state for backtracking search and propagation.

use gl_core::{hex_encode, CandidateSet, RuleGraph};
use sha2::{Digest, Sha256};

/// Single entry on the undo trail recording the prior domain and assignment of a cell.
#[derive(Debug, Clone)]
struct TrailEntry {
    cell: usize,
    old_domain: CandidateSet,
    old_assigned: u16,
}

/// Mutable search state with O(1) level push and reversible rollback.
#[derive(Debug, Clone)]
pub struct TrailState {
    pub size: usize,
    pub cell_count: usize,
    pub domains: Vec<CandidateSet>,
    pub assigned: Vec<u16>,
    pub unassigned_count: usize,
    trail: Vec<TrailEntry>,
    level_marks: Vec<usize>,
    pub newly_assigned: Vec<usize>,
    pub newly_narrowed: Vec<usize>,
}

impl TrailState {
    /// Initializes all cells to full `1..=size` domains without applying givens yet.
    pub fn new(size: usize) -> Self {
        let cell_count = size * size;
        let full = CandidateSet::full(size);
        Self {
            size,
            cell_count,
            domains: vec![full; cell_count],
            assigned: vec![0; cell_count],
            unassigned_count: cell_count,
            trail: Vec::with_capacity(cell_count * 2),
            level_marks: Vec::with_capacity(cell_count),
            newly_assigned: Vec::with_capacity(cell_count),
            newly_narrowed: Vec::with_capacity(cell_count),
        }
    }

    /// Initializes from a [`RuleGraph`] and initial `givens`. Returns `Err(cell)` on contradiction.
    pub fn from_givens(graph: &RuleGraph, givens: &[u16]) -> Result<Self, usize> {
        let mut st = Self::new(graph.size);
        for (idx, &v) in givens.iter().enumerate().take(st.cell_count) {
            if v != 0 {
                if !st.assign(idx, v) {
                    return Err(idx);
                }
            }
        }
        Ok(st)
    }

    /// Starts a new reversible decision level.
    #[inline]
    pub fn push_level(&mut self) {
        self.level_marks.push(self.trail.len());
    }

    /// Current decision nesting depth.
    #[inline]
    pub fn depth(&self) -> u32 {
        self.level_marks.len() as u32
    }

    /// Rolls back all domain and assignment mutations back to the latest pushed level.
    pub fn rollback(&mut self) {
        let Some(mark) = self.level_marks.pop() else {
            return;
        };
        while self.trail.len() > mark {
            let entry = self.trail.pop().expect("len > mark");
            if self.assigned[entry.cell] != 0 && entry.old_assigned == 0 {
                self.unassigned_count += 1;
            } else if self.assigned[entry.cell] == 0 && entry.old_assigned != 0 {
                self.unassigned_count = self.unassigned_count.saturating_sub(1);
            }
            self.domains[entry.cell] = entry.old_domain;
            self.assigned[entry.cell] = entry.old_assigned;
        }
        self.newly_assigned.clear();
        self.newly_narrowed.clear();
    }

    /// Assigns `val` to `cell`. Returns `false` if `val` is not in `domains[cell]` or conflicts.
    pub fn assign(&mut self, cell: usize, val: u16) -> bool {
        if val == 0 || val as usize > self.size || cell >= self.cell_count {
            return false;
        }
        if !self.domains[cell].contains(val) {
            return false;
        }
        let curr = self.assigned[cell];
        if curr == val {
            return true;
        }
        if curr != 0 {
            return false;
        }
        let old_domain = self.domains[cell].clone();
        self.trail.push(TrailEntry {
            cell,
            old_domain,
            old_assigned: 0,
        });
        self.domains[cell] = CandidateSet::singleton(self.size, val);
        self.assigned[cell] = val;
        self.unassigned_count -= 1;
        self.newly_assigned.push(cell);
        self.newly_narrowed.push(cell);
        true
    }

    /// Removes `val` from `domains[cell]`. Returns `Ok(changed)` or `Err(())` if domain becomes empty.
    pub fn eliminate(&mut self, cell: usize, val: u16) -> Result<bool, ()> {
        if !self.domains[cell].contains(val) {
            return Ok(false);
        }
        if self.assigned[cell] == val || self.domains[cell].len() <= 1 {
            return Err(());
        }
        let old_domain = self.domains[cell].clone();
        let old_assigned = self.assigned[cell];
        self.trail.push(TrailEntry {
            cell,
            old_domain,
            old_assigned,
        });
        self.domains[cell].remove(val);
        self.newly_narrowed.push(cell);
        if self.domains[cell].is_empty() {
            return Err(());
        }
        Ok(true)
    }

    /// Restricts `domains[cell]` to be a subset of `allowed`. Returns `Ok(changed)` or `Err(())`.
    pub fn restrict_to(&mut self, cell: usize, allowed: &CandidateSet) -> Result<bool, ()> {
        if self.domains[cell].is_subset_of(allowed) {
            return Ok(false);
        }
        let old_domain = self.domains[cell].clone();
        let old_assigned = self.assigned[cell];
        let mut next = old_domain.clone();
        next.intersect_with(allowed);
        if next.is_empty() {
            return Err(());
        }
        self.trail.push(TrailEntry {
            cell,
            old_domain,
            old_assigned,
        });
        self.domains[cell] = next;
        self.newly_narrowed.push(cell);
        Ok(true)
    }

    /// Computes a short deterministic SHA-256 digest of the current state for proof checkpoints.
    pub fn state_digest(&self) -> String {
        let mut hasher = Sha256::new();
        for &v in &self.assigned {
            hasher.update(v.to_le_bytes());
        }
        for d in &self.domains {
            hasher.update(d.raw_u64().to_le_bytes());
        }
        let full = hex_encode(&hasher.finalize());
        full[..16].to_string()
    }

    /// Estimated heap footprint in bytes for budget enforcement.
    pub fn estimated_bytes(&self) -> usize {
        self.domains.len() * 32 + self.trail.capacity() * 40 + self.level_marks.capacity() * 8
    }
}
