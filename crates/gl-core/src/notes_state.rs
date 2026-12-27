//! Canonical pencil-mark notes, cell color markup, and auto-candidate computation.

use crate::bitset::CandidateSet;
use crate::rule_graph::RuleGraph;
use crate::spec::PuzzleSpec;
use serde::{Deserialize, Serialize};

/// Highlight color tag assigned by players or tutors to cells during analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellColorTag {
    None,
    Amber,
    Sky,
    Mint,
    Rose,
    Violet,
}

/// Complete interactive markup layer over a puzzle specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardMarkup {
    pub size: usize,
    pub values: Vec<u16>,
    pub corner_notes: Vec<Vec<u16>>,
    pub center_notes: Vec<Vec<u16>>,
    pub cell_colors: Vec<CellColorTag>,
}

impl BoardMarkup {
    /// Initializes an interactive markup board from `spec` without auto-filling notes.
    pub fn from_spec(spec: &PuzzleSpec) -> Self {
        let total = spec.dims.cell_count();
        Self {
            size: spec.dims.size,
            values: spec.givens.clone(),
            corner_notes: vec![Vec::new(); total],
            center_notes: vec![Vec::new(); total],
            cell_colors: vec![CellColorTag::None; total],
        }
    }

    /// Recomputes sound peer-filtered pencil marks into `center_notes` for all empty cells.
    pub fn autofill_center_notes(&mut self, spec: &PuzzleSpec) {
        let graph = RuleGraph::from_spec(spec);
        let size = graph.size;
        let full = CandidateSet::full(size);

        for cell in 0..graph.cell_count {
            if self.values[cell] != 0 {
                self.center_notes[cell].clear();
                continue;
            }
            let mut allowed = full.clone();
            for &peer in &graph.cell_membership[cell].all_inequality_peers {
                let pv = self.values[peer];
                if pv != 0 {
                    allowed.remove(pv);
                }
            }
            self.center_notes[cell] = allowed.to_vec();
        }
    }

    /// Toggles a candidate digit in an empty cell's center notes.
    pub fn toggle_center_note(&mut self, cell: usize, sym: u16) {
        if cell >= self.center_notes.len()
            || self.values.get(cell) != Some(&0)
            || sym == 0
            || sym as usize > self.size
        {
            return;
        }
        let notes = &mut self.center_notes[cell];
        if let Some(pos) = notes.iter().position(|&v| v == sym) {
            notes.remove(pos);
        } else {
            notes.push(sym);
            notes.sort_unstable();
        }
    }

    /// Toggles a candidate digit in an empty cell's corner notes.
    pub fn toggle_corner_note(&mut self, cell: usize, sym: u16) {
        if cell >= self.corner_notes.len()
            || self.values.get(cell) != Some(&0)
            || sym == 0
            || sym as usize > self.size
        {
            return;
        }
        let notes = &mut self.corner_notes[cell];
        if let Some(pos) = notes.iter().position(|&v| v == sym) {
            notes.remove(pos);
        } else {
            notes.push(sym);
            notes.sort_unstable();
        }
    }

    /// Places `sym` into `cell`, clearing conflicting peer notes when `prune_peers` is enabled.
    pub fn set_value(&mut self, spec: &PuzzleSpec, cell: usize, sym: u16, prune_peers: bool) {
        if cell >= self.values.len() || sym as usize > self.size {
            return;
        }
        if spec.givens[cell] != 0 {
            return;
        }
        self.values[cell] = sym;
        if sym != 0 {
            self.center_notes[cell].clear();
            self.corner_notes[cell].clear();
            if prune_peers {
                let graph = RuleGraph::from_spec(spec);
                for &peer in &graph.cell_membership[cell].all_inequality_peers {
                    self.center_notes[peer].retain(|&v| v != sym);
                    self.corner_notes[peer].retain(|&v| v != sym);
                }
            }
        }
    }

    /// Counts how many cells differ from the initial givens.
    pub fn user_entry_count(&self, spec: &PuzzleSpec) -> usize {
        self.values
            .iter()
            .zip(spec.givens.iter())
            .filter(|(&u, &g)| g == 0 && u != 0)
            .count()
    }
}
