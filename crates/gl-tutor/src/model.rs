//! Data model for replayable local human-reasoning propositions and tutor board state.

use gl_core::{CandidateSet, CellCoord, InequalityEdge, PuzzleSpec, RuleGraph};
use serde::{Deserialize, Serialize};

/// Broad difficulty tier of a human deduction technique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TechniqueTier {
    Basic,
    SubsetAndLocked,
    FishAndWings,
    Chains,
    VariantArithmetic,
    Bifurcation,
}

/// Specific named Sudoku reasoning technique detected by `gl-tutor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TechniqueKind {
    NakedSingle,
    HiddenSingle,
    PointingLocked,
    ClaimingLocked,
    NakedPair,
    NakedTriple,
    NakedQuad,
    HiddenPair,
    HiddenTriple,
    HiddenQuad,
    XWing,
    Swordfish,
    Jellyfish,
    XyWing,
    XyzWing,
    WWing,
    SimpleColoring,
    XChain,
    XyChain,
    KillerCombination,
    KillerInniesOuties,
    ThermometerBounds,
    ArrowBounds,
    AntiKnightLocked,
}

impl TechniqueKind {
    /// Returns the difficulty tier and calibrated score weight for this technique.
    pub const fn weight(self) -> (TechniqueTier, u32) {
        match self {
            Self::NakedSingle => (TechniqueTier::Basic, 1),
            Self::HiddenSingle => (TechniqueTier::Basic, 2),
            Self::ThermometerBounds => (TechniqueTier::VariantArithmetic, 4),
            Self::ArrowBounds => (TechniqueTier::VariantArithmetic, 6),
            Self::KillerCombination => (TechniqueTier::VariantArithmetic, 6),
            Self::PointingLocked => (TechniqueTier::SubsetAndLocked, 8),
            Self::ClaimingLocked => (TechniqueTier::SubsetAndLocked, 9),
            Self::AntiKnightLocked => (TechniqueTier::VariantArithmetic, 12),
            Self::NakedPair => (TechniqueTier::SubsetAndLocked, 14),
            Self::HiddenPair => (TechniqueTier::SubsetAndLocked, 18),
            Self::KillerInniesOuties => (TechniqueTier::VariantArithmetic, 20),
            Self::NakedTriple => (TechniqueTier::SubsetAndLocked, 24),
            Self::HiddenTriple => (TechniqueTier::SubsetAndLocked, 30),
            Self::XWing => (TechniqueTier::FishAndWings, 38),
            Self::NakedQuad => (TechniqueTier::SubsetAndLocked, 42),
            Self::HiddenQuad => (TechniqueTier::SubsetAndLocked, 48),
            Self::XyWing => (TechniqueTier::FishAndWings, 55),
            Self::WWing => (TechniqueTier::FishAndWings, 60),
            Self::XyzWing => (TechniqueTier::FishAndWings, 68),
            Self::Swordfish => (TechniqueTier::FishAndWings, 78),
            Self::SimpleColoring => (TechniqueTier::Chains, 85),
            Self::Jellyfish => (TechniqueTier::FishAndWings, 95),
            Self::XChain => (TechniqueTier::Chains, 110),
            Self::XyChain => (TechniqueTier::Chains, 130),
        }
    }

    /// Human-readable display label.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::NakedSingle => "Naked Single",
            Self::HiddenSingle => "Hidden Single",
            Self::PointingLocked => "Locked Candidates (Pointing)",
            Self::ClaimingLocked => "Locked Candidates (Claiming)",
            Self::NakedPair => "Naked Pair",
            Self::NakedTriple => "Naked Triple",
            Self::NakedQuad => "Naked Quad",
            Self::HiddenPair => "Hidden Pair",
            Self::HiddenTriple => "Hidden Triple",
            Self::HiddenQuad => "Hidden Quad",
            Self::XWing => "X-Wing",
            Self::Swordfish => "Swordfish",
            Self::Jellyfish => "Jellyfish",
            Self::XyWing => "XY-Wing",
            Self::XyzWing => "XYZ-Wing",
            Self::WWing => "W-Wing",
            Self::SimpleColoring => "Simple Coloring",
            Self::XChain => "X-Chain",
            Self::XyChain => "XY-Chain",
            Self::KillerCombination => "Killer Cage Combination Filter",
            Self::KillerInniesOuties => "Killer Innies / Outies Sum Difference",
            Self::ThermometerBounds => "Thermometer Monotonicity Bounds",
            Self::ArrowBounds => "Arrow Sum Bounds",
            Self::AntiKnightLocked => "Anti-Knight Locked Elimination",
        }
    }
}

/// Visual reasoning link between two cells for a specific candidate digit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InferenceLink {
    pub from_cell: usize,
    pub to_cell: usize,
    pub symbol: u16,
    pub strong: bool,
}

/// Candidate digit eliminated from a cell by a deduction step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateElimination {
    pub cell: usize,
    pub symbol: u16,
}

/// Value placed into a cell by a deduction step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellPlacement {
    pub cell: usize,
    pub symbol: u16,
}

/// Replayable local deduction proposition without peeking at any global solution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeductionStep {
    pub step_index: usize,
    pub technique: TechniqueKind,
    pub tier: TechniqueTier,
    pub weight: u32,
    pub placements: Vec<CellPlacement>,
    pub eliminations: Vec<CandidateElimination>,
    pub highlight_cells: Vec<usize>,
    pub highlight_houses: Vec<String>,
    pub links: Vec<InferenceLink>,
    pub explanation: String,
}

/// Outcome status of a human reasoning session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorStatus {
    Solved,
    ProgressMade,
    BifurcationRequired,
    Contradiction,
}

/// Explanation emitted when local human rules reach a fixpoint without completing the grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BifurcationAdvice {
    pub recommended_cell: usize,
    pub cell_label: String,
    pub candidates: Vec<u16>,
    pub reason: String,
}

/// Mutable candidate board state used exclusively by the human deduction tutor.
#[derive(Debug, Clone)]
pub struct TutorBoard {
    pub size: usize,
    pub cell_count: usize,
    pub grid: Vec<u16>,
    pub candidates: Vec<CandidateSet>,
}

impl TutorBoard {
    /// Initializes a tutor board from `spec` and `graph` by removing immediate peer candidates of givens.
    pub fn from_spec(spec: &PuzzleSpec, graph: &RuleGraph) -> Result<Self, String> {
        let size = graph.size;
        let cell_count = graph.cell_count;
        let mut grid = spec.givens.clone();
        let mut candidates = vec![CandidateSet::full(size); cell_count];

        for (c, &v) in grid.iter().enumerate() {
            if v != 0 {
                if v as usize > size {
                    return Err(format!("illegal given {v} at cell {c}"));
                }
                candidates[c] = CandidateSet::singleton(size, v);
            }
        }

        // Remove peer candidates of initial givens
        for c in 0..cell_count {
            let v = grid[c];
            if v != 0 {
                for &p in &graph.cell_membership[c].all_inequality_peers {
                    if grid[p] == v {
                        return Err(format!("contradictory givens at cells {c} and {p}"));
                    }
                    candidates[p].remove(v);
                    if candidates[p].is_empty() {
                        return Err(format!("cell {p} has no remaining candidates after given {v}@{c}"));
                    }
                }
            }
        }

        // Also enforce direct thermometer given neighbors if present
        for edge in &graph.inequality_edges {
            if let InequalityEdge::StrictLess { low, high } = *edge {
                if grid[low] != 0 && grid[high] != 0 && grid[low] >= grid[high] {
                    return Err("thermometer given contradiction".into());
                }
            }
        }

        let _ = &mut grid;
        Ok(Self {
            size,
            cell_count,
            grid,
            candidates,
        })
    }

    /// Returns `true` if all cells are assigned.
    pub fn is_solved(&self) -> bool {
        self.grid.iter().all(|&v| v != 0)
    }

    /// Returns `true` if any unassigned cell has zero remaining candidates.
    pub fn has_contradiction(&self) -> bool {
        (0..self.cell_count).any(|c| self.grid[c] == 0 && self.candidates[c].is_empty())
    }

    /// Checks whether two cells see each other via houses or anti-knight peers.
    #[inline]
    pub fn are_peers(&self, graph: &RuleGraph, a: usize, b: usize) -> bool {
        a != b && graph.cell_membership[a].all_inequality_peers.binary_search(&b).is_ok()
    }

    /// Formats a list of cell indices as `R{r}C{c}` labels.
    pub fn format_cells(&self, cells: &[usize]) -> String {
        cells
            .iter()
            .filter_map(|&c| CellCoord::from_index(c, self.size).map(|x| x.label_1based()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Formats a single cell as `R{r}C{c}`.
    pub fn format_cell(&self, cell: usize) -> String {
        CellCoord::from_index(cell, self.size)
            .map(|x| x.label_1based())
            .unwrap_or_else(|| format!("cell#{cell}"))
    }

    /// Applies a [`DeductionStep`] to the board state.
    pub fn apply_step(&mut self, graph: &RuleGraph, step: &DeductionStep) -> Result<(), String> {
        for p in &step.placements {
            if self.grid[p.cell] != 0 && self.grid[p.cell] != p.symbol {
                return Err(format!(
                    "cannot place {} at already assigned cell {}",
                    p.symbol, p.cell
                ));
            }
            if !self.candidates[p.cell].contains(p.symbol) {
                return Err(format!(
                    "symbol {} is not a candidate at cell {}",
                    p.symbol, p.cell
                ));
            }
            self.grid[p.cell] = p.symbol;
            self.candidates[p.cell] = CandidateSet::singleton(self.size, p.symbol);
            for &peer in &graph.cell_membership[p.cell].all_inequality_peers {
                if self.grid[peer] == p.symbol {
                    return Err(format!("placement conflicts with peer {peer}"));
                }
                self.candidates[peer].remove(p.symbol);
            }
        }

        for e in &step.eliminations {
            if self.grid[e.cell] == e.symbol {
                return Err(format!(
                    "cannot eliminate placed symbol {} at cell {}",
                    e.symbol, e.cell
                ));
            }
            self.candidates[e.cell].remove(e.symbol);
        }

        if self.has_contradiction() {
            return Err("board reached empty candidate domain".into());
        }
        Ok(())
    }
}
