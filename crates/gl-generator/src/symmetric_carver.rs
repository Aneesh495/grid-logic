//! Symmetric killer-cage partitioning and clue minimality verification.

use gl_core::{
    CancellationToken, DeterministicRng, GridDims, KillerCage, PuzzleSpec, SolveStatus,
    SolverBudget, SymmetryKind,
};
use gl_solver::{SolverEngine, SolverStrategy};
use std::collections::HashSet;

/// Carves a 180-degree rotationally symmetric partition of non-overlapping killer cages
/// from a verified solved grid.
pub fn carve_symmetric_killer_cages(
    dims: &GridDims,
    solution: &[u16],
    rng: &mut DeterministicRng,
) -> Vec<KillerCage> {
    let size = dims.size;
    let total = dims.cell_count();
    let mut unassigned = vec![true; total];
    let mut cages = Vec::new();
    let mut order: Vec<usize> = (0..total).collect();
    rng.shuffle(&mut order);

    for start in order {
        if !unassigned[start] {
            continue;
        }
        let mirror_start = SymmetryKind::Rotational180
            .orbit(start, size)
            .into_iter()
            .find(|&c| c != start)
            .unwrap_or(start);

        if mirror_start == start {
            // Center cell on odd-size grids: pair with one orthogonal neighbor + its mirror
            let nbrs: Vec<usize> = dims
                .adjacent_cells(start, false)
                .into_iter()
                .filter(|&n| unassigned[n] && solution[n] != solution[start])
                .collect();
            if let Some(&n) = rng.choose(&nbrs) {
                let mn = total - 1 - n;
                if mn != n && unassigned[mn] && solution[mn] != solution[start] && solution[mn] != solution[n] {
                    let mut cells = vec![start, n, mn];
                    cells.sort_unstable();
                    for &c in &cells {
                        unassigned[c] = false;
                    }
                    let target = cells.iter().map(|&c| solution[c] as u32).sum();
                    cages.push(KillerCage {
                        id: format!("SK{}", cages.len() + 1),
                        cells,
                        target,
                        distinct: true,
                    });
                    continue;
                }
            }
            continue;
        }

        if !unassigned[mirror_start] {
            continue;
        }

        let desired_len = 2 + rng.gen_range(2); // 2 or 3 cells per symmetric pair
        let mut c_a = vec![start];
        let mut c_b = vec![mirror_start];
        let mut used_a = HashSet::from([solution[start]]);
        let mut used_b = HashSet::from([solution[mirror_start]]);
        unassigned[start] = false;
        unassigned[mirror_start] = false;

        while c_a.len() < desired_len {
            let mut candidates = Vec::new();
            for &cell in &c_a {
                for nbr in dims.adjacent_cells(cell, false) {
                    let mnbr = total - 1 - nbr;
                    if nbr != mnbr
                        && unassigned[nbr]
                        && unassigned[mnbr]
                        && !c_a.contains(&nbr)
                        && !c_b.contains(&nbr)
                        && !used_a.contains(&solution[nbr])
                        && !used_b.contains(&solution[mnbr])
                    {
                        candidates.push((nbr, mnbr));
                    }
                }
            }
            let Some(&(next_a, next_b)) = rng.choose(&candidates) else {
                break;
            };
            unassigned[next_a] = false;
            unassigned[next_b] = false;
            used_a.insert(solution[next_a]);
            used_b.insert(solution[next_b]);
            c_a.push(next_a);
            c_b.push(next_b);
        }

        if c_a.len() >= 2 {
            c_a.sort_unstable();
            c_b.sort_unstable();
            let ta: u32 = c_a.iter().map(|&c| solution[c] as u32).sum();
            let tb: u32 = c_b.iter().map(|&c| solution[c] as u32).sum();
            cages.push(KillerCage {
                id: format!("SK{}", cages.len() + 1),
                cells: c_a,
                target: ta,
                distinct: true,
            });
            cages.push(KillerCage {
                id: format!("SK{}", cages.len() + 1),
                cells: c_b,
                target: tb,
                distinct: true,
            });
        }
    }
    cages
}

/// Checks whether removing any single given from `spec` breaks uniqueness (minimal clue set).
pub fn count_redundant_givens(spec: &PuzzleSpec) -> usize {
    let mut redundant = 0usize;
    let budget = SolverBudget::interactive();
    for (idx, &v) in spec.givens.iter().enumerate() {
        if v == 0 {
            continue;
        }
        let mut probe = spec.clone();
        probe.givens[idx] = 0;
        probe.id = None;
        let resp = SolverEngine::solve_and_prove_uniqueness(
            &probe,
            SolverStrategy::Auto,
            budget,
            CancellationToken::new(),
        );
        if resp.status == SolveStatus::Unique {
            redundant += 1;
        }
    }
    redundant
}
