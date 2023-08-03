//! Exact Cover / Algorithm X with Knuth Dancing Links (DLX) and formal equivalence mapping.
//!
//! Supports primary columns (covered exactly once: cell occupancy and full-alphabet houses)
//! and secondary columns (covered at most once: anti-knight pairwise inequality edges).

use gl_core::{
    BudgetGuard, CheckpointLabel, HouseKind, InequalityEdge, ProofCoverage, ProofTrace,
    PuzzleSpec, RuleGraph, SolverBackend, TerminationReason, TraceCheckpoint, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Descriptor explaining the formal meaning of each column in the exact cover matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExactCoverColumn {
    CellFilled { cell: usize },
    HouseSymbol { house_id: usize, house_kind: HouseKind, symbol: u16 },
    AntiKnightPair { a: usize, b: usize, symbol: u16 },
}

/// Mapping between a candidate `(cell, symbol)` assignment and its DLX row/column representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactCoverMapping {
    pub size: usize,
    pub cell_count: usize,
    pub primary_columns: usize,
    pub secondary_columns: usize,
    pub columns: Vec<ExactCoverColumn>,
    pub row_assignments: Vec<(usize, u16)>,
}

/// Checks formal equivalence between the compiled `RuleGraph` and the constructed `ExactCoverMapping`:
/// - Every cell has a `CellFilled` primary column.
/// - Every full-alphabet house has `size` `HouseSymbol` primary columns.
/// - Every anti-knight edge has `size` `AntiKnightPair` secondary columns.
/// - No unsupported arithmetic constraint (killer/thermo/arrow) is silently dropped.
pub fn verify_exact_cover_equivalence(
    spec: &PuzzleSpec,
    graph: &RuleGraph,
    mapping: &ExactCoverMapping,
) -> Result<(), String> {
    if !graph.arithmetic_constraints.is_empty() {
        return Err("exact cover mapping does not natively encode arithmetic constraints".into());
    }
    if graph
        .inequality_edges
        .iter()
        .any(|e| matches!(e, InequalityEdge::StrictLess { .. }))
    {
        return Err("exact cover mapping does not natively encode thermometer strict-less edges".into());
    }

    let expected_cell_cols = graph.cell_count;
    let full_houses = graph.full_houses().count();
    let expected_house_cols = full_houses * graph.size;
    let expected_primary = expected_cell_cols + expected_house_cols;
    if mapping.primary_columns != expected_primary {
        return Err(format!(
            "primary column count {} != expected {expected_primary}",
            mapping.primary_columns
        ));
    }

    let ak_edges = graph
        .inequality_edges
        .iter()
        .filter(|e| matches!(e, InequalityEdge::AntiKnight { .. }))
        .count();
    let expected_secondary = ak_edges * graph.size;
    if mapping.secondary_columns != expected_secondary {
        return Err(format!(
            "secondary column count {} != expected {expected_secondary}",
            mapping.secondary_columns
        ));
    }

    // Check every row maps to an in-bounds cell and valid symbol compatible with givens
    for &(cell, sym) in &mapping.row_assignments {
        if cell >= graph.cell_count || sym == 0 || sym as usize > graph.size {
            return Err(format!("invalid row assignment ({cell}, {sym})"));
        }
        let given = spec.givens[cell];
        if given != 0 && given != sym {
            return Err(format!(
                "row ({cell}, {sym}) contradicts puzzle given {given}"
            ));
        }
    }
    Ok(())
}

/// Toroidal doubly-linked node inside Knuth's Dancing Links matrix.
#[derive(Debug, Clone, Copy)]
struct Node {
    left: usize,
    right: usize,
    up: usize,
    down: usize,
    col: usize,
    row_id: usize,
}

/// Result returned by a DLX search execution.
#[derive(Debug, Clone)]
pub struct DlxResult {
    pub solutions: Vec<Vec<u16>>,
    pub exhaustive: bool,
    pub termination: TerminationReason,
    pub trace: ProofTrace,
}

/// Knuth's Algorithm X solver over a circular toroidal linked structure.
pub struct DlxSolver {
    nodes: Vec<Node>,
    col_sizes: Vec<usize>,
    primary_count: usize,
    total_cols: usize,
    row_assignments: Vec<(usize, u16)>,
    size: usize,
    cell_count: usize,
    puzzle_hash: String,
}

impl DlxSolver {
    /// Builds an exact cover DLX matrix from a [`PuzzleSpec`] and its [`RuleGraph`].
    pub fn build(spec: &PuzzleSpec, graph: &RuleGraph) -> Result<(Self, ExactCoverMapping), String> {
        if !graph.arithmetic_constraints.is_empty()
            || graph
                .inequality_edges
                .iter()
                .any(|e| matches!(e, InequalityEdge::StrictLess { .. }))
        {
            return Err(
                "DLX exact cover only handles non-arithmetic rules (classic, diagonal, jigsaw, anti-knight)"
                    .into(),
            );
        }

        let size = graph.size;
        let cell_count = graph.cell_count;
        let mut columns: Vec<ExactCoverColumn> = Vec::new();
        let mut cell_col = vec![0usize; cell_count];

        // Primary columns: 1) cell occupancy
        for c in 0..cell_count {
            cell_col[c] = columns.len() + 1; // 1-based header index (0 is root)
            columns.push(ExactCoverColumn::CellFilled { cell: c });
        }

        // Primary columns: 2) full-alphabet houses x symbols
        let mut house_sym_col: HashMap<(usize, u16), usize> = HashMap::new();
        let mut cell_houses: Vec<Vec<usize>> = vec![Vec::new(); cell_count];
        for house in graph.full_houses() {
            for &c in &house.cells {
                cell_houses[c].push(house.id);
            }
            for sym in 1..=(size as u16) {
                let col_idx = columns.len() + 1;
                house_sym_col.insert((house.id, sym), col_idx);
                columns.push(ExactCoverColumn::HouseSymbol {
                    house_id: house.id,
                    house_kind: house.kind,
                    symbol: sym,
                });
            }
        }
        let primary_count = columns.len();

        // Secondary columns: anti-knight pairwise conflict edges x symbols
        let mut cell_ak_cols: Vec<Vec<(u16, usize)>> = vec![Vec::new(); cell_count];
        for edge in &graph.inequality_edges {
            if let InequalityEdge::AntiKnight { a, b } = *edge {
                for sym in 1..=(size as u16) {
                    let col_idx = columns.len() + 1;
                    columns.push(ExactCoverColumn::AntiKnightPair {
                        a,
                        b,
                        symbol: sym,
                    });
                    cell_ak_cols[a].push((sym, col_idx));
                    cell_ak_cols[b].push((sym, col_idx));
                }
            }
        }

        let total_cols = columns.len();
        let secondary_count = total_cols - primary_count;

        // Allocate root (0) + column headers (1..=total_cols).
        // Primary headers are linked in the root horizontal circular list;
        // secondary headers link left/right to themselves so they are NOT required to be covered!
        let mut nodes = Vec::with_capacity(total_cols + 1 + cell_count * size * 6);
        nodes.push(Node {
            left: primary_count,
            right: if primary_count > 0 { 1 } else { 0 },
            up: 0,
            down: 0,
            col: 0,
            row_id: usize::MAX,
        });
        for col in 1..=total_cols {
            if col <= primary_count {
                let left = if col == 1 { 0 } else { col - 1 };
                let right = if col == primary_count { 0 } else { col + 1 };
                nodes.push(Node {
                    left,
                    right,
                    up: col,
                    down: col,
                    col,
                    row_id: usize::MAX,
                });
            } else {
                nodes.push(Node {
                    left: col,
                    right: col,
                    up: col,
                    down: col,
                    col,
                    row_id: usize::MAX,
                });
            }
        }
        let mut col_sizes = vec![0usize; total_cols + 1];
        let mut row_assignments = Vec::new();

        // Build rows for every allowed `(cell, sym)`
        for cell in 0..cell_count {
            let given = spec.givens[cell];
            let sym_range: Vec<u16> = if given != 0 {
                vec![given]
            } else {
                (1..=(size as u16)).collect()
            };

            for sym in sym_range {
                let row_id = row_assignments.len();
                row_assignments.push((cell, sym));

                let mut row_cols = Vec::with_capacity(8);
                row_cols.push(cell_col[cell]);
                for &h_id in &cell_houses[cell] {
                    if let Some(&hc) = house_sym_col.get(&(h_id, sym)) {
                        row_cols.push(hc);
                    }
                }
                for &(ak_sym, ak_col) in &cell_ak_cols[cell] {
                    if ak_sym == sym {
                        row_cols.push(ak_col);
                    }
                }
                row_cols.sort_unstable();
                row_cols.dedup();

                let first_node = nodes.len();
                let len = row_cols.len();
                for (i, &c) in row_cols.iter().enumerate() {
                    let curr = nodes.len();
                    let left = if i == 0 { first_node + len - 1 } else { curr - 1 };
                    let right = if i + 1 == len { first_node } else { curr + 1 };
                    let up = nodes[c].up;
                    nodes.push(Node {
                        left,
                        right,
                        up,
                        down: c,
                        col: c,
                        row_id,
                    });
                    nodes[up].down = curr;
                    nodes[c].up = curr;
                    col_sizes[c] += 1;
                }
            }
        }

        let mapping = ExactCoverMapping {
            size,
            cell_count,
            primary_columns: primary_count,
            secondary_columns: secondary_count,
            columns,
            row_assignments: row_assignments.clone(),
        };
        verify_exact_cover_equivalence(spec, graph, &mapping)?;

        let solver = Self {
            nodes,
            col_sizes,
            primary_count,
            total_cols,
            row_assignments,
            size,
            cell_count,
            puzzle_hash: spec.content_hash(),
        };
        Ok((solver, mapping))
    }

    #[inline]
    fn cover(&mut self, col: usize) {
        let r = self.nodes[col].right;
        let l = self.nodes[col].left;
        self.nodes[r].left = l;
        self.nodes[l].right = r;

        let mut i = self.nodes[col].down;
        while i != col {
            let mut j = self.nodes[i].right;
            while j != i {
                let u = self.nodes[j].up;
                let d = self.nodes[j].down;
                let jc = self.nodes[j].col;
                self.nodes[d].up = u;
                self.nodes[u].down = d;
                self.col_sizes[jc] -= 1;
                j = self.nodes[j].right;
            }
            i = self.nodes[i].down;
        }
    }

    #[inline]
    fn uncover(&mut self, col: usize) {
        let mut i = self.nodes[col].up;
        while i != col {
            let mut j = self.nodes[i].left;
            while j != i {
                let u = self.nodes[j].up;
                let d = self.nodes[j].down;
                let jc = self.nodes[j].col;
                self.col_sizes[jc] += 1;
                self.nodes[d].up = j;
                self.nodes[u].down = j;
                j = self.nodes[j].left;
            }
            i = self.nodes[i].up;
        }
        let r = self.nodes[col].right;
        let l = self.nodes[col].left;
        self.nodes[r].left = col;
        self.nodes[l].right = col;
    }

    /// Chooses the primary column with minimum remaining rows (Knuth's S-heuristic / MRV).
    #[inline]
    fn select_column_mrv(&self) -> usize {
        let mut best_col = self.nodes[0].right;
        let mut best_size = usize::MAX;
        let mut c = self.nodes[0].right;
        while c != 0 {
            let sz = self.col_sizes[c];
            if sz < best_size {
                best_size = sz;
                best_col = c;
                if sz <= 1 {
                    break;
                }
            }
            c = self.nodes[c].right;
        }
        best_col
    }

    /// Runs Algorithm X to find up to `limit` solutions, optionally skipping `blocked_solutions`,
    /// recording checkpoints and coverage in a [`ProofTrace`].
    pub fn search(
        &mut self,
        limit: usize,
        blocked_solutions: &[Vec<u16>],
        record_checkpoints: bool,
        guard: &mut BudgetGuard,
    ) -> DlxResult {
        guard.observe_memory(
            self.nodes.capacity() * std::mem::size_of::<Node>() + self.col_sizes.len() * 8,
        );
        let mut solutions: Vec<Vec<u16>> = Vec::new();
        let mut chosen_rows: Vec<usize> = Vec::with_capacity(self.cell_count);
        let mut current_grid = vec![0u16; self.cell_count];
        let mut trace = ProofTrace {
            schema_version: SCHEMA_VERSION.to_string(),
            puzzle_hash: self.puzzle_hash.clone(),
            backend: SolverBackend::ExactCoverDlx,
            blocked_solutions: blocked_solutions.to_vec(),
            checkpoints: Vec::new(),
            coverage: ProofCoverage::default(),
            trace_hash: String::new(),
        };

        let termination = self.recurse(
            0,
            limit,
            blocked_solutions,
            record_checkpoints,
            &mut chosen_rows,
            &mut current_grid,
            &mut solutions,
            &mut trace,
            guard,
        );

        let exhaustive = matches!(termination, TerminationReason::Completed);
        if exhaustive {
            Self::push_checkpoint(
                &mut trace,
                0,
                CheckpointLabel::BranchExhausted,
                None,
                None,
                &format!(
                    "exact-cover search space exhausted ({} solution(s) found)",
                    solutions.len()
                ),
                record_checkpoints,
            );
        }
        trace.seal();

        DlxResult {
            solutions,
            exhaustive,
            termination,
            trace,
        }
    }

    fn push_checkpoint(
        trace: &mut ProofTrace,
        depth: u32,
        label: CheckpointLabel,
        cell: Option<usize>,
        value: Option<u16>,
        detail: &str,
        record_checkpoints: bool,
    ) {
        trace.coverage.total_checkpoints += 1;
        if depth > trace.coverage.max_depth {
            trace.coverage.max_depth = depth;
        }
        match label {
            CheckpointLabel::BranchSelect | CheckpointLabel::BranchStep => {
                trace.coverage.branch_points += 1;
            }
            CheckpointLabel::Conflict => trace.coverage.conflict_points += 1,
            CheckpointLabel::BranchExhausted => trace.coverage.exhausted_branches += 1,
            _ => {}
        }
        if record_checkpoints && trace.checkpoints.len() < 4096 {
            trace.checkpoints.push(TraceCheckpoint {
                step_id: trace.coverage.total_checkpoints,
                depth,
                label,
                cell,
                value,
                detail: detail.to_string(),
                state_digest: format!("dlx-d{depth}-s{}", trace.coverage.total_checkpoints),
            });
        } else if record_checkpoints {
            trace.coverage.truncated = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn recurse(
        &mut self,
        depth: u32,
        limit: usize,
        blocked: &[Vec<u16>],
        record_checkpoints: bool,
        chosen_rows: &mut Vec<usize>,
        current_grid: &mut [u16],
        solutions: &mut Vec<Vec<u16>>,
        trace: &mut ProofTrace,
        guard: &mut BudgetGuard,
    ) -> TerminationReason {
        if let Some(reason) = guard.tick_node() {
            Self::push_checkpoint(
                trace,
                depth,
                CheckpointLabel::BudgetStop,
                None,
                None,
                "DLX budget or cancellation triggered",
                record_checkpoints,
            );
            return reason;
        }

        if self.nodes[0].right == 0 {
            let sol = current_grid.to_vec();
            if blocked.iter().any(|b| b == &sol) {
                Self::push_checkpoint(
                    trace,
                    depth,
                    CheckpointLabel::BlockedWitness,
                    None,
                    None,
                    "skipping blocked reference solution",
                    record_checkpoints,
                );
                return TerminationReason::Completed;
            }
            solutions.push(sol);
            Self::push_checkpoint(
                trace,
                depth,
                CheckpointLabel::SolutionWitness,
                None,
                None,
                &format!("found exact cover witness #{}", solutions.len()),
                record_checkpoints,
            );
            if solutions.len() >= limit {
                return TerminationReason::SolutionLimitReached;
            }
            return TerminationReason::Completed;
        }

        let col = self.select_column_mrv();
        let col_sz = self.col_sizes[col];
        if col_sz == 0 {
            let _ = guard.tick_conflict();
            Self::push_checkpoint(
                trace,
                depth,
                CheckpointLabel::Conflict,
                None,
                None,
                &format!("empty DLX column {col}"),
                record_checkpoints,
            );
            return TerminationReason::Completed;
        }

        if col_sz > 1 {
            Self::push_checkpoint(
                trace,
                depth,
                CheckpointLabel::BranchSelect,
                None,
                None,
                &format!("branching on DLX column {col} with {col_sz} options"),
                record_checkpoints,
            );
        }

        self.cover(col);
        let mut r = self.nodes[col].down;
        let mut outcome = TerminationReason::Completed;
        while r != col {
            let row_id = self.nodes[r].row_id;
            let (cell, sym) = self.row_assignments[row_id];
            chosen_rows.push(row_id);
            current_grid[cell] = sym;

            if col_sz > 1 {
                Self::push_checkpoint(
                    trace,
                    depth,
                    CheckpointLabel::BranchStep,
                    Some(cell),
                    Some(sym),
                    &format!("try cell {cell} = {sym}"),
                    record_checkpoints,
                );
            }

            let mut j = self.nodes[r].right;
            while j != r {
                let jc = self.nodes[j].col;
                self.cover(jc);
                j = self.nodes[j].right;
            }

            let sub = self.recurse(
                depth + 1,
                limit,
                blocked,
                record_checkpoints,
                chosen_rows,
                current_grid,
                solutions,
                trace,
                guard,
            );

            let mut j2 = self.nodes[r].left;
            while j2 != r {
                let jc = self.nodes[j2].col;
                self.uncover(jc);
                j2 = self.nodes[j2].left;
            }

            current_grid[cell] = 0;
            chosen_rows.pop();

            if sub != TerminationReason::Completed {
                outcome = sub;
                break;
            }
            r = self.nodes[r].down;
        }
        self.uncover(col);

        if outcome == TerminationReason::Completed && col_sz > 1 && solutions.is_empty() {
            Self::push_checkpoint(
                trace,
                depth,
                CheckpointLabel::BranchExhausted,
                None,
                None,
                &format!("column {col} options exhausted"),
                record_checkpoints,
            );
        }
        outcome
    }

    pub fn primary_columns(&self) -> usize {
        self.primary_count
    }

    pub fn total_columns(&self) -> usize {
        self.total_cols
    }

    pub fn size(&self) -> usize {
        self.size
    }
}
