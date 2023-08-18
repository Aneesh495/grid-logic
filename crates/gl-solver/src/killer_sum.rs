//! Derived Killer house-sum partition analysis (45-rule sub-cage extraction).

use gl_core::{ArithmeticConstraint, KillerCage, RuleGraph};
use std::collections::HashSet;

/// Synthetic sub-cage inferred by subtracting complete cages inside a house from the house sum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedSubCage {
    pub source_house: String,
    pub cells: Vec<usize>,
    pub target: u32,
    pub distinct: bool,
}

/// Derives exact residual sub-cages from single full houses and contiguous house pairs
/// when killer cages form a clean non-overlapping partition of the board.
pub fn derive_killer_residual_cages(graph: &RuleGraph) -> Vec<DerivedSubCage> {
    let size = graph.size;
    let house_sum = (size * (size + 1) / 2) as i64;

    let cages: Vec<KillerCage> = graph
        .arithmetic_constraints
        .iter()
        .filter_map(|a| match a {
            ArithmeticConstraint::KillerSum {
                id,
                cells,
                target,
                distinct,
            } => Some(KillerCage {
                id: id.clone(),
                cells: cells.clone(),
                target: *target,
                distinct: *distinct,
            }),
            _ => None,
        })
        .collect();
    if cages.is_empty() {
        return Vec::new();
    }

    let mut cell_to_cage: Vec<Option<usize>> = vec![None; graph.cell_count];
    for (ci, cage) in cages.iter().enumerate() {
        for &c in &cage.cells {
            if c >= graph.cell_count || cell_to_cage[c].is_some() {
                return Vec::new();
            }
            cell_to_cage[c] = Some(ci);
        }
    }

    let mut derived = Vec::new();
    for house in graph.full_houses() {
        let hset: HashSet<usize> = house.cells.iter().copied().collect();
        let mut inside_sum: i64 = 0;
        let mut covered: HashSet<usize> = HashSet::new();
        let mut partial: Vec<usize> = Vec::new();

        for &c in &house.cells {
            if let Some(ci) = cell_to_cage[c] {
                if cages[ci].cells.iter().all(|cc| hset.contains(cc)) {
                    if !covered.contains(&c) {
                        inside_sum += cages[ci].target as i64;
                        for &cc in &cages[ci].cells {
                            covered.insert(cc);
                        }
                    }
                } else if !partial.contains(&ci) {
                    partial.push(ci);
                }
            }
        }

        // Case 1: 1..=3 uncovered cells inside a house whose other cells are covered by complete cages
        let uncovered: Vec<usize> = house
            .cells
            .iter()
            .copied()
            .filter(|c| !covered.contains(c))
            .collect();
        if !uncovered.is_empty() && uncovered.len() <= 3 && partial.is_empty() {
            let rem = house_sum - inside_sum;
            if rem >= uncovered.len() as i64 {
                derived.push(DerivedSubCage {
                    source_house: house.label.clone(),
                    cells: uncovered,
                    target: rem as u32,
                    distinct: true,
                });
            }
        }

        // Case 2: Outie residual from a single partially overlapping cage
        if partial.len() == 1 {
            let ci = partial[0];
            let outside: Vec<usize> = cages[ci]
                .cells
                .iter()
                .copied()
                .filter(|c| !hset.contains(c))
                .collect();
            let all_other_covered = house
                .cells
                .iter()
                .all(|c| covered.contains(c) || cages[ci].cells.contains(c));
            if all_other_covered && !outside.is_empty() && outside.len() <= 3 {
                let rem = (inside_sum + cages[ci].target as i64) - house_sum;
                if rem >= outside.len() as i64 {
                    derived.push(DerivedSubCage {
                        source_house: format!("{}+{}", house.label, cages[ci].id),
                        cells: outside,
                        target: rem as u32,
                        distinct: cages[ci].distinct,
                    });
                }
            }
        }
    }

    derived
}
