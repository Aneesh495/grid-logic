//! Canonical typed rule graph compiled from a puzzle specification.

use crate::coords::RegionLayout;
use crate::spec::PuzzleSpec;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Kind of all-different house node in the canonical rule graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HouseKind {
    Row,
    Column,
    Block,
    JigsawRegion,
    MainDiagonal,
    AntiDiagonal,
    KillerDistinct,
}

/// An all-different constraint over a fixed list of cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub id: usize,
    pub label: String,
    pub kind: HouseKind,
    pub cells: Vec<usize>,
    /// Full houses (`cells.len() == size`) must contain every symbol `1..=size`.
    /// Partial houses (e.g. KillerDistinct) enforce pairwise inequality only.
    pub is_full_alphabet: bool,
}

/// Directed or undirected binary inequality edge between two cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InequalityEdge {
    /// `grid[a] != grid[b]` from anti-knight adjacency (`a < b`).
    AntiKnight { a: usize, b: usize },
    /// `grid[low] < grid[high]` from a thermometer segment.
    StrictLess { low: usize, high: usize },
}

/// Arithmetic constraint compiled from killer cages or arrows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArithmeticConstraint {
    KillerSum {
        id: String,
        cells: Vec<usize>,
        target: u32,
        distinct: bool,
    },
    ArrowSum {
        id: String,
        bulb_cells: Vec<usize>,
        shaft_cells: Vec<usize>,
        base_size_pill: bool,
    },
}

/// Fast per-cell adjacency index into the canonical rule graph.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CellMembership {
    pub houses: Vec<usize>,
    pub anti_knight_peers: Vec<usize>,
    pub house_peers: Vec<usize>,
    pub all_inequality_peers: Vec<usize>,
    pub killer_indices: Vec<usize>,
    pub thermo_indices: Vec<usize>,
    pub arrow_indices: Vec<usize>,
}

/// Canonical typed rule graph representing every constraint of a [`PuzzleSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleGraph {
    pub size: usize,
    pub cell_count: usize,
    pub houses: Vec<House>,
    pub inequality_edges: Vec<InequalityEdge>,
    pub arithmetic_constraints: Vec<ArithmeticConstraint>,
    pub cell_membership: Vec<CellMembership>,
}

impl RuleGraph {
    /// Compiles a canonical deterministic rule graph from `spec`.
    ///
    /// Assumes `spec.dims.size >= 1` and `spec.dims.cell_count()` matches grid size.
    pub fn from_spec(spec: &PuzzleSpec) -> Self {
        let size = spec.dims.size;
        let cell_count = spec.dims.cell_count();
        let mut houses: Vec<House> = Vec::new();
        let mut inequality_edges: Vec<InequalityEdge> = Vec::new();
        let mut arithmetic_constraints: Vec<ArithmeticConstraint> = Vec::new();

        // 1. Rows (always present in Sudoku)
        for r in 0..size {
            let cells: Vec<usize> = (0..size).map(|c| r * size + c).collect();
            houses.push(House {
                id: houses.len(),
                label: format!("Row {}", r + 1),
                kind: HouseKind::Row,
                cells,
                is_full_alphabet: true,
            });
        }

        // 2. Columns (always present in Sudoku)
        for c in 0..size {
            let cells: Vec<usize> = (0..size).map(|r| r * size + c).collect();
            houses.push(House {
                id: houses.len(),
                label: format!("Col {}", c + 1),
                kind: HouseKind::Column,
                cells,
                is_full_alphabet: true,
            });
        }

        // 3. Rectangular blocks or Jigsaw regions
        match &spec.dims.layout {
            RegionLayout::Rectangular {
                block_rows,
                block_cols,
            } => {
                if *block_rows > 0 && *block_cols > 0 && block_rows * block_cols == size {
                    let blocks_per_row = size / *block_cols;
                    let mut region_cells = vec![Vec::with_capacity(size); size];
                    for r in 0..size {
                        for c in 0..size {
                            let reg = (r / *block_rows) * blocks_per_row + (c / *block_cols);
                            if reg < size {
                                region_cells[reg].push(r * size + c);
                            }
                        }
                    }
                    for (reg, cells) in region_cells.into_iter().enumerate() {
                        houses.push(House {
                            id: houses.len(),
                            label: format!("Block {}", reg + 1),
                            kind: HouseKind::Block,
                            cells,
                            is_full_alphabet: true,
                        });
                    }
                }
            }
            RegionLayout::Jigsaw { regions, .. } => {
                let mut region_cells = vec![Vec::new(); size];
                for (idx, &reg) in regions.iter().enumerate().take(cell_count) {
                    if (reg as usize) < size {
                        region_cells[reg as usize].push(idx);
                    }
                }
                for (reg, cells) in region_cells.into_iter().enumerate() {
                    if !cells.is_empty() {
                        houses.push(House {
                            id: houses.len(),
                            label: format!("Region {}", reg + 1),
                            kind: HouseKind::JigsawRegion,
                            is_full_alphabet: cells.len() == size,
                            cells,
                        });
                    }
                }
            }
        }

        // 4. Diagonals
        if spec.variants.diagonal && size >= 2 {
            let main_diag: Vec<usize> = (0..size).map(|i| i * size + i).collect();
            houses.push(House {
                id: houses.len(),
                label: "Main Diagonal".to_string(),
                kind: HouseKind::MainDiagonal,
                cells: main_diag,
                is_full_alphabet: true,
            });
            let anti_diag: Vec<usize> = (0..size).map(|i| i * size + (size - 1 - i)).collect();
            houses.push(House {
                id: houses.len(),
                label: "Anti-Diagonal".to_string(),
                kind: HouseKind::AntiDiagonal,
                cells: anti_diag,
                is_full_alphabet: true,
            });
        }

        // 5. Anti-Knight edges (canonical a < b)
        if spec.variants.anti_knight {
            let mut pairs = BTreeSet::new();
            for u in 0..cell_count {
                for v in spec.dims.knight_neighbors(u) {
                    let (a, b) = if u < v { (u, v) } else { (v, u) };
                    pairs.insert((a, b));
                }
            }
            for (a, b) in pairs {
                inequality_edges.push(InequalityEdge::AntiKnight { a, b });
            }
        }

        // 6. Killer cages
        let mut cell_membership = vec![CellMembership::default(); cell_count];
        for cage in &spec.killer_cages {
            let arith_idx = arithmetic_constraints.len();
            arithmetic_constraints.push(ArithmeticConstraint::KillerSum {
                id: cage.id.clone(),
                cells: cage.cells.clone(),
                target: cage.target,
                distinct: cage.distinct,
            });
            for &c in &cage.cells {
                if c < cell_count {
                    cell_membership[c].killer_indices.push(arith_idx);
                }
            }
            if cage.distinct && cage.cells.len() > 1 {
                houses.push(House {
                    id: houses.len(),
                    label: format!("Cage {}", cage.id),
                    kind: HouseKind::KillerDistinct,
                    cells: cage.cells.clone(),
                    is_full_alphabet: cage.cells.len() == size,
                });
            }
        }

        // 7. Thermometers (strict less along consecutive cells)
        for (t_idx, thermo) in spec.thermometers.iter().enumerate() {
            for &c in &thermo.cells {
                if c < cell_count {
                    cell_membership[c].thermo_indices.push(t_idx);
                }
            }
            for pair in thermo.cells.windows(2) {
                inequality_edges.push(InequalityEdge::StrictLess {
                    low: pair[0],
                    high: pair[1],
                });
            }
        }

        // 8. Arrows
        for arrow in &spec.arrows {
            let arith_idx = arithmetic_constraints.len();
            arithmetic_constraints.push(ArithmeticConstraint::ArrowSum {
                id: arrow.id.clone(),
                bulb_cells: arrow.bulb_cells.clone(),
                shaft_cells: arrow.shaft_cells.clone(),
                base_size_pill: arrow.base_size_pill,
            });
            for &c in arrow.bulb_cells.iter().chain(arrow.shaft_cells.iter()) {
                if c < cell_count {
                    cell_membership[c].arrow_indices.push(arith_idx);
                }
            }
        }

        // Build peer adjacency lists deterministically
        let mut house_peer_sets = vec![BTreeSet::new(); cell_count];
        let mut knight_peer_sets = vec![BTreeSet::new(); cell_count];

        for house in &houses {
            for &c in &house.cells {
                if c < cell_count {
                    cell_membership[c].houses.push(house.id);
                    for &other in &house.cells {
                        if other != c && other < cell_count {
                            house_peer_sets[c].insert(other);
                        }
                    }
                }
            }
        }

        for edge in &inequality_edges {
            if let InequalityEdge::AntiKnight { a, b } = *edge {
                if a < cell_count && b < cell_count {
                    knight_peer_sets[a].insert(b);
                    knight_peer_sets[b].insert(a);
                }
            }
        }

        for c in 0..cell_count {
            let mut all_peers = BTreeSet::new();
            for &p in &house_peer_sets[c] {
                cell_membership[c].house_peers.push(p);
                all_peers.insert(p);
            }
            for &p in &knight_peer_sets[c] {
                cell_membership[c].anti_knight_peers.push(p);
                all_peers.insert(p);
            }
            cell_membership[c].all_inequality_peers = all_peers.into_iter().collect();
        }

        Self {
            size,
            cell_count,
            houses,
            inequality_edges,
            arithmetic_constraints,
            cell_membership,
        }
    }

    /// Returns only full-alphabet houses (`Row`, `Column`, `Block`/`JigsawRegion`, `Diagonal`).
    pub fn full_houses(&self) -> impl Iterator<Item = &House> {
        self.houses.iter().filter(|h| h.is_full_alphabet)
    }
}


/// Exact color demand of at most eight selected all-inequality peer cells.
/// This is a lower bound on the full puzzle's symbol demand; arithmetic,
/// ordering, givens and other cells are deliberately not included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerColorDemand {
    pub minimum_symbols: usize,
    pub clique_lower_bound: usize,
    pub groups: Vec<Vec<usize>>,
}

impl RuleGraph {
    pub fn selected_peer_color_demand(&self, selected: &[usize]) -> Option<PeerColorDemand> {
        if selected.len() > 8 || selected.iter().any(|&u| u >= self.cell_count ||
            u >= self.cell_membership.len()) { return None; }
        let mut cells = selected.to_vec();
        cells.sort_unstable();
        if cells.windows(2).any(|w| w[0] == w[1]) { return None; }
        let n = cells.len();
        let mut adjacent = vec![0usize; n];
        for (i, &u) in cells.iter().enumerate() {
            for (j, &v) in cells.iter().enumerate() {
                if i != j && (self.cell_membership[u].all_inequality_peers.contains(&v) ||
                              self.cell_membership[v].all_inequality_peers.contains(&u)) {
                    adjacent[i] |= 1 << j;
                }
            }
        }
        let mut clique = 0;
        for mask in 0usize..(1usize << n) {
            if (0..n).filter(|&i| mask & (1 << i) != 0)
                .all(|i| (adjacent[i] & mask) == (mask ^ (1 << i))) {
                clique = clique.max(mask.count_ones() as usize);
            }
        }
        fn visit(i: usize, adjacency: &[usize], groups: &mut Vec<usize>, best: &mut Vec<usize>) {
            if groups.len() >= best.len() { return; }
            if i == adjacency.len() { *best = groups.clone(); return; }
            for g in 0..groups.len() {
                if groups[g] & adjacency[i] == 0 {
                    groups[g] |= 1 << i;
                    visit(i+1, adjacency, groups, best);
                    groups[g] ^= 1 << i;
                }
            }
            groups.push(1 << i);
            visit(i+1, adjacency, groups, best);
            groups.pop();
        }
        let mut best: Vec<usize> = (0..n).map(|i| 1 << i).collect();
        visit(0, &adjacent, &mut Vec::new(), &mut best);
        let groups = best.iter().map(|mask| cells.iter().enumerate()
            .filter_map(|(i, &cell)| if *mask & (1 << i) != 0 { Some(cell) } else { None })
            .collect()).collect();
        Some(PeerColorDemand { minimum_symbols: best.len(), clique_lower_bound: clique, groups })
    }
}

/// Connected-component spanning-tree counts of a small induced fictional
/// puzzle peer graph. A forest count is the product across components,
/// not a count of puzzle solutions or a solvability guarantee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerTreeProfile {
    pub components: Vec<Vec<usize>>,
    pub component_tree_counts: Vec<u64>,
    pub spanning_forest_count: u64,
}

impl RuleGraph {
    pub fn selected_peer_tree_profile(&self, selected: &[usize]) -> Option<PeerTreeProfile> {
        if selected.len() > 8 || selected.iter().any(|&u| u >= self.cell_count ||
            u >= self.cell_membership.len()) { return None; }
        let mut cells = selected.to_vec();
        cells.sort_unstable();
        if cells.windows(2).any(|w| w[0] == w[1]) { return None; }
        let adjacent = |u: usize, v: usize| u != v &&
            (self.cell_membership[u].all_inequality_peers.contains(&v) ||
             self.cell_membership[v].all_inequality_peers.contains(&u));
        let mut unseen: BTreeSet<usize> = cells.iter().copied().collect();
        let mut components = Vec::new();
        let mut counts = Vec::new();
        // Exact Bareiss elimination on <=7 square cofactors. The bound
        // keeps integer intermediate minors comfortably in i128.
        fn det(mut a: Vec<Vec<i128>>) -> i128 {
            let n = a.len();
            if n == 0 { return 1; }
            let mut prev = 1;
            let mut sign = 1;
            for k in 0..n-1 {
                let Some(pivot) = (k..n).find(|&i| a[i][k] != 0) else { return 0; };
                if pivot != k { a.swap(k,pivot); sign = -sign; }
                let p = a[k][k];
                for i in k+1..n {
                    for j in k+1..n {
                        a[i][j] = (p*a[i][j]-a[i][k]*a[k][j])/prev;
                    }
                    a[i][k] = 0;
                }
                prev = p;
            }
            sign*a[n-1][n-1]
        }
        while let Some(&root) = unseen.iter().next() {
            unseen.remove(&root);
            let mut component = vec![root];
            let mut i = 0;
            while i < component.len() {
                let u = component[i];
                let next: Vec<_> = unseen.iter().copied().filter(|&v| adjacent(u,v)).collect();
                for v in next { unseen.remove(&v); component.push(v); }
                i += 1;
            }
            component.sort_unstable();
            let cofactor: Vec<Vec<i128>> = component.iter().skip(1).map(|&u|
                component.iter().skip(1).map(|&v|
                    if u == v { component.iter().filter(|&&w| adjacent(u,w)).count() as i128 }
                    else if adjacent(u,v) { -1 } else { 0 }).collect()).collect();
            let count = u64::try_from(det(cofactor)).ok()?;
            if count == 0 { return None; }
            components.push(component);
            counts.push(count);
        }
        Some(PeerTreeProfile { components, spanning_forest_count: counts.iter().product(),
                              component_tree_counts: counts })
    }
}
