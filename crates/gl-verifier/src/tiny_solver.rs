//! Independent tiny reference oracle solver for cross-checking and small/medium proof verification.
//!
//! Intentionally shares zero propagation, trail, DLX, or SAT code with `gl-solver`.

use gl_core::{validate_puzzle_spec, PuzzleSpec, RegionLayout};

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

// Independent index built solely from declared cells; shares no propagation
// state or rule graph with the production solver.
struct OracleIndex {
    peers: Vec<Vec<usize>>,
    houses: Vec<Vec<usize>>,
    thermometers: Vec<Vec<usize>>,
    cages: Vec<Vec<usize>>,
    arrows: Vec<Vec<usize>>,
}

impl OracleIndex {
    fn new(spec: &PuzzleSpec, peers: Vec<Vec<usize>>, houses: Vec<Vec<usize>>) -> Self {
        let n = spec.dims.size * spec.dims.size;
        let mut thermometers = vec![Vec::new(); n];
        let mut cages = vec![Vec::new(); n];
        let mut arrows = vec![Vec::new(); n];
        for (i, thermo) in spec.thermometers.iter().enumerate() {
            for &cell in &thermo.cells { thermometers[cell].push(i); }
        }
        for (i, cage) in spec.killer_cages.iter().enumerate() {
            for &cell in &cage.cells { cages[cell].push(i); }
        }
        for (i, arrow) in spec.arrows.iter().enumerate() {
            for &cell in arrow.bulb_cells.iter().chain(&arrow.shaft_cells) {
                arrows[cell].push(i);
            }
        }
        Self { peers, houses, thermometers, cages, arrows }
    }
}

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
        let (peers, houses) = Self::build_peer_table(spec);
        let index = OracleIndex::new(spec, peers, houses);

        // Verify initial givens do not conflict
        for idx in 0..cell_count {
            if grid[idx] != 0 && !Self::is_consistent_cell(spec, &index, &grid, idx, grid[idx]) {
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
            &index,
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

    fn build_peer_table(spec: &PuzzleSpec) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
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
        // Only size-N all-different units require every symbol to occur.
        // Pairwise knight exclusions remain peers, never mandatory houses.
        let mut houses = Vec::with_capacity(3 * size + 2);
        let mut by_region = vec![Vec::with_capacity(size); size];
        for (cell, &region) in regions.iter().enumerate() {
            by_region[region].push(cell);
        }
        for (i, region) in by_region.into_iter().enumerate() {
            houses.push((0..size).map(|j| i * size + j).collect());
            houses.push((0..size).map(|j| j * size + i).collect());
            houses.push(region);
        }
        if spec.variants.diagonal {
            houses.push((0..size).map(|j| j * size + j).collect());
            houses.push((0..size).map(|j| j * size + size - 1 - j).collect());
        }
        (peers, houses)
    }

    fn is_consistent_cell(
        spec: &PuzzleSpec,
        index: &OracleIndex,
        grid: &[u16],
        cell: usize,
        val: u16,
    ) -> bool {
        !index.peers[cell].iter().any(|&p| grid[p] == val)
            && Self::arithmetic_consistent(spec, index, grid, cell, val)
    }

    fn arithmetic_consistent(
        spec: &PuzzleSpec,
        index: &OracleIndex,
        grid: &[u16],
        cell: usize,
        val: u16,
    ) -> bool {
        let size = spec.dims.size;
        // Only consult constraints that mention this cell.
        for &i in &index.thermometers[cell] {
            let thermo = &spec.thermometers[i];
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
        for &i in &index.cages[cell] {
            let cage = &spec.killer_cages[i];
            {
                let mut sum = val as u32;
                let mut empty_rem = 0usize;
                let mut used = if cage.distinct && size <= 64 { 1u64 << (val - 1) } else { 0 };
                let mut wide_used = if cage.distinct && size > 64 { vec![false; size + 1] } else { Vec::new() };
                if !wide_used.is_empty() { wide_used[val as usize] = true; }
                for &oc in &cage.cells {
                    if oc == cell {
                        continue;
                    }
                    let ov = grid[oc];
                    if ov == 0 {
                        empty_rem += 1;
                    } else {
                        if cage.distinct {
                            if size <= 64 {
                                let bit = 1u64 << (ov - 1);
                                if used & bit != 0 { return false; }
                                used |= bit;
                            } else {
                                if wide_used[ov as usize] { return false; }
                                wide_used[ov as usize] = true;
                            }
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
                    // For distinct cages, even an optimistic completion
                    // must use different unused symbols. The smallest and
                    // largest possible sums are safe bounds (no peer assumptions).
                    let (min_add, max_add) = if cage.distinct {
                        let unused: Vec<u32> = (1..=size as u32)
                            .filter(|&v| if size <= 64 { used & (1u64 << (v - 1)) == 0 }
                                else { !wide_used[v as usize] }).collect();
                        if unused.len() < empty_rem { return false; }
                        (unused.iter().take(empty_rem).sum::<u32>(),
                         unused.iter().rev().take(empty_rem).sum::<u32>())
                    } else {
                        (empty_rem as u32, (empty_rem * size) as u32)
                    };
                    if sum + min_add > cage.target || sum + max_add < cage.target {
                        return false;
                    }
                }
            }
        }

        // Check arrows involving cell
        for &i in &index.arrows[cell] {
            let arrow = &spec.arrows[i];
            {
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

        true
    }

    #[allow(clippy::too_many_arguments)]
    fn backtrack(
        spec: &PuzzleSpec,
        index: &OracleIndex,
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
        // A completed MRV scan provides exact local supports for all unfilled
        // cells (including arithmetic filters). Avoid this work for wide
        // alphabets and do not use incomplete masks after an early naked single.
        let mut candidates = if size <= 64 { vec![0u64; grid.len()] } else { Vec::new() };

        for idx in 0..grid.len() {
            if grid[idx] == 0 {
                let mut cands = Vec::new();
                // Eliminate peer symbols in one independent pass rather than
                // visiting every peer once per possible value.
                if size <= 64 {
                    let mut mask = if size == 64 { u64::MAX } else { (1u64 << size) - 1 };
                    for &peer in &index.peers[idx] {
                        let value = grid[peer];
                        if value != 0 { mask &= !(1u64 << (value - 1)); }
                    }
                    while mask != 0 {
                        let v = (mask.trailing_zeros() + 1) as u16;
                        mask &= mask - 1;
                        if Self::arithmetic_consistent(spec, index, grid, idx, v) {
                            candidates[idx] |= 1u64 << (v - 1);
                            cands.push(v);
                        }
                    }
                } else {
                    // Preserve existing direct semantics for custom alphabets
                    // wider than one native word.
                    for v in 1..=(size as u16) {
                        if Self::is_consistent_cell(spec, index, grid, idx, v) {
                            cands.push(v);
                        }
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

        if size <= 64 && best_cands.len() > 1 {
            let full = if size == 64 { u64::MAX } else { (1u64 << size) - 1 };
            let mut forced = None;
            for house in &index.houses {
                let mut present = 0u64;
                let mut seen = 0u64;
                let mut multiple = 0u64;
                for &cell in house {
                    let value = grid[cell];
                    if value != 0 {
                        present |= 1u64 << (value - 1);
                    } else {
                        let mask = candidates[cell];
                        multiple |= seen & mask;
                        seen |= mask;
                    }
                }
                let required = full & !present;
                if required & !seen != 0 {
                    // Every size-N unit contains every symbol. No locally
                    // consistent placement for a missing symbol is impossible.
                    return;
                }
                let unique = required & seen & !multiple;
                if unique != 0 && forced.is_none() {
                    let bit = 1u64 << unique.trailing_zeros();
                    if let Some(&cell) = house.iter().find(|&&c| candidates[c] & bit != 0) {
                        forced = Some((cell, (bit.trailing_zeros() + 1) as u16));
                    }
                }
            }
            if let Some((cell, value)) = forced {
                best_cell = Some(cell);
                best_cands.clear();
                best_cands.push(value);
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
        for (candidate_index, v) in best_cands.into_iter().enumerate() {
            grid[cell] = v;
            Self::backtrack(
                spec, index, grid, limit, blocked, max_nodes, nodes, aborted, limit_truncated,
                solutions,
            );
            grid[cell] = 0;
            if *aborted {
                return;
            }
            if solutions.len() >= limit {
                // A cap at the final candidate need not truncate this frame. Ancestors
                // independently record any unvisited siblings when unwinding.
                if candidate_index + 1 < candidate_count {
                    *limit_truncated = true;
                }
                return;
            }
        }
    }
}
