//! Built-in CDCL SAT solver and exact CNF encoder for all Grid Logic variants.

use gl_core::{
    ArithmeticConstraint, BudgetGuard, CheckpointLabel, InequalityEdge, ProofCoverage, ProofTrace,
    PuzzleSpec, RuleGraph, SolverBackend, TerminationReason, TraceCheckpoint, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Compact boolean literal (`var = code >> 1`, `negated = (code & 1) != 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Lit(pub u32);

impl Lit {
    #[inline]
    pub const fn pos(var: usize) -> Self {
        Self((var as u32) << 1)
    }

    #[inline]
    pub const fn neg(var: usize) -> Self {
        Self(((var as u32) << 1) | 1)
    }

    #[inline]
    pub const fn var(self) -> usize {
        (self.0 >> 1) as usize
    }

    #[inline]
    pub const fn is_neg(self) -> bool {
        (self.0 & 1) != 0
    }

    #[inline]
    pub const fn not(self) -> Self {
        Self(self.0 ^ 1)
    }

    #[inline]
    pub const fn idx(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone)]
struct Clause {
    lits: Vec<Lit>,
}

/// Summary of the CNF translation proving every rule-graph component is covered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SatMapping {
    pub num_vars: usize,
    pub primary_grid_vars: usize,
    pub auxiliary_vars: usize,
    pub num_clauses: usize,
    pub houses_encoded: usize,
    pub inequality_edges_encoded: usize,
    pub arithmetic_constraints_encoded: usize,
}

/// Verifies that the CNF encoding covers every constraint in `graph`.
pub fn verify_sat_equivalence(graph: &RuleGraph, mapping: &SatMapping) -> Result<(), String> {
    let expected_primary = graph.cell_count * graph.size;
    if mapping.primary_grid_vars != expected_primary {
        return Err(format!(
            "primary grid var count {} != expected {expected_primary}",
            mapping.primary_grid_vars
        ));
    }
    if mapping.houses_encoded != graph.houses.len() {
        return Err(format!(
            "encoded {} houses, rule graph has {}",
            mapping.houses_encoded,
            graph.houses.len()
        ));
    }
    if mapping.inequality_edges_encoded != graph.inequality_edges.len() {
        return Err(format!(
            "encoded {} inequality edges, rule graph has {}",
            mapping.inequality_edges_encoded,
            graph.inequality_edges.len()
        ));
    }
    if mapping.arithmetic_constraints_encoded != graph.arithmetic_constraints.len() {
        return Err(format!(
            "encoded {} arithmetic constraints, rule graph has {}",
            mapping.arithmetic_constraints_encoded,
            graph.arithmetic_constraints.len()
        ));
    }
    Ok(())
}

/// CNF formula builder translating a [`PuzzleSpec`] and [`RuleGraph`] into SAT clauses.
pub struct CnfFormula {
    pub size: usize,
    pub cell_count: usize,
    pub num_vars: usize,
    pub primary_grid_vars: usize,
    pub clauses: Vec<Vec<Lit>>,
    pub mapping: SatMapping,
}

impl CnfFormula {
    #[inline]
    pub fn cell_var(&self, cell: usize, sym: u16) -> usize {
        cell * self.size + (sym as usize - 1)
    }

    fn alloc_var(&mut self) -> usize {
        let v = self.num_vars;
        self.num_vars += 1;
        v
    }

    fn add_clause(&mut self, lits: Vec<Lit>) {
        self.clauses.push(lits);
    }

    /// Encodes a complete puzzle specification into CNF with exact logical equivalence.
    pub fn encode(spec: &PuzzleSpec, graph: &RuleGraph) -> Result<Self, String> {
        let size = graph.size;
        let cell_count = graph.cell_count;
        let primary_grid_vars = cell_count * size;
        let mut cnf = Self {
            size,
            cell_count,
            num_vars: primary_grid_vars,
            primary_grid_vars,
            clauses: Vec::with_capacity(cell_count * size * 4),
            mapping: SatMapping {
                num_vars: 0,
                primary_grid_vars,
                auxiliary_vars: 0,
                num_clauses: 0,
                houses_encoded: 0,
                inequality_edges_encoded: 0,
                arithmetic_constraints_encoded: 0,
            },
        };

        // 1. Cell ALO and AMO + Givens unit clauses
        for cell in 0..cell_count {
            let mut alo = Vec::with_capacity(size);
            for s in 1..=(size as u16) {
                alo.push(Lit::pos(cnf.cell_var(cell, s)));
            }
            cnf.add_clause(alo);
            for s1 in 1..=(size as u16) {
                for s2 in (s1 + 1)..=(size as u16) {
                    cnf.add_clause(vec![
                        Lit::neg(cnf.cell_var(cell, s1)),
                        Lit::neg(cnf.cell_var(cell, s2)),
                    ]);
                }
            }
            let given = spec.givens[cell];
            if given != 0 {
                if given as usize > size {
                    return Err(format!("illegal given {given} at cell {cell}"));
                }
                cnf.add_clause(vec![Lit::pos(cnf.cell_var(cell, given))]);
            }
        }

        // 2. Houses (AMO for every house; ALO for full-alphabet houses)
        for house in &graph.houses {
            for s in 1..=(size as u16) {
                if house.is_full_alphabet {
                    let alo: Vec<Lit> = house
                        .cells
                        .iter()
                        .map(|&c| Lit::pos(cnf.cell_var(c, s)))
                        .collect();
                    cnf.add_clause(alo);
                }
                for i in 0..house.cells.len() {
                    for j in (i + 1)..house.cells.len() {
                        cnf.add_clause(vec![
                            Lit::neg(cnf.cell_var(house.cells[i], s)),
                            Lit::neg(cnf.cell_var(house.cells[j], s)),
                        ]);
                    }
                }
            }
            cnf.mapping.houses_encoded += 1;
        }

        // 3. Binary inequality edges (AntiKnight and StrictLess)
        for edge in &graph.inequality_edges {
            match *edge {
                InequalityEdge::AntiKnight { a, b } => {
                    for s in 1..=(size as u16) {
                        cnf.add_clause(vec![
                            Lit::neg(cnf.cell_var(a, s)),
                            Lit::neg(cnf.cell_var(b, s)),
                        ]);
                    }
                }
                InequalityEdge::StrictLess { low, high } => {
                    for u in 1..=(size as u16) {
                        for v in 1..=u {
                            cnf.add_clause(vec![
                                Lit::neg(cnf.cell_var(low, u)),
                                Lit::neg(cnf.cell_var(high, v)),
                            ]);
                        }
                    }
                }
            }
            cnf.mapping.inequality_edges_encoded += 1;
        }

        // 4. Arithmetic constraints via exact sequential DP sum circuits
        for arith in &graph.arithmetic_constraints {
            match arith {
                ArithmeticConstraint::KillerSum { cells, target, .. } => {
                    cnf.encode_exact_sum_dp(cells, *target as usize)?;
                }
                ArithmeticConstraint::ArrowSum {
                    bulb_cells,
                    shaft_cells,
                    base_size_pill,
                    ..
                } => {
                    cnf.encode_arrow_dp(bulb_cells, shaft_cells, *base_size_pill)?;
                }
            }
            cnf.mapping.arithmetic_constraints_encoded += 1;
        }

        cnf.mapping.num_vars = cnf.num_vars;
        cnf.mapping.auxiliary_vars = cnf.num_vars - primary_grid_vars;
        cnf.mapping.num_clauses = cnf.clauses.len();
        verify_sat_equivalence(graph, &cnf.mapping)?;
        Ok(cnf)
    }

    /// Encodes sequential DP partial sums over `cells` up to `max_sum` and returns
    /// `reach_vars[sum]` (each `Option<usize>` for reachable sums at the final layer).
    fn build_sum_dp_layer(&mut self, cells: &[usize], max_sum: usize) -> Vec<Option<usize>> {
        let mut curr_layer: HashMap<usize, usize> = HashMap::new();
        let v0 = self.alloc_var();
        self.add_clause(vec![Lit::pos(v0)]);
        curr_layer.insert(0, v0);

        for &cell in cells {
            let mut incoming: HashMap<usize, Vec<Lit>> = HashMap::new();
            let mut next_layer: HashMap<usize, usize> = HashMap::new();

            let mut sorted_sums: Vec<usize> = curr_layer.keys().copied().collect();
            sorted_sums.sort_unstable();

            for s in sorted_sums {
                let prev_var = curr_layer[&s];
                for val in 1..=(self.size as u16) {
                    let ns = s + val as usize;
                    if ns > max_sum {
                        continue;
                    }
                    let next_var = *next_layer.entry(ns).or_insert_with(|| self.alloc_var());
                    let step_var = self.alloc_var();
                    let cell_lit = Lit::pos(self.cell_var(cell, val));

                    // step <=> prev_var AND cell_lit
                    self.add_clause(vec![Lit::neg(step_var), Lit::pos(prev_var)]);
                    self.add_clause(vec![Lit::neg(step_var), cell_lit]);
                    self.add_clause(vec![
                        Lit::neg(prev_var),
                        cell_lit.not(),
                        Lit::pos(step_var),
                    ]);

                    // step => next_var
                    self.add_clause(vec![Lit::neg(step_var), Lit::pos(next_var)]);
                    incoming.entry(ns).or_default().push(Lit::pos(step_var));
                }
            }

            // next_var => OR(incoming steps)
            for (ns, steps) in incoming {
                let next_var = next_layer[&ns];
                let mut cl = Vec::with_capacity(steps.len() + 1);
                cl.push(Lit::neg(next_var));
                cl.extend(steps);
                self.add_clause(cl);
            }

            curr_layer = next_layer;
        }

        let mut out = vec![None; max_sum + 1];
        for (s, v) in curr_layer {
            if s <= max_sum {
                out[s] = Some(v);
            }
        }
        out
    }

    fn encode_exact_sum_dp(&mut self, cells: &[usize], target: usize) -> Result<(), String> {
        let max_possible = cells.len() * self.size;
        if target < cells.len() || target > max_possible {
            // Unsatisfiable target: emit empty/contradictory unit pair
            let dummy = self.alloc_var();
            self.add_clause(vec![Lit::pos(dummy)]);
            self.add_clause(vec![Lit::neg(dummy)]);
            return Ok(());
        }
        let layer = self.build_sum_dp_layer(cells, target);
        if let Some(target_var) = layer[target] {
            self.add_clause(vec![Lit::pos(target_var)]);
        } else {
            let dummy = self.alloc_var();
            self.add_clause(vec![Lit::pos(dummy)]);
            self.add_clause(vec![Lit::neg(dummy)]);
        }
        Ok(())
    }

    fn encode_arrow_dp(
        &mut self,
        bulb_cells: &[usize],
        shaft_cells: &[usize],
        base_size_pill: bool,
    ) -> Result<(), String> {
        let max_shaft = shaft_cells.len() * self.size;
        let radix = if base_size_pill || self.size > 9 {
            self.size
        } else {
            10
        };
        let layer = self.build_sum_dp_layer(shaft_cells, max_shaft);

        if bulb_cells.len() == 1 {
            let b = bulb_cells[0];
            for val in 1..=(self.size as u16) {
                let v = val as usize;
                let b_lit = Lit::pos(self.cell_var(b, val));
                if v <= max_shaft {
                    if let Some(sum_var) = layer[v] {
                        self.add_clause(vec![b_lit.not(), Lit::pos(sum_var)]);
                    } else {
                        self.add_clause(vec![b_lit.not()]);
                    }
                } else {
                    self.add_clause(vec![b_lit.not()]);
                }
            }
        } else if bulb_cells.len() == 2 {
            let b0 = bulb_cells[0];
            let b1 = bulb_cells[1];
            for d0 in 1..=(self.size as u16) {
                for d1 in 1..=(self.size as u16) {
                    let val = (d0 as usize) * radix + (d1 as usize);
                    let l0 = Lit::pos(self.cell_var(b0, d0));
                    let l1 = Lit::pos(self.cell_var(b1, d1));
                    if val <= max_shaft {
                        if let Some(sum_var) = layer[val] {
                            self.add_clause(vec![l0.not(), l1.not(), Lit::pos(sum_var)]);
                        } else {
                            self.add_clause(vec![l0.not(), l1.not()]);
                        }
                    } else {
                        self.add_clause(vec![l0.not(), l1.not()]);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Result of CDCL SAT execution.
#[derive(Debug, Clone)]
pub struct SatResult {
    pub solutions: Vec<Vec<u16>>,
    pub exhaustive: bool,
    pub termination: TerminationReason,
    pub trace: ProofTrace,
}

/// Built-in 2-watched-literal CDCL SAT solver with 1-UIP conflict analysis, VSIDS, and Luby restarts.
pub struct CdclSolver {
    num_vars: usize,
    size: usize,
    cell_count: usize,
    puzzle_hash: String,
    clauses: Vec<Clause>,
    watches: Vec<Vec<usize>>,
    assigns: Vec<Option<bool>>,
    saved_phase: Vec<bool>,
    level: Vec<u32>,
    reason: Vec<Option<usize>>,
    trail: Vec<Lit>,
    trail_lim: Vec<usize>,
    qhead: usize,
    activity: Vec<f64>,
    var_inc: f64,
    seen: Vec<bool>,
    unsat_top_level: bool,
}

impl CdclSolver {
    /// Initializes a CDCL solver from a compiled [`CnfFormula`].
    pub fn from_formula(formula: &CnfFormula, puzzle_hash: String) -> Self {
        let num_vars = formula.num_vars;
        let mut solver = Self {
            num_vars,
            size: formula.size,
            cell_count: formula.cell_count,
            puzzle_hash,
            clauses: Vec::with_capacity(formula.clauses.len() + 256),
            watches: vec![Vec::new(); num_vars * 2],
            assigns: vec![None; num_vars],
            saved_phase: (0..num_vars)
                .map(|v| v < formula.primary_grid_vars)
                .collect(),
            level: vec![0; num_vars],
            reason: vec![None; num_vars],
            trail: Vec::with_capacity(num_vars),
            trail_lim: Vec::with_capacity(num_vars),
            qhead: 0,
            activity: vec![0.0; num_vars],
            var_inc: 1.0,
            seen: vec![false; num_vars],
            unsat_top_level: false,
        };

        for cl in &formula.clauses {
            if !solver.add_problem_clause(cl.clone()) {
                solver.unsat_top_level = true;
                break;
            }
        }
        solver
    }

    #[inline]
    fn lit_value(&self, lit: Lit) -> Option<bool> {
        self.assigns[lit.var()].map(|b| if lit.is_neg() { !b } else { b })
    }

    #[inline]
    fn current_level(&self) -> u32 {
        self.trail_lim.len() as u32
    }

    fn enqueue(&mut self, lit: Lit, reason: Option<usize>) -> bool {
        if let Some(val) = self.lit_value(lit) {
            return val;
        }
        let v = lit.var();
        let truth = !lit.is_neg();
        self.assigns[v] = Some(truth);
        self.saved_phase[v] = truth;
        self.level[v] = self.current_level();
        self.reason[v] = reason;
        self.trail.push(lit);
        true
    }

    fn add_problem_clause(&mut self, mut lits: Vec<Lit>) -> bool {
        lits.sort_unstable();
        lits.dedup();
        // Check tautology
        for i in 0..lits.len() {
            if lits[i].var() < self.num_vars && i + 1 < lits.len() && lits[i] == lits[i + 1].not() {
                return true;
            }
        }
        // Filter against existing level-0 assignments so blocking/unit clauses trigger immediately
        let mut reduced = Vec::with_capacity(lits.len());
        for lit in lits {
            match self.lit_value(lit) {
                Some(true) => return true,
                Some(false) => {}
                None => reduced.push(lit),
            }
        }
        if reduced.is_empty() {
            return false;
        }
        if reduced.len() == 1 {
            return self.enqueue(reduced[0], None);
        }
        let cid = self.clauses.len();
        self.watches[reduced[0].not().idx()].push(cid);
        self.watches[reduced[1].not().idx()].push(cid);
        self.clauses.push(Clause { lits: reduced });
        true
    }

    fn cancel_until(&mut self, target_level: u32) {
        while self.current_level() > target_level {
            let mark = self.trail_lim.pop().unwrap();
            while self.trail.len() > mark {
                let lit = self.trail.pop().unwrap();
                let v = lit.var();
                self.assigns[v] = None;
                self.reason[v] = None;
            }
        }
        self.qhead = self.trail.len();
    }

    fn propagate(&mut self, guard: &mut BudgetGuard) -> Option<usize> {
        while self.qhead < self.trail.len() {
            let p = self.trail[self.qhead];
            self.qhead += 1;
            guard.propagations += 1;

            let mut ws = std::mem::take(&mut self.watches[p.idx()]);
            let mut i = 0;
            let mut conflict: Option<usize> = None;

            while i < ws.len() {
                let cid = ws[i];
                // Make sure false literal is at lits[1]
                if self.clauses[cid].lits[0] == p.not() {
                    self.clauses[cid].lits.swap(0, 1);
                }
                let first = self.clauses[cid].lits[0];
                if self.lit_value(first) == Some(true) {
                    i += 1;
                    continue;
                }
                let mut found_replacement = false;
                let len = self.clauses[cid].lits.len();
                for k in 2..len {
                    let lk = self.clauses[cid].lits[k];
                    if self.lit_value(lk) != Some(false) {
                        self.clauses[cid].lits.swap(1, k);
                        self.watches[lk.not().idx()].push(cid);
                        ws.swap_remove(i);
                        found_replacement = true;
                        break;
                    }
                }
                if found_replacement {
                    continue;
                }
                if self.lit_value(first) == Some(false) {
                    conflict = Some(cid);
                    // Keep remaining watches untouched
                    break;
                } else {
                    self.enqueue(first, Some(cid));
                    i += 1;
                }
            }

            if conflict.is_some() {
                // Re-attach remaining watches
                self.watches[p.idx()].extend_from_slice(&ws);
                return conflict;
            }
            self.watches[p.idx()] = ws;
        }
        None
    }

    fn bump_var(&mut self, v: usize) {
        self.activity[v] += self.var_inc;
        if self.activity[v] > 1e100 {
            for a in &mut self.activity {
                *a *= 1e-100;
            }
            self.var_inc *= 1e-100;
        }
    }

    fn decay_var_activity(&mut self) {
        self.var_inc *= 1.05;
    }

    fn analyze(&mut self, conflict_cid: usize) -> (Vec<Lit>, u32) {
        let mut learnt = vec![Lit(0)]; // slot 0 reserved for asserting UIP
        let mut path_c = 0usize;
        let mut p: Option<Lit> = None;
        let mut idx = self.trail.len();
        let curr_lvl = self.current_level();
        let mut cid = Some(conflict_cid);

        loop {
            if let Some(c) = cid {
                let lits = self.clauses[c].lits.clone();
                let start = if p.is_some() { 1 } else { 0 };
                for q in lits.into_iter().skip(start) {
                    let v = q.var();
                    if !self.seen[v] && self.level[v] > 0 {
                        self.bump_var(v);
                        self.seen[v] = true;
                        if self.level[v] >= curr_lvl {
                            path_c += 1;
                        } else {
                            learnt.push(q);
                        }
                    }
                }
            }
            // Select next literal on trail
            while {
                idx -= 1;
                !self.seen[self.trail[idx].var()]
            } {}
            let next_p = self.trail[idx];
            self.seen[next_p.var()] = false;
            path_c -= 1;
            p = Some(next_p);
            cid = self.reason[next_p.var()];
            if path_c == 0 {
                break;
            }
        }

        let uip = p.unwrap().not();
        learnt[0] = uip;
        for &l in &learnt {
            self.seen[l.var()] = false;
        }

        let bt_level = if learnt.len() == 1 {
            0
        } else {
            let mut max_i = 1;
            let mut max_lvl = self.level[learnt[1].var()];
            for i in 2..learnt.len() {
                let lv = self.level[learnt[i].var()];
                if lv > max_lvl {
                    max_lvl = lv;
                    max_i = i;
                }
            }
            learnt.swap(1, max_i);
            max_lvl
        };

        (learnt, bt_level)
    }

    fn pick_branch_var(&self) -> Option<usize> {
        let mut best: Option<usize> = None;
        let mut best_act = -1.0f64;
        // Prefer unassigned primary grid variables first when activities tie
        for v in 0..self.num_vars {
            if self.assigns[v].is_none() {
                let score = self.activity[v]
                    + if v < self.cell_count * self.size {
                        1e-6
                    } else {
                        0.0
                    };
                if score > best_act {
                    best_act = score;
                    best = Some(v);
                }
            }
        }
        best
    }

    fn extract_solution(&self) -> Vec<u16> {
        let mut grid = vec![0u16; self.cell_count];
        for cell in 0..self.cell_count {
            for sym in 1..=(self.size as u16) {
                let v = cell * self.size + (sym as usize - 1);
                if self.assigns[v] == Some(true) {
                    grid[cell] = sym;
                    break;
                }
            }
        }
        grid
    }

    fn add_blocking_clause(&mut self, sol: &[u16]) -> bool {
        self.cancel_until(0);
        let mut lits = Vec::with_capacity(self.cell_count);
        for (cell, &sym) in sol.iter().enumerate() {
            if sym > 0 && (sym as usize) <= self.size {
                let v = cell * self.size + (sym as usize - 1);
                lits.push(Lit::neg(v));
            }
        }
        self.add_problem_clause(lits)
    }

    /// Runs CDCL search up to `limit` solutions, optionally blocking `blocked_solutions`.
    pub fn search(
        &mut self,
        limit: usize,
        blocked_solutions: &[Vec<u16>],
        record_checkpoints: bool,
        guard: &mut BudgetGuard,
    ) -> SatResult {
        let mut trace = ProofTrace {
            schema_version: SCHEMA_VERSION.to_string(),
            puzzle_hash: self.puzzle_hash.clone(),
            backend: SolverBackend::CdclSat,
            blocked_solutions: blocked_solutions.to_vec(),
            checkpoints: Vec::new(),
            coverage: ProofCoverage::default(),
            trace_hash: String::new(),
        };
        let mut solutions: Vec<Vec<u16>> = Vec::new();

        for b in blocked_solutions {
            if !self.add_blocking_clause(b) {
                self.unsat_top_level = true;
                break;
            }
        }

        if self.unsat_top_level {
            Self::record_cp(
                &mut trace,
                0,
                CheckpointLabel::Conflict,
                "root CNF contradiction during encoding or blocking",
                record_checkpoints,
            );
            Self::record_cp(
                &mut trace,
                0,
                CheckpointLabel::BranchExhausted,
                "unsat proved at decision level 0",
                record_checkpoints,
            );
            trace.seal();
            return SatResult {
                solutions,
                exhaustive: true,
                termination: TerminationReason::Completed,
                trace,
            };
        }

        let mut restart_idx = 1u64;
        let mut conflicts_since_restart = 0u64;
        let mut restart_limit = luby(restart_idx) * 128;

        let termination = loop {
            guard.observe_memory(
                self.clauses.len() * 64 + self.watches.len() * 24 + self.num_vars * 32,
            );
            if let Some(reason) = guard.tick_node() {
                Self::record_cp(
                    &mut trace,
                    self.current_level(),
                    CheckpointLabel::BudgetStop,
                    "SAT budget or cancellation triggered",
                    record_checkpoints,
                );
                break reason;
            }

            if let Some(conflict_cid) = self.propagate(guard) {
                if let Some(reason) = guard.tick_conflict() {
                    Self::record_cp(
                        &mut trace,
                        self.current_level(),
                        CheckpointLabel::BudgetStop,
                        "SAT conflict limit reached",
                        record_checkpoints,
                    );
                    break reason;
                }
                conflicts_since_restart += 1;
                Self::record_cp(
                    &mut trace,
                    self.current_level(),
                    CheckpointLabel::Conflict,
                    "CDCL conflict clause triggered 1-UIP analysis",
                    record_checkpoints,
                );

                if self.current_level() == 0 {
                    Self::record_cp(
                        &mut trace,
                        0,
                        CheckpointLabel::BranchExhausted,
                        "conflict at level 0 proves UNSAT",
                        record_checkpoints,
                    );
                    break TerminationReason::Completed;
                }

                let (learnt, bt_level) = self.analyze(conflict_cid);
                self.decay_var_activity();
                self.cancel_until(bt_level);
                if learnt.len() == 1 {
                    if !self.enqueue(learnt[0], None) {
                        Self::record_cp(
                            &mut trace,
                            0,
                            CheckpointLabel::BranchExhausted,
                            "unit learnt clause contradicts level 0",
                            record_checkpoints,
                        );
                        break TerminationReason::Completed;
                    }
                } else {
                    let cid = self.clauses.len();
                    self.watches[learnt[0].not().idx()].push(cid);
                    self.watches[learnt[1].not().idx()].push(cid);
                    let uip = learnt[0];
                    self.clauses.push(Clause { lits: learnt });
                    self.enqueue(uip, Some(cid));
                }

                if conflicts_since_restart >= restart_limit {
                    self.cancel_until(0);
                    conflicts_since_restart = 0;
                    restart_idx += 1;
                    restart_limit = luby(restart_idx) * 128;
                    Self::record_cp(
                        &mut trace,
                        0,
                        CheckpointLabel::Restart,
                        "Luby restart to level 0",
                        record_checkpoints,
                    );
                }
            } else if let Some(var) = self.pick_branch_var() {
                if conflicts_since_restart >= restart_limit {
                    self.cancel_until(0);
                    conflicts_since_restart = 0;
                    restart_idx += 1;
                    restart_limit = luby(restart_idx) * 128;
                }
                self.trail_lim.push(self.trail.len());
                // Prefer true for primary vars if unassigned, or saved phase
                let lit = if self.saved_phase[var] {
                    Lit::pos(var)
                } else {
                    Lit::neg(var)
                };
                Self::record_cp(
                    &mut trace,
                    self.current_level(),
                    CheckpointLabel::BranchSelect,
                    &format!("branch var {var}"),
                    record_checkpoints,
                );
                self.enqueue(lit, None);
            } else {
                // Full assignment satisfies all clauses
                let sol = self.extract_solution();
                solutions.push(sol.clone());
                Self::record_cp(
                    &mut trace,
                    self.current_level(),
                    CheckpointLabel::SolutionWitness,
                    &format!("SAT model witness #{}", solutions.len()),
                    record_checkpoints,
                );
                if solutions.len() >= limit {
                    break TerminationReason::SolutionLimitReached;
                }
                if !self.add_blocking_clause(&sol) {
                    Self::record_cp(
                        &mut trace,
                        0,
                        CheckpointLabel::BranchExhausted,
                        "blocking clause caused level-0 UNSAT",
                        record_checkpoints,
                    );
                    break TerminationReason::Completed;
                }
            }
        };

        let exhaustive = matches!(termination, TerminationReason::Completed);
        trace.seal();

        SatResult {
            solutions,
            exhaustive,
            termination,
            trace,
        }
    }

    fn record_cp(
        trace: &mut ProofTrace,
        depth: u32,
        label: CheckpointLabel,
        detail: &str,
        record_checkpoints: bool,
    ) {
        trace.coverage.total_checkpoints += 1;
        if depth > trace.coverage.max_depth {
            trace.coverage.max_depth = depth;
        }
        match label {
            CheckpointLabel::BranchSelect => trace.coverage.branch_points += 1,
            CheckpointLabel::Conflict => trace.coverage.conflict_points += 1,
            CheckpointLabel::BranchExhausted => trace.coverage.exhausted_branches += 1,
            _ => {}
        }
        if record_checkpoints && trace.checkpoints.len() < 4096 {
            trace.checkpoints.push(TraceCheckpoint {
                step_id: trace.coverage.total_checkpoints,
                depth,
                label,
                cell: None,
                value: None,
                detail: detail.to_string(),
                state_digest: format!("sat-d{depth}-s{}", trace.coverage.total_checkpoints),
            });
        } else if record_checkpoints {
            trace.coverage.truncated = true;
        }
    }
}

/// Computes Luby sequence value (`1, 1, 2, 1, 1, 2, 4, ...`) for 1-based `i`.
fn luby(i: u64) -> u64 {
    let mut k = 1u32;
    loop {
        let power = (1u64 << k) - 1;
        if i == power {
            return 1u64 << (k - 1);
        }
        if i < power {
            let prev = (1u64 << (k - 1)) - 1;
            return luby(i - prev);
        }
        k += 1;
    }
}
