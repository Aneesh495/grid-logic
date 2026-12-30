//! Canonical coordinate contract, grid layouts, connectivity policies, and symmetry maps.

use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

/// Maximum grid side length in the standard supported profile.
pub const STANDARD_MAX_SIZE: usize = 25;

/// Maximum grid side length in the extended high-size profile.
pub const EXTENDED_MAX_SIZE: usize = 64;

/// Configurable execution profile limiting supported grid dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub name: ProfileTier,
    pub max_size: usize,
    pub allow_arbitrary_rectangular: bool,
    pub allow_higher_size_arithmetic_bounds_only: bool,
}

/// Named profile tiers documented in the specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileTier {
    Standard25,
    Extended64,
    Custom,
}

impl Default for ProfileConfig {
    fn default() -> Self {
        Self::standard()
    }
}

impl ProfileConfig {
    /// Standard profile covering all rectangular and irregular grids up to 25x25.
    pub const fn standard() -> Self {
        Self {
            name: ProfileTier::Standard25,
            max_size: STANDARD_MAX_SIZE,
            allow_arbitrary_rectangular: true,
            allow_higher_size_arithmetic_bounds_only: false,
        }
    }

    /// Extended profile supporting larger grids up to 64x64 with bounded arithmetic rules.
    pub const fn extended() -> Self {
        Self {
            name: ProfileTier::Extended64,
            max_size: EXTENDED_MAX_SIZE,
            allow_arbitrary_rectangular: true,
            allow_higher_size_arithmetic_bounds_only: true,
        }
    }

    /// Custom profile bounded by a caller-specified maximum size (clamped at 256).
    pub fn custom(max_size: usize) -> Self {
        Self {
            name: ProfileTier::Custom,
            max_size: max_size.clamp(2, 256),
            allow_arbitrary_rectangular: true,
            allow_higher_size_arithmetic_bounds_only: max_size > STANDARD_MAX_SIZE,
        }
    }
}

/// Zero-based `(row, col)` cell coordinate in row-major order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CellCoord {
    pub row: u16,
    pub col: u16,
}

impl CellCoord {
    /// Creates a new coordinate.
    pub const fn new(row: u16, col: u16) -> Self {
        Self { row, col }
    }

    /// Converts `(row, col)` to a flat row-major index for a square grid of side `size`.
    #[inline]
    pub const fn to_index(self, size: usize) -> Option<usize> {
        let r = self.row as usize;
        let c = self.col as usize;
        if r < size && c < size {
            match r.checked_mul(size) {
                Some(base) => base.checked_add(c),
                None => None,
            }
        } else {
            None
        }
    }

    /// Converts a flat row-major index into `(row, col)`.
    #[inline]
    pub const fn from_index(index: usize, size: usize) -> Option<Self> {
        if size == 0 {
            return None;
        }
        let row = index / size;
        let col = index % size;
        if row >= size || row > u16::MAX as usize || col > u16::MAX as usize {
            None
        } else {
            Some(Self { row: row as u16, col: col as u16 })
        }
    }

    /// Formats the coordinate in human-readable 1-based notation `R{r}C{c}`.
    pub fn label_1based(self) -> String {
        format!("R{}C{}", u32::from(self.row) + 1, u32::from(self.col) + 1)
    }
}

/// Explicit connectivity policy required for irregular (jigsaw) regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConnectivityPolicy {
    /// Each region must form a single 4-connected (orthogonal) component.
    #[default]
    Orthogonal4,
    /// Each region must form a single 8-connected (orthogonal or diagonal) component.
    Diagonal8,
    /// Disconnected regions are explicitly permitted.
    Unconstrained,
}

/// Grid region layout producing a square `size x size` symbol grid.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RegionLayout {
    /// Standard or rectangular blocks where `block_rows * block_cols == size`.
    Rectangular { block_rows: usize, block_cols: usize },
    /// Arbitrary partition into `size` regions of `size` cells each.
    Jigsaw {
        regions: Vec<u16>,
        #[serde(default)]
        connectivity: ConnectivityPolicy,
    },
}

impl RegionLayout {
    /// Constructs a rectangular block layout (e.g. `(3, 3)` for 9x9 or `(2, 3)` for 6x6).
    pub const fn rectangular(block_rows: usize, block_cols: usize) -> Self {
        Self::Rectangular {
            block_rows,
            block_cols,
        }
    }

    /// Constructs a jigsaw layout with an explicit connectivity policy.
    pub fn jigsaw(regions: Vec<u16>, connectivity: ConnectivityPolicy) -> Self {
        Self::Jigsaw {
            regions,
            connectivity,
        }
    }
}

/// Square grid dimensions and region partition descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GridDims {
    pub size: usize,
    pub layout: RegionLayout,
}

impl GridDims {
    /// Creates standard rectangular dimensions (`block_rows * block_cols` square grid).
    pub const fn rectangular(block_rows: usize, block_cols: usize) -> Self {
        Self {
            size: block_rows * block_cols,
            layout: RegionLayout::Rectangular {
                block_rows,
                block_cols,
            },
        }
    }

    /// Creates classic 9x9 dimensions.
    pub const fn classic_9x9() -> Self {
        Self::rectangular(3, 3)
    }

    /// Total number of cells in the square grid (`size * size`).
    #[inline]
    pub const fn cell_count(&self) -> usize {
        self.size * self.size
    }

    /// Returns the region index `0..size` for cell `(row, col)`, or `None` if out of bounds.
    pub fn region_of(&self, row: usize, col: usize) -> Option<usize> {
        if row >= self.size || col >= self.size {
            return None;
        }
        match &self.layout {
            RegionLayout::Rectangular {
                block_rows,
                block_cols,
            } => {
                if *block_rows == 0 || *block_cols == 0 || block_rows * block_cols != self.size {
                    return None;
                }
                let br = row / *block_rows;
                let bc = col / *block_cols;
                let blocks_per_row = self.size / *block_cols;
                Some(br * blocks_per_row + bc)
            }
            RegionLayout::Jigsaw { regions, .. } => {
                let idx = row * self.size + col;
                regions.get(idx).map(|&r| r as usize)
            }
        }
    }

    /// Returns all knight-move neighbors (`(±1, ±2)` or `(±2, ±1)`) inside the grid.
    pub fn knight_neighbors(&self, idx: usize) -> Vec<usize> {
        let Some(coord) = CellCoord::from_index(idx, self.size) else {
            return Vec::new();
        };
        let r = coord.row as isize;
        let c = coord.col as isize;
        let s = self.size as isize;
        const DELTAS: [(isize, isize); 8] = [
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ];
        let mut out = Vec::with_capacity(8);
        for (dr, dc) in DELTAS {
            let nr = r + dr;
            let nc = c + dc;
            if nr >= 0 && nr < s && nc >= 0 && nc < s {
                out.push((nr as usize) * self.size + (nc as usize));
            }
        }
        out
    }

    /// Returns 4-orthogonal or 8-connected neighbors for connectivity checks.
    pub fn adjacent_cells(&self, idx: usize, diagonal: bool) -> Vec<usize> {
        let Some(coord) = CellCoord::from_index(idx, self.size) else {
            return Vec::new();
        };
        let r = coord.row as isize;
        let c = coord.col as isize;
        let s = self.size as isize;
        let mut out = Vec::with_capacity(if diagonal { 8 } else { 4 });
        for dr in -1isize..=1 {
            for dc in -1isize..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                if !diagonal && dr.abs() + dc.abs() != 1 {
                    continue;
                }
                let nr = r + dr;
                let nc = c + dc;
                if nr >= 0 && nr < s && nc >= 0 && nc < s {
                    out.push((nr as usize) * self.size + (nc as usize));
                }
            }
        }
        out
    }
}

// For large jigsaw grids, one region usually contains N cells in an
// N*N board. Avoid initializing two board-sized membership vectors for
// each small region. Dense inputs retain the existing contiguous path.
fn use_sparse_membership(total: usize, members: usize) -> bool {
    total >= 4096 && members <= total / 64
}

fn sparse_region_connected(dims: &GridDims, cells: &[usize], policy: ConnectivityPolicy) -> bool {
    let total = dims.cell_count();
    let mut remaining = HashSet::with_capacity(cells.len());
    for &cell in cells {
        if cell >= total || !remaining.insert(cell) {
            return false;
        }
    }
    if policy == ConnectivityPolicy::Unconstrained || cells.len() <= 1 {
        return true;
    }
    let diagonal = policy == ConnectivityPolicy::Diagonal8;
    let mut queue = VecDeque::from([cells[0]]);
    remaining.remove(&cells[0]);
    while let Some(current) = queue.pop_front() {
        for next in dims.adjacent_cells(current, diagonal) {
            // Removing on enqueue is both membership and visited tracking.
            if remaining.remove(&next) {
                queue.push_back(next);
            }
        }
    }
    remaining.is_empty()
}

/// Checks whether a list of cell indices forms a single connected component under `policy`.
pub fn is_region_connected(dims: &GridDims, cells: &[usize], policy: ConnectivityPolicy) -> bool {
    let diagonal = policy == ConnectivityPolicy::Diagonal8;
    let total = dims.cell_count();
    if use_sparse_membership(total, cells.len()) {
        return sparse_region_connected(dims, cells, policy);
    }
    let mut membership = vec![false; total];
    for &c in cells {
        if c >= total || membership[c] {
            return false;
        }
        membership[c] = true;
    }
    // Even unconstrained regions must contain distinct, in-bounds cells.
    // Preserve the existing vacuous connectivity of an empty region.
    if policy == ConnectivityPolicy::Unconstrained || cells.len() <= 1 {
        return true;
    }
    let mut visited = vec![false; total];
    let mut queue = VecDeque::new();
    visited[cells[0]] = true;
    queue.push_back(cells[0]);
    let mut count = 0usize;
    while let Some(curr) = queue.pop_front() {
        count += 1;
        for next in dims.adjacent_cells(curr, diagonal) {
            if membership[next] && !visited[next] {
                visited[next] = true;
                queue.push_back(next);
            }
        }
    }
    count == cells.len()
}

/// Geometric symmetry modes supported by the generator and canonicalizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SymmetryKind {
    #[default]
    None,
    Rotational180,
    Rotational90,
    MirrorHorizontal,
    MirrorVertical,
    DiagonalMain,
    AntiDiagonal,
}

impl SymmetryKind {
    /// Returns the symmetry orbit of `idx` on a square `size x size` grid (deduplicated, sorted).
    pub fn orbit(self, idx: usize, size: usize) -> Vec<usize> {
        let Some(CellCoord { row, col }) = CellCoord::from_index(idx, size) else {
            return Vec::new();
        };
        let r = row as usize;
        let c = col as usize;
        let n = size - 1;
        let mut pts = match self {
            SymmetryKind::None => vec![(r, c)],
            SymmetryKind::Rotational180 => vec![(r, c), (n - r, n - c)],
            SymmetryKind::Rotational90 => {
                vec![(r, c), (c, n - r), (n - r, n - c), (n - c, r)]
            }
            SymmetryKind::MirrorHorizontal => vec![(r, c), (n - r, c)],
            SymmetryKind::MirrorVertical => vec![(r, c), (r, n - c)],
            SymmetryKind::DiagonalMain => vec![(r, c), (c, r)],
            SymmetryKind::AntiDiagonal => vec![(r, c), (n - c, n - r)],
        };
        let mut indices: Vec<usize> = pts.drain(..).map(|(rr, cc)| rr * size + cc).collect();
        indices.sort_unstable();
        indices.dedup();
        indices
    }
}

/// Dihedral D4 transformations of a square grid (`0..8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum D4Transform {
    Identity,
    Rotate90,
    Rotate180,
    Rotate270,
    FlipHorizontal,
    FlipVertical,
    FlipMainDiagonal,
    FlipAntiDiagonal,
}

impl D4Transform {
    pub const ALL: [D4Transform; 8] = [
        D4Transform::Identity,
        D4Transform::Rotate90,
        D4Transform::Rotate180,
        D4Transform::Rotate270,
        D4Transform::FlipHorizontal,
        D4Transform::FlipVertical,
        D4Transform::FlipMainDiagonal,
        D4Transform::FlipAntiDiagonal,
    ];

    /// Maps `(row, col)` under this dihedral transformation.
    #[inline]
    pub const fn map_coord(self, row: usize, col: usize, size: usize) -> (usize, usize) {
        let n = size - 1;
        match self {
            D4Transform::Identity => (row, col),
            D4Transform::Rotate90 => (col, n - row),
            D4Transform::Rotate180 => (n - row, n - col),
            D4Transform::Rotate270 => (n - col, row),
            D4Transform::FlipHorizontal => (n - row, col),
            D4Transform::FlipVertical => (row, n - col),
            D4Transform::FlipMainDiagonal => (col, row),
            D4Transform::FlipAntiDiagonal => (n - col, n - row),
        }
    }

    /// Maps a flat cell index under this dihedral transformation.
    #[inline]
    pub const fn map_index(self, idx: usize, size: usize) -> usize {
        let (r, c) = self.map_coord(idx / size, idx % size, size);
        r * size + c
    }
}


#[cfg(test)]
mod region_membership_tests {
    use super::*;

    #[test]
    fn all_connectivity_policies_validate_region_membership() {
        let dims = GridDims::rectangular(1, 3);
        for policy in [
            ConnectivityPolicy::Orthogonal4,
            ConnectivityPolicy::Diagonal8,
            ConnectivityPolicy::Unconstrained,
        ] {
            assert!(is_region_connected(&dims, &[], policy));
            assert!(is_region_connected(&dims, &[8], policy));
            assert!(!is_region_connected(&dims, &[9], policy));
            assert!(!is_region_connected(&dims, &[0, 0], policy));
            assert!(!is_region_connected(&dims, &[0, 9], policy));
        }
        assert!(is_region_connected(&dims, &[0, 8], ConnectivityPolicy::Unconstrained));
        assert!(is_region_connected(&dims, &[0, 4, 8], ConnectivityPolicy::Diagonal8));
        assert!(!is_region_connected(&dims, &[0, 4, 8], ConnectivityPolicy::Orthogonal4));
    }
    // Literal board-sized membership oracle retained independently of the
    // production adaptive choice. Compare each policy and rejection case.
    fn literal_region(dims: &GridDims, cells: &[usize], policy: ConnectivityPolicy) -> bool {
        let total = dims.cell_count();
        let mut member = vec![false; total];
        for &cell in cells {
            if cell >= total || member[cell] {
                return false;
            }
            member[cell] = true;
        }
        if policy == ConnectivityPolicy::Unconstrained || cells.len() <= 1 {
            return true;
        }
        let mut seen = vec![false; total];
        let mut queue = VecDeque::from([cells[0]]);
        seen[cells[0]] = true;
        let mut count = 0;
        while let Some(cell) = queue.pop_front() {
            count += 1;
            for neighbor in dims.adjacent_cells(cell, policy == ConnectivityPolicy::Diagonal8) {
                if member[neighbor] && !seen[neighbor] {
                    seen[neighbor] = true;
                    queue.push_back(neighbor);
                }
            }
        }
        count == cells.len()
    }

    #[test]
    fn adaptive_region_membership_matches_literal_large_board_oracle() {
        let policies = [
            ConnectivityPolicy::Orthogonal4,
            ConnectivityPolicy::Diagonal8,
            ConnectivityPolicy::Unconstrained,
        ];
        let mut checked = 0;
        let mut state = 0x94dfe8u32;
        for size in [16usize, 64, 128, 256] {
            let dims = GridDims::rectangular(1, size);
            let total = dims.cell_count();
            let mut examples = vec![
                vec![],
                vec![total - 1],
                vec![0, 0],
                vec![0, total],
                vec![0, total - 1],
                (0..size).collect(),
                (0..size).map(|i| i * (size + 1)).collect(),
                (0..total).collect(),
            ];
            for _ in 0..40 {
                let cells = (0..size)
                    .map(|_| {
                        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                        state as usize % total
                    })
                    .collect();
                examples.push(cells);
            }
            for cells in &examples {
                for policy in policies {
                    let expected = literal_region(&dims, cells, policy);
                    assert_eq!(is_region_connected(&dims, cells, policy), expected);
                    checked += 1;
                }
            }
            assert_eq!(use_sparse_membership(total, size), size >= 64);
            assert!(!use_sparse_membership(total, total));
        }
        assert_eq!(checked, 576);
        println!("adaptive region membership: {checked} literal geometry comparisons; 256-member large region uses input-sized membership, not two 65,536-slot vectors");
    }

}
