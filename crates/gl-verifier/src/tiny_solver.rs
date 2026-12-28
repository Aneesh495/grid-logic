//! Independent tiny reference oracle solver for cross-checking and small/medium proof verification.
//!
//! Intentionally shares zero propagation, trail, DLX, or SAT code with `gl-solver`.

use gl_core::{validate_puzzle_spec, CellCoord, PuzzleSpec, RegionLayout};

/// Result returned by [`TinyOracleSolver`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TinyOracleResult {
    pub solutions: Vec<Vec<u16>>,
    /// True only when no search branch was omitted because of a node or solution limit.
    pub exhaustive: bool,
    pub nodes_visited: u64,
}

/// Minimal independent backtracking oracle solver checking constraints directly per step.
pub struct TinyOracleSolver;

impl TinyOracleSolver {
    /// Solves `spec` up to `limit` solutions, skipping `blocked`, bounded by `max_nodes`.
    pub fn solve(
        spec: &PuzzleSpec,
        limit: usize,
        blocked: &[Vec<u16>],
        max_nodes: u64,
    ) -> Result<TinyOracleResult, String> {
        let val = validate_puzzle_spec(spec);
        if !val.valid {
            return Err("invalid puzzle spec passed to tiny oracle".into());
        }

        let size = spec.dims.size;
        let cell_count = size * size;
        let mut grid = spec.givens.clone();
        let peers = Self::build_peer_table(spec);

        // Verify initial givens do not conflict
        for idx in 0..cell_count {
            if grid[idx] != 0 && !Self::is_consistent_cell(spec, &peers, &grid, idx, grid[idx]) {
                return Ok(TinyOracleResult {
                    solutions: Vec::new(),
                    exhaustive: true,
                    nodes_visited: 1,
                });
            }
        }

        let mut solutions = Vec::new();
        let mut nodes = 0u64;
        let mut aborted = false;
        let mut limit_truncated = false;

        Self::backtrack(
            spec,
            &peers,
            &mut grid,
            limit.max(1),
            blocked,
            max_nodes,
            &mut nodes,
            &mut aborted,
            &mut limit_truncated,
            &mut solutions,
        );

        Ok(TinyOracleResult {
            solutions,
            exhaustive: !aborted && !limit_truncated,
            nodes_visited: nodes,
        })
    }

    fn build_peer_table(spec: &PuzzleSpec) -> Vec<Vec<usize>> {
        let size = spec.dims.size;
        let cell_count = size * size;
        let mut peers = vec![Vec::new(); cell_count];

        let regions: Vec<usize> = match &spec.dims.layout {
            RegionLayout::Rectangular {
                block_rows,
                block_cols,
            } => {
                let bpr = size / *block_cols;
                (0..cell_count)
                    .map(|idx| {
                        let r = idx / size;
                        let c = idx % size;
                        (r / *block_rows) * bpr + (c / *block_cols)
                    })
                    .collect()
            }
            RegionLayout::Jigsaw { regions, .. } => regions.iter().map(|&r| r as usize).collect(),
        };

        for u in 0..cell_count {
            let ur = u / size;
            let uc = u % size;
            for v in 0..cell_count {
                if u == v {
                    continue;
                }
                let vr = v / size;
                let vc = v % size;
                let same_house = ur == vr
                    || uc == vc
                    || regions[u] == regions[v]
                    || (spec.variants.diagonal && ur == uc && vr == vc)
                    || (spec.variants.diagonal && (ur + uc == size - 1) && (vr + vc == size - 1));
                let knight = spec.variants.anti_knight && {
                    let dr = ur.abs_diff(vr);
                    let dc = uc.abs_diff(vc);
                    (dr == 1 && dc == 2) || (dr == 2 && dc == 1)
                };
                if same_house || knight {
                    peers[u].push(v);
                }
            }
        }
        peers
    }

    fn is_consistent_cell(
        spec: &PuzzleSpec,
        peers: &[Vec<usize>],
        grid: &[u16],
        cell: usize,
        val: u16,
    ) -> bool {
        let size = spec.dims.size;
        for &p in &peers[cell] {
            if grid[p] == val {
                return false;
            }
        }

        // Check thermometers involving cell
        for thermo in &spec.thermometers {
            if let Some(pos) = thermo.cells.iter().position(|&c| c == cell) {
                let len = thermo.cells.len();
                let min_v = (pos + 1) as u16;
                let max_v = (size - (len - 1 - pos)) as u16;
                if val < min_v || val > max_v {
                    return false;
                }
                for (other_pos, &oc) in thermo.cells.iter().enumerate() {
                    if oc == cell {
                        continue;
                    }
                    let ov = grid[oc];
                    if ov != 0 {
                        if other_pos < pos && val <= ov {
                            return false;
                        }
                        if other_pos > pos && val >= ov {
                            return false;
                        }
                    }
                }
            }
        }

        // Check killer cages involving cell
        for cage in &spec.killer_cages {
            if cage.cells.contains(&cell) {
                let mut sum = val as u32;
                let mut empty_rem = 0usize;
                for &oc in &cage.cells {
                    if oc == cell {
                        continue;
                    }
                    let ov = grid[oc];
                    if ov == 0 {
                        empty_rem += 1;
                    } else {
                        if cage.distinct && ov == val {
                            return false;
                        }
                        sum += ov as u32;
                    }
                }
                if sum > cage.target {
                    return false;
                }
                if empty_rem == 0 && sum != cage.target {
                    return false;
                }
                if empty_rem > 0 {
                    let min_add = empty_rem as u32;
                    let max_add = (empty_rem * size) as u32;
                    if sum + min_add > cage.target || sum + max_add < cage.target {
                        return false;
                    }
                }
            }
        }

        // Check arrows involving cell
        for arrow in &spec.arrows {
            let in_bulb = arrow.bulb_cells.contains(&cell);
            let in_shaft = arrow.shaft_cells.contains(&cell);
            if in_bulb || in_shaft {
                let radix = if arrow.base_size_pill || size > 9 {
                    size as u32
                } else {
                    10u32
                };
                let mut shaft_min = 0u32;
                let mut shaft_max = 0u32;
                for &sc in &arrow.shaft_cells {
                    let sv = if sc == cell { val } else { grid[sc] };
                    if sv == 0 {
                        shaft_min += 1;
                        shaft_max += size as u32;
                    } else {
                        shaft_min += sv as u32;
                        shaft_max += sv as u32;
                    }
                }
                if arrow.bulb_cells.len() == 1 {
                    let bv = if arrow.bulb_cells[0] == cell {
                        val
                    } else {
                        grid[arrow.bulb_cells[0]]
                    };
                    if bv != 0 && ((bv as u32) < shaft_min || (bv as u32) > shaft_max) {
                        return false;
                    }
                } else if arrow.bulb_cells.len() == 2 {
                    let d0 = if arrow.bulb_cells[0] == cell {
                        val
                    } else {
                        grid[arrow.bulb_cells[0]]
                    };
                    let d1 = if arrow.bulb_cells[1] == cell {
                        val
                    } else {
                        grid[arrow.bulb_cells[1]]
                    };
                    let b_min = if d0 == 0 { radix } else { d0 as u32 * radix }
                        + if d1 == 0 { 1 } else { d1 as u32 };
                    let b_max = if d0 == 0 {
                        size as u32 * radix
                    } else {
                        d0 as u32 * radix
                    } + if d1 == 0 { size as u32 } else { d1 as u32 };
                    if b_max < shaft_min || b_min > shaft_max {
                        return false;
                    }
                }
            }
        }

        let _ = CellCoord::new(0, 0);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn backtrack(
        spec: &PuzzleSpec,
        peers: &[Vec<usize>],
        grid: &mut [u16],
        limit: usize,
        blocked: &[Vec<u16>],
        max_nodes: u64,
        nodes: &mut u64,
        aborted: &mut bool,
        limit_truncated: &mut bool,
        solutions: &mut Vec<Vec<u16>>,
    ) {
        if *aborted || solutions.len() >= limit {
            return;
        }
        *nodes += 1;
        if *nodes > max_nodes {
            *aborted = true;
            return;
        }

        // MRV cell selection using direct candidate count
        let size = spec.dims.size;
        let mut best_cell: Option<usize> = None;
        let mut best_cands: Vec<u16> = Vec::new();

        for idx in 0..grid.len() {
            if grid[idx] == 0 {
                let mut cands = Vec::new();
                for v in 1..=(size as u16) {
                    if Self::is_consistent_cell(spec, peers, grid, idx, v) {
                        cands.push(v);
                    }
                }
                if cands.is_empty() {
                    return;
                }
                if best_cell.is_none() || cands.len() < best_cands.len() {
                    best_cell = Some(idx);
                    best_cands = cands;
                    if best_cands.len() == 1 {
                        break;
                    }
                }
            }
        }

        let Some(cell) = best_cell else {
            let sol = grid.to_vec();
            if !blocked.iter().any(|b| b == &sol) {
                solutions.push(sol);
            }
            return;
        };

        let candidate_count = best_cands.len();
        for (index, v) in best_cands.into_iter().enumerate() {
            grid[cell] = v;
            Self::backtrack(
                spec, peers, grid, limit, blocked, max_nodes, nodes, aborted, limit_truncated,
                solutions,
            );
            grid[cell] = 0;
            if *aborted {
                return;
            }
            if solutions.len() >= limit {
                // A cap at the final candidate need not truncate this frame. Ancestors
                // independently record any unvisited siblings when unwinding.
                if index + 1 < candidate_count {
                    *limit_truncated = true;
                }
                return;
            }
        }
    }
}
