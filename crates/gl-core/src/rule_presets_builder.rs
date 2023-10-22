//! Ergonomic fluent builder API for constructing and validating multi-variant puzzles.

use crate::coords::{ConnectivityPolicy, GridDims, ProfileConfig, RegionLayout};
use crate::error::{CoreError, CoreResult};
use crate::human_notation::parse_cell_coord;
use crate::spec::{ArrowConstraint, KillerCage, PuzzleOrigin, PuzzleSpec, Thermometer};
use crate::validator::validate_puzzle_spec;

/// Fluent builder for constructing validated [`PuzzleSpec`] objects in Rust code and tests.
pub struct PuzzleBuilder {
    spec: PuzzleSpec,
}

impl PuzzleBuilder {
    /// Starts a rectangular Sudoku puzzle with `block_rows x block_cols` blocks.
    pub fn rectangular(block_rows: usize, block_cols: usize) -> Self {
        let dims = GridDims::rectangular(block_rows, block_cols);
        let mut spec = PuzzleSpec::new_classic(dims);
        if spec.dims.size > 25 {
            spec.profile = ProfileConfig::extended();
        }
        Self { spec }
    }

    /// Starts a Jigsaw Sudoku puzzle of side `size` with explicit region assignments and connectivity.
    pub fn jigsaw(size: usize, regions: Vec<u16>, connectivity: ConnectivityPolicy) -> Self {
        let dims = GridDims {
            size,
            layout: RegionLayout::jigsaw(regions, connectivity),
        };
        let mut spec = PuzzleSpec::new_classic(dims);
        spec.variants.classic = false;
        spec.variants.jigsaw = true;
        if size > 25 {
            spec.profile = ProfileConfig::extended();
        }
        Self { spec }
    }

    /// Enables Diagonal (Sudoku X) constraint.
    pub fn with_diagonal(mut self) -> Self {
        self.spec.variants.diagonal = true;
        self
    }

    /// Enables Anti-Knight move inequality constraint.
    pub fn with_anti_knight(mut self) -> Self {
        self.spec.variants.anti_knight = true;
        self
    }

    /// Sets a given symbol at `(row, col)` (0-based coordinates).
    pub fn given_rc(mut self, row: usize, col: usize, value: u16) -> Self {
        let size = self.spec.dims.size;
        if row < size && col < size {
            self.spec.givens[row * size + col] = value;
        }
        self
    }

    /// Sets a given symbol using human coordinate notation (`"R1C1"` or `"A1"`).
    pub fn given_coord(mut self, coord: &str, value: u16) -> Self {
        let size = self.spec.dims.size;
        if let Some(idx) = parse_cell_coord(coord, size) {
            self.spec.givens[idx] = value;
        }
        self
    }

    /// Adds a Killer Cage over `(row, col)` cells.
    pub fn killer_cage(mut self, id: impl Into<String>, target: u32, coords: &[(usize, usize)]) -> Self {
        let size = self.spec.dims.size;
        self.spec.variants.killer = true;
        let cells = coords
            .iter()
            .filter_map(|&(r, c)| (r < size && c < size).then_some(r * size + c))
            .collect();
        self.spec.killer_cages.push(KillerCage {
            id: id.into(),
            cells,
            target,
            distinct: true,
        });
        self
    }

    /// Adds a strictly increasing Thermometer from bulb to tip.
    pub fn thermometer(mut self, id: impl Into<String>, coords: &[(usize, usize)]) -> Self {
        let size = self.spec.dims.size;
        self.spec.variants.thermometer = true;
        let cells = coords
            .iter()
            .filter_map(|&(r, c)| (r < size && c < size).then_some(r * size + c))
            .collect();
        self.spec.thermometers.push(Thermometer {
            id: id.into(),
            cells,
        });
        self
    }

    /// Adds an Arrow constraint (`bulb` cells sum-matched by `shaft` cells).
    pub fn arrow(
        mut self,
        id: impl Into<String>,
        bulb: &[(usize, usize)],
        shaft: &[(usize, usize)],
    ) -> Self {
        let size = self.spec.dims.size;
        self.spec.variants.arrow = true;
        let bulb_cells = bulb
            .iter()
            .filter_map(|&(r, c)| (r < size && c < size).then_some(r * size + c))
            .collect();
        let shaft_cells = shaft
            .iter()
            .filter_map(|&(r, c)| (r < size && c < size).then_some(r * size + c))
            .collect();
        self.spec.arrows.push(ArrowConstraint {
            id: id.into(),
            bulb_cells,
            shaft_cells,
            base_size_pill: false,
        });
        self
    }

    /// Attaches provenance attribution metadata.
    pub fn origin(mut self, source: impl Into<String>, license: Option<String>) -> Self {
        self.spec.origin = Some(PuzzleOrigin {
            source: source.into(),
            license,
            seed: None,
            symmetry: None,
            author: None,
        });
        self
    }

    /// Validates and seals the built [`PuzzleSpec`].
    pub fn build(mut self) -> CoreResult<PuzzleSpec> {
        self.spec.ensure_id();
        let rep = validate_puzzle_spec(&self.spec);
        if rep.valid {
            Ok(self.spec)
        } else {
            Err(CoreError::Validation(rep))
        }
    }
}
