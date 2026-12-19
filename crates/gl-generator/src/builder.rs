//! Seeded puzzle generator supporting rectangular, jigsaw, diagonal, anti-knight,
//! killer, thermometer, and arrow variants with uniqueness proofs and symmetry options.

use crate::difficulty::{calibrate_difficulty, DifficultyAssessment, DifficultyBand};
use gl_core::{
    is_region_connected, validate_puzzle_spec, ArrowConstraint, CancellationToken,
    ConnectivityPolicy, DeterministicRng, GridDims, KillerCage, ProfileConfig, PuzzleOrigin,
    PuzzleSpec, RegionLayout, SolveStatus, SolverBudget, SymmetryKind, Thermometer,
    TypedCertificate, UniquenessCertificate, VariantSet,
};
use gl_solver::{SolverEngine, SolverStrategy};
use gl_verifier::CertificateVerifier;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Parameters controlling seeded puzzle generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateConfig {
    pub seed: u64,
    pub block_rows: usize,
    pub block_cols: usize,
    pub variants: VariantSet,
    pub symmetry: SymmetryKind,
    pub target_difficulty: Option<DifficultyBand>,
    pub connectivity: ConnectivityPolicy,
    /// Optional target fraction of cells to keep as givens (`0.0..=1.0`); default carves until minimal/unique.
    pub target_given_ratio: Option<f32>,
    pub max_attempts: usize,
}

impl Default for GenerateConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            block_rows: 3,
            block_cols: 3,
            variants: VariantSet::classic_only(),
            symmetry: SymmetryKind::Rotational180,
            target_difficulty: None,
            connectivity: ConnectivityPolicy::Orthogonal4,
            target_given_ratio: None,
            max_attempts: 8,
        }
    }
}

/// Generated puzzle packaged with its verified solution, uniqueness proof, and difficulty calibration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPuzzle {
    pub spec: PuzzleSpec,
    pub solution: Vec<u16>,
    pub uniqueness: UniquenessCertificate,
    pub difficulty: DifficultyAssessment,
}

/// Generates a deterministic, uniquely solvable, verified puzzle from `config`.
pub fn generate_puzzle(config: &GenerateConfig) -> Result<GeneratedPuzzle, String> {
    if config.block_rows == 0 || config.block_cols == 0 {
        return Err(format!(
            "block dimensions must be at least 1, got {}x{}",
            config.block_rows, config.block_cols
        ));
    }
    let size = config
        .block_rows
        .checked_mul(config.block_cols)
        .ok_or_else(|| {
            format!(
                "block dimensions {}x{} overflow the grid size",
                config.block_rows, config.block_cols
            )
        })?;
    if size > gl_core::coords::EXTENDED_MAX_SIZE {
        return Err(format!(
            "grid size {size} exceeds the largest supported grid of {}",
            gl_core::coords::EXTENDED_MAX_SIZE
        ));
    }
    if size < 4 {
        return generate_small_or_custom(config);
    }

    let rng = DeterministicRng::from_seed(config.seed);
    let mut best_fallback: Option<GeneratedPuzzle> = None;
    let mut last_err = String::from("failed to generate puzzle within max_attempts");

    for attempt in 0..config.max_attempts.max(12) {
        let attempt_rng = rng.fork(attempt as u64 + 1);
        let candidate = match generate_single_attempt(config, attempt_rng) {
            Ok(c) => c,
            Err(e) => {
                last_err = e;
                continue;
            }
        };
        if let Some(target) = config.target_difficulty {
            if candidate.difficulty.band == target {
                return Ok(candidate);
            }
            // Keep closest difficulty in case exact band isn't hit within max_attempts
            let diff = (candidate.difficulty.band as i32 - target as i32).abs();
            let replace = match &best_fallback {
                None => true,
                Some(prev) => (prev.difficulty.band as i32 - target as i32).abs() > diff,
            };
            if replace {
                best_fallback = Some(candidate);
            }
        } else {
            return Ok(candidate);
        }
    }

    best_fallback.ok_or(last_err)
}

fn generate_small_or_custom(config: &GenerateConfig) -> Result<GeneratedPuzzle, String> {
    generate_single_attempt(config, DeterministicRng::from_seed(config.seed))
}

fn generate_single_attempt(
    config: &GenerateConfig,
    mut rng: DeterministicRng,
) -> Result<GeneratedPuzzle, String> {
    let size = config.block_rows * config.block_cols;
    let layout = if config.variants.jigsaw {
        let regions = generate_connected_jigsaw_regions(
            config.block_rows,
            config.block_cols,
            config.connectivity,
            &mut rng,
        );
        RegionLayout::Jigsaw {
            regions,
            connectivity: config.connectivity,
        }
    } else {
        RegionLayout::Rectangular {
            block_rows: config.block_rows,
            block_cols: config.block_cols,
        }
    };

    let dims = GridDims { size, layout };
    let mut base_spec = PuzzleSpec::new_classic(dims.clone());
    if size > 25 {
        base_spec.profile = ProfileConfig::extended();
    }
    base_spec.variants = config.variants;
    if config.variants.jigsaw {
        base_spec.variants.classic = false;
    }

    // Generate a valid solved grid satisfying classic/diagonal/jigsaw/anti-knight
    let solution = generate_solved_grid(&base_spec, &mut rng)?;

    // Carve variant constraints from the solved grid
    let mut spec = base_spec.clone();
    spec.givens = solution.clone();

    if config.variants.killer {
        spec.killer_cages = carve_killer_cages(&dims, &solution, &mut rng);
    }
    if config.variants.thermometer {
        spec.thermometers = carve_thermometers(&dims, &solution, &spec.killer_cages, &mut rng);
    }
    if config.variants.arrow {
        spec.arrows = carve_arrows(&dims, &solution, &mut rng);
    }

    // Peel givens while preserving uniqueness
    let strategy = if !config.variants.killer && !config.variants.thermometer && !config.variants.arrow && size <= 16 {
        SolverStrategy::Dlx
    } else {
        SolverStrategy::CpTrail
    };

    let uniqueness = carve_givens_preserving_uniqueness(
        &mut spec,
        &solution,
        config.symmetry,
        config.target_given_ratio,
        strategy,
        &mut rng,
    )?;

    spec.origin = Some(PuzzleOrigin {
        source: "grid-logic-generator".into(),
        license: Some("MIT".into()),
        seed: Some(rng.initial_seed()),
        symmetry: Some(config.symmetry),
        author: Some("grid-logic".into()),
    });
    spec.id = None;
    spec.ensure_id();

    if !validate_puzzle_spec(&spec).valid {
        return Err("generated spec failed static validation".into());
    }

    // Recompute uniqueness certificate after attaching final origin/id
    let final_resp = SolverEngine::solve_and_prove_uniqueness(
        &spec,
        strategy,
        SolverBudget::interactive(),
        CancellationToken::new(),
    );
    let final_cert = final_resp
        .certificates
        .into_iter()
        .find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u),
            _ => None,
        })
        .unwrap_or(uniqueness);

    let verdict = CertificateVerifier::verify_uniqueness(&spec, &final_cert, 100_000);
    if !verdict.accepted {
        return Err(format!("generated uniqueness cert failed verifier: {}", verdict.reason));
    }

    let difficulty = calibrate_difficulty(&spec);
    Ok(GeneratedPuzzle {
        spec,
        solution,
        uniqueness: final_cert,
        difficulty,
    })
}

/// Generates a random valid solved grid respecting layout, diagonal, and anti-knight constraints.
pub fn generate_solved_grid(spec: &PuzzleSpec, rng: &mut DeterministicRng) -> Result<Vec<u16>, String> {
    let size = spec.dims.size;
    let total = size * size;

    // Fast canonical Latin-block seed for rectangular layouts without anti-knight/diagonal
    if let RegionLayout::Rectangular {
        block_rows,
        block_cols,
    } = spec.dims.layout
    {
        if !spec.variants.diagonal && !spec.variants.anti_knight {
            let mut grid = vec![0u16; total];
            let mut syms: Vec<u16> = (1..=(size as u16)).collect();
            rng.shuffle(&mut syms);

            for r in 0..size {
                for c in 0..size {
                    let shift = (r % block_rows) * block_cols + (r / block_rows);
                    let idx = (shift + c) % size;
                    grid[r * size + c] = syms[idx];
                }
            }

            // Shuffle rows within bands and cols within stacks
            let bands = size / block_rows;
            let stacks = size / block_cols;
            let mut row_map: Vec<usize> = Vec::with_capacity(size);
            let mut band_order: Vec<usize> = (0..bands).collect();
            rng.shuffle(&mut band_order);
            for b in band_order {
                let mut rows: Vec<usize> = (b * block_rows..(b + 1) * block_rows).collect();
                rng.shuffle(&mut rows);
                row_map.extend(rows);
            }

            let mut col_map: Vec<usize> = Vec::with_capacity(size);
            let mut stack_order: Vec<usize> = (0..stacks).collect();
            rng.shuffle(&mut stack_order);
            for s in stack_order {
                let mut cols: Vec<usize> = (s * block_cols..(s + 1) * block_cols).collect();
                rng.shuffle(&mut cols);
                col_map.extend(cols);
            }

            let mut shuffled = vec![0u16; total];
            for r in 0..size {
                for c in 0..size {
                    shuffled[r * size + c] = grid[row_map[r] * size + col_map[c]];
                }
            }
            return Ok(shuffled);
        }
    }

    // For diagonal, anti-knight, or jigsaw: seed a few random compatible cells and invoke solver
    for retry in 0..16 {
        let mut probe = spec.clone();
        probe.givens = vec![0; total];
        let mut syms: Vec<u16> = (1..=(size as u16)).collect();
        rng.shuffle(&mut syms);

        // Place first row or random seed cells safely
        if !spec.variants.anti_knight {
            for c in 0..size {
                probe.givens[c] = syms[c];
            }
        } else if retry < 8 {
            // Seed 3 non-conflicting cells
            let mut cells: Vec<usize> = (0..total).collect();
            rng.shuffle(&mut cells);
            probe.givens[cells[0]] = syms[0];
        }

        let resp = SolverEngine::solve_existence(
            &probe,
            SolverStrategy::CpTrail,
            SolverBudget::interactive(),
            CancellationToken::new(),
        );
        if let Some(sol) = resp.certificates.iter().find_map(|c| match c {
            TypedCertificate::Existence(e) => Some(e.solution.clone()),
            _ => None,
        }) {
            return Ok(sol);
        }
    }

    Err("failed to synthesize valid solved grid for variant constraints".into())
}

/// Generates connected irregular jigsaw regions by perturbing rectangular blocks with connectivity checks.
pub fn generate_connected_jigsaw_regions(
    block_rows: usize,
    block_cols: usize,
    policy: ConnectivityPolicy,
    rng: &mut DeterministicRng,
) -> Vec<u16> {
    let size = block_rows * block_cols;
    let dims = GridDims {
        size,
        layout: RegionLayout::Rectangular {
            block_rows,
            block_cols,
        },
    };
    let mut regions: Vec<u16> = (0..size * size)
        .map(|idx| dims.region_of(idx / size, idx % size).unwrap() as u16)
        .collect();

    let mut region_cells: Vec<Vec<usize>> = vec![Vec::with_capacity(size); size];
    for (idx, &reg) in regions.iter().enumerate() {
        region_cells[reg as usize].push(idx);
    }

    let swaps = size * size * 4;
    for _ in 0..swaps {
        let c1 = rng.gen_range(size * size);
        let r1 = regions[c1] as usize;
        let nbrs = dims.adjacent_cells(c1, false);
        let Some(&c2) = rng.choose(&nbrs) else {
            continue;
        };
        let r2 = regions[c2] as usize;
        if r1 == r2 {
            continue;
        }

        // Find a boundary cell in r2 adjacent to r1 (other than c2) to swap so sizes stay == size
        let mut candidate_swap: Option<usize> = None;
        for &cand in &region_cells[r2] {
            if cand == c2 {
                continue;
            }
            if dims
                .adjacent_cells(cand, false)
                .iter()
                .any(|&adj| adj != c1 && regions[adj] as usize == r1)
            {
                candidate_swap = Some(cand);
                break;
            }
        }
        let Some(c_swap) = candidate_swap else {
            continue;
        };

        // Test swap: c1 moves r1 -> r2, c_swap moves r2 -> r1
        let mut new_r1: Vec<usize> = region_cells[r1]
            .iter()
            .copied()
            .filter(|&x| x != c1)
            .collect();
        new_r1.push(c_swap);
        let mut new_r2: Vec<usize> = region_cells[r2]
            .iter()
            .copied()
            .filter(|&x| x != c_swap)
            .collect();
        new_r2.push(c1);

        if is_region_connected(&dims, &new_r1, policy)
            && is_region_connected(&dims, &new_r2, policy)
        {
            regions[c1] = r2 as u16;
            regions[c_swap] = r1 as u16;
            region_cells[r1] = new_r1;
            region_cells[r2] = new_r2;
        }
    }
    regions
}

fn carve_killer_cages(
    dims: &GridDims,
    solution: &[u16],
    rng: &mut DeterministicRng,
) -> Vec<KillerCage> {
    let total = dims.cell_count();
    let mut unassigned = vec![true; total];
    let mut cages = Vec::new();
    let mut order: Vec<usize> = (0..total).collect();
    rng.shuffle(&mut order);

    for start in order {
        if !unassigned[start] {
            continue;
        }
        let desired_len = 2 + rng.gen_range(3); // 2..=4
        let mut cells = vec![start];
        let mut used_vals = HashSet::new();
        used_vals.insert(solution[start]);
        unassigned[start] = false;

        while cells.len() < desired_len {
            let mut frontier = Vec::new();
            for &c in &cells {
                for nbr in dims.adjacent_cells(c, false) {
                    if unassigned[nbr] && !used_vals.contains(&solution[nbr]) && !frontier.contains(&nbr) {
                        frontier.push(nbr);
                    }
                }
            }
            let Some(&next) = rng.choose(&frontier) else {
                break;
            };
            unassigned[next] = false;
            used_vals.insert(solution[next]);
            cells.push(next);
        }

        // Only emit cages of size >= 2 unless cell is stranded
        if cells.len() >= 2 {
            cells.sort_unstable();
            let target: u32 = cells.iter().map(|&c| solution[c] as u32).sum();
            cages.push(KillerCage {
                id: format!("K{}", cages.len() + 1),
                cells,
                target,
                distinct: true,
            });
        }
    }
    cages
}

fn carve_thermometers(
    dims: &GridDims,
    solution: &[u16],
    _cages: &[KillerCage],
    rng: &mut DeterministicRng,
) -> Vec<Thermometer> {
    let total = dims.cell_count();
    let mut used = vec![false; total];
    let mut thermos = Vec::new();
    let max_thermos = (dims.size / 2).max(2).min(6);

    let mut starts: Vec<usize> = (0..total).collect();
    rng.shuffle(&mut starts);

    for start in starts {
        if thermos.len() >= max_thermos {
            break;
        }
        if used[start] || solution[start] as usize > dims.size.saturating_sub(2) {
            continue;
        }
        let mut path = vec![start];
        let mut curr = start;
        let max_len = dims.size.min(5);
        while path.len() < max_len {
            let mut nexts: Vec<usize> = dims
                .adjacent_cells(curr, true)
                .into_iter()
                .filter(|&n| !used[n] && !path.contains(&n) && solution[n] > solution[curr])
                .collect();
            if nexts.is_empty() {
                break;
            }
            // Prefer smallest increase for longer thermometers
            nexts.sort_by_key(|&n| solution[n]);
            let pick = nexts[0];
            path.push(pick);
            curr = pick;
        }
        if path.len() >= 3 {
            for &c in &path {
                used[c] = true;
            }
            thermos.push(Thermometer {
                id: format!("T{}", thermos.len() + 1),
                cells: path,
            });
        }
    }
    thermos
}

fn carve_arrows(
    dims: &GridDims,
    solution: &[u16],
    rng: &mut DeterministicRng,
) -> Vec<ArrowConstraint> {
    let total = dims.cell_count();
    let mut used = vec![false; total];
    let mut arrows = Vec::new();
    let max_arrows = (dims.size / 3).max(2).min(5);

    let mut bulbs: Vec<usize> = (0..total)
        .filter(|&c| solution[c] >= 3 && (solution[c] as usize) <= dims.size)
        .collect();
    rng.shuffle(&mut bulbs);

    for bulb in bulbs {
        if arrows.len() >= max_arrows {
            break;
        }
        if used[bulb] {
            continue;
        }
        let target = solution[bulb] as u32;
        // Greedy orthogonal walk from bulb to match exact sum
        let mut shaft = Vec::new();
        let mut sum = 0u32;
        let mut curr = bulb;
        for _ in 0..4 {
            let nbrs: Vec<usize> = dims
                .adjacent_cells(curr, true)
                .into_iter()
                .filter(|&n| {
                    n != bulb
                        && !used[n]
                        && !shaft.contains(&n)
                        && sum + (solution[n] as u32) <= target
                })
                .collect();
            let Some(&pick) = rng.choose(&nbrs) else {
                break;
            };
            shaft.push(pick);
            sum += solution[pick] as u32;
            curr = pick;
            if sum == target {
                break;
            }
        }
        if sum == target && shaft.len() >= 2 {
            used[bulb] = true;
            for &s in &shaft {
                used[s] = true;
            }
            arrows.push(ArrowConstraint {
                id: format!("A{}", arrows.len() + 1),
                bulb_cells: vec![bulb],
                shaft_cells: shaft,
                base_size_pill: false,
            });
        }
    }
    arrows
}

fn carve_givens_preserving_uniqueness(
    spec: &mut PuzzleSpec,
    solution: &[u16],
    symmetry: SymmetryKind,
    target_given_ratio: Option<f32>,
    strategy: SolverStrategy,
    rng: &mut DeterministicRng,
) -> Result<UniquenessCertificate, String> {
    let size = spec.dims.size;
    let total = size * size;
    let min_givens = if let Some(r) = target_given_ratio {
        ((total as f32) * r.clamp(0.0, 1.0)).round() as usize
    } else if spec.variants.killer && spec.killer_cages.len() > size {
        0 // Killer puzzles can remain uniquely solvable with zero givens!
    } else {
        0
    };

    // Build deduplicated symmetry orbits
    let mut visited = vec![false; total];
    let mut orbits: Vec<Vec<usize>> = Vec::new();
    for idx in 0..total {
        if !visited[idx] {
            let orb = symmetry.orbit(idx, size);
            for &c in &orb {
                visited[c] = true;
            }
            orbits.push(orb);
        }
    }
    rng.shuffle(&mut orbits);

    let budget = SolverBudget {
        max_nodes: Some(200_000),
        max_conflicts: Some(50_000),
        max_time_ms: Some(1_000),
        max_solutions: 2,
        memory_cap_bytes: Some(128 * 1024 * 1024),
    };

    let mut last_cert: Option<UniquenessCertificate> = None;

    // For larger grids (>= 16), limit peeling probes to keep runtime deterministic and fast
    let max_probes = if size >= 25 {
        60
    } else if size >= 16 {
        90
    } else {
        orbits.len()
    };

    // Fast initial batch removal on classic 9x9/16x16 to reduce solver calls
    let mut current_givens = total;
    for orb in orbits.into_iter().take(max_probes) {
        if current_givens.saturating_sub(orb.len()) < min_givens {
            continue;
        }
        let saved: Vec<(usize, u16)> = orb.iter().map(|&c| (c, spec.givens[c])).collect();
        for &c in &orb {
            spec.givens[c] = 0;
        }

        let resp = SolverEngine::solve_and_prove_uniqueness(
            spec,
            strategy,
            budget,
            CancellationToken::new(),
        );
        if resp.status == SolveStatus::Unique {
            current_givens -= orb.len();
            if let Some(u) = resp.certificates.into_iter().find_map(|c| match c {
                TypedCertificate::Uniqueness(u) => Some(u),
                _ => None,
            }) {
                last_cert = Some(u);
            }
        } else {
            for (c, v) in saved {
                spec.givens[c] = v;
            }
        }
    }

    if let Some(u) = last_cert {
        return Ok(u);
    }

    // Ensure full-grid baseline uniqueness certificate if zero orbits could be removed
    let base_resp = SolverEngine::solve_and_prove_uniqueness(
        spec,
        strategy,
        budget,
        CancellationToken::new(),
    );
    if base_resp.status == SolveStatus::Unique {
        if let Some(u) = base_resp.certificates.into_iter().find_map(|c| match c {
            TypedCertificate::Uniqueness(u) => Some(u),
            _ => None,
        }) {
            return Ok(u);
        }
    }

    let _ = solution;
    Err("could not obtain uniqueness certificate while carving givens".into())
}
