//! Sequential-counter cardinality constraints and order-encoding utilities for SAT CNF formulas.

use crate::sat::Lit;
use serde::{Deserialize, Serialize};

/// Accumulated variable and clause metrics emitted while building cardinalities and order gates.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CnfBuilderStats {
    pub auxiliary_vars_allocated: usize,
    pub binary_clauses_emitted: usize,
    pub ternary_or_larger_clauses_emitted: usize,
    pub unit_clauses_emitted: usize,
}

impl CnfBuilderStats {
    fn record_clause(&mut self, lits: &[Lit]) {
        match lits.len() {
            0 | 1 => self.unit_clauses_emitted += 1,
            2 => self.binary_clauses_emitted += 1,
            _ => self.ternary_or_larger_clauses_emitted += 1,
        }
    }

    /// Total clauses added across all categories.
    pub fn total_clauses(&self) -> usize {
        self.unit_clauses_emitted
            + self.binary_clauses_emitted
            + self.ternary_or_larger_clauses_emitted
    }
}

/// Incremental CNF accumulator providing Sinz sequential counters, ladder encodings,
/// and exact cardinality circuits with clean auxiliary variable allocation.
#[derive(Debug, Clone)]
pub struct CardinalityCnfBuilder {
    pub next_var: usize,
    pub clauses: Vec<Vec<Lit>>,
    pub stats: CnfBuilderStats,
}

impl CardinalityCnfBuilder {
    /// Initializes a builder starting fresh auxiliary variables at `first_aux_var`.
    pub fn new(first_aux_var: usize) -> Self {
        Self {
            next_var: first_aux_var,
            clauses: Vec::new(),
            stats: CnfBuilderStats::default(),
        }
    }

    /// Allocates one new boolean variable and returns its index.
    pub fn alloc_var(&mut self) -> usize {
        let v = self.next_var;
        self.next_var += 1;
        self.stats.auxiliary_vars_allocated += 1;
        v
    }

    /// Appends a clause and updates statistics.
    pub fn push_clause(&mut self, lits: Vec<Lit>) {
        self.stats.record_clause(&lits);
        self.clauses.push(lits);
    }

    /// Encodes pairwise At-Most-One (`AMO`) over small literal slices (`n <= 6`).
    pub fn encode_pairwise_amo(&mut self, lits: &[Lit]) {
        for i in 0..lits.len() {
            for j in (i + 1)..lits.len() {
                self.push_clause(vec![lits[i].not(), lits[j].not()]);
            }
        }
    }

    /// Encodes Sinz sequential-counter At-Most-K (`sum(lits) <= k`) using `O(n * k)` clauses.
    ///
    /// Preserves arc consistency under unit propagation without exponential explosion.
    pub fn encode_at_most_k(&mut self, lits: &[Lit], k: usize) {
        let n = lits.len();
        if k >= n {
            return;
        }
        if k == 0 {
            for &x in lits {
                self.push_clause(vec![x.not()]);
            }
            return;
        }
        if k == 1 && n <= 6 {
            self.encode_pairwise_amo(lits);
            return;
        }

        // Sequential registers s[i][j] represent: among lits[0..=i], at least j + 1 are true (0 <= j < k).
        let mut s: Vec<Vec<usize>> = Vec::with_capacity(n);
        for _ in 0..n {
            let mut row = Vec::with_capacity(k);
            for _ in 0..k {
                row.push(self.alloc_var());
            }
            s.push(row);
        }

        // First element initialization: !x0 | s[0][0], and !s[0][j] for j >= 1
        self.push_clause(vec![lits[0].not(), Lit::pos(s[0][0])]);
        for j in 1..k {
            self.push_clause(vec![Lit::neg(s[0][j])]);
        }

        // Transition i = 1..n-1
        for i in 1..n {
            // If x_i is true -> s[i][0] must be true
            self.push_clause(vec![lits[i].not(), Lit::pos(s[i][0])]);
            // Propagate partial sum forward: !s[i-1][0] | s[i][0]
            self.push_clause(vec![Lit::neg(s[i - 1][0]), Lit::pos(s[i][0])]);

            for j in 1..k {
                // (!x_i | !s[i-1][j-1] | s[i][j])
                self.push_clause(vec![
                    lits[i].not(),
                    Lit::neg(s[i - 1][j - 1]),
                    Lit::pos(s[i][j]),
                ]);
                // Carry forward without x_i: (!s[i-1][j] | s[i][j])
                self.push_clause(vec![Lit::neg(s[i - 1][j]), Lit::pos(s[i][j])]);
            }

            // Overflow forbid: (!x_i | !s[i-1][k-1])
            self.push_clause(vec![lits[i].not(), Lit::neg(s[i - 1][k - 1])]);
        }
    }

    /// Encodes At-Least-K (`sum(lits) >= k`) by applying At-Most-(n - k) over negated literals.
    pub fn encode_at_least_k(&mut self, lits: &[Lit], k: usize) {
        if k == 0 {
            return;
        }
        let n = lits.len();
        if k > n {
            // Unsatisfiable requirement
            self.push_clause(Vec::new());
            return;
        }
        if k == 1 {
            self.push_clause(lits.to_vec());
            return;
        }
        let negated: Vec<Lit> = lits.iter().map(|x| x.not()).collect();
        self.encode_at_most_k(&negated, n - k);
    }

    /// Encodes Exact-K (`sum(lits) == k`).
    pub fn encode_exact_k(&mut self, lits: &[Lit], k: usize) {
        if k == 1 {
            self.push_clause(lits.to_vec());
            if lits.len() <= 6 {
                self.encode_pairwise_amo(lits);
            } else {
                self.encode_at_most_k(lits, 1);
            }
            return;
        }
        self.encode_at_least_k(lits, k);
        self.encode_at_most_k(lits, k);
    }

    /// Encodes ladder/order variables `ge[d]` meaning "cell value >= d" (`1 <= d <= size`),
    /// connecting them strictly to direct one-hot variables `cell_vars[0..size]`.
    pub fn encode_order_cell(
        &mut self,
        cell_vars: &[usize],
    ) -> Result<Vec<usize>, String> {
        let size = cell_vars.len();
        if size == 0 {
            return Err("cell_vars cannot be empty".into());
        }
        // le_vars[d] means val <= d + 1 (0 <= d < size)
        let mut ge_vars = Vec::with_capacity(size);
        for _ in 0..size {
            ge_vars.push(self.alloc_var());
        }

        // ge[0] ("val >= 1") is always true
        self.push_clause(vec![Lit::pos(ge_vars[0])]);

        // Monotonicity: val >= d+1 => val >= d  (i.e. !ge[d] | ge[d-1])
        for d in 1..size {
            self.push_clause(vec![Lit::neg(ge_vars[d]), Lit::pos(ge_vars[d - 1])]);
        }

        // Channeling:
        // x_{d} (val == d+1) <=> ge[d] & !ge[d+1]
        for d in 0..size {
            let xv = Lit::pos(cell_vars[d]);
            if d + 1 < size {
                // xv => ge[d] and !ge[d+1]
                self.push_clause(vec![xv.not(), Lit::pos(ge_vars[d])]);
                self.push_clause(vec![xv.not(), Lit::neg(ge_vars[d + 1])]);
                // ge[d] & !ge[d+1] => xv
                self.push_clause(vec![Lit::neg(ge_vars[d]), Lit::pos(ge_vars[d + 1]), xv]);
            } else {
                // d == size - 1: x_{size-1} <=> ge[size - 1]
                self.push_clause(vec![xv.not(), Lit::pos(ge_vars[d])]);
                self.push_clause(vec![Lit::neg(ge_vars[d]), xv]);
            }
        }

        Ok(ge_vars)
    }

    /// Encodes strict inequality `val(low) < val(high)` directly in `O(size)` clauses
    /// using prebuilt order variables from [`CardinalityCnfBuilder::encode_order_cell`].
    pub fn encode_strict_less_order(&mut self, low_ge: &[usize], high_ge: &[usize]) -> Result<(), String> {
        if low_ge.len() != high_ge.len() || low_ge.is_empty() {
            return Err("order variable arrays must have equal non-zero size".into());
        }
        let size = low_ge.len();
        // high cannot be 1 (must be >= 2)
        if size >= 2 {
            self.push_clause(vec![Lit::pos(high_ge[1])]);
        }
        // low cannot be size (so !low_ge[size - 1])
        self.push_clause(vec![Lit::neg(low_ge[size - 1])]);

        // For every threshold d in 1..(size-1):
        // (low >= d+1) => (high >= d+2), written (!low_ge[d] | high_ge[d+1])
        for d in 1..(size - 1) {
            self.push_clause(vec![Lit::neg(low_ge[d]), Lit::pos(high_ge[d + 1])]);
        }
        Ok(())
    }
}

/// Evaluates a pure CNF clause slice under a concrete variable assignment (helper for tests & auditing).
pub fn evaluate_cnf_clauses(clauses: &[Vec<Lit>], assignment: &[bool]) -> bool {
    clauses.iter().all(|cl| {
        cl.iter().any(|lit| {
            let val = assignment.get(lit.var()).copied().unwrap_or(false);
            if lit.is_neg() { !val } else { val }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_counter_exact_k_accepts_only_weight_k() {
        let mut b_amo = CardinalityCnfBuilder::new(4);
        let lits: Vec<Lit> = (0..4).map(Lit::pos).collect();
        b_amo.encode_at_most_k(&lits, 2);

        let mut b_alo = CardinalityCnfBuilder::new(4);
        b_alo.encode_at_least_k(&lits, 2);

        assert!(b_amo.stats.total_clauses() > 4);
        assert!(b_alo.stats.total_clauses() > 4);

        let satisfies_with_existential_aux = |b: &CardinalityCnfBuilder, mask: usize| -> bool {
            let aux_bits = b.next_var - 4;
            for aux in 0..(1usize << aux_bits) {
                let mut assign = vec![false; b.next_var];
                for i in 0..4 {
                    assign[i] = ((mask >> i) & 1) != 0;
                }
                for a in 0..aux_bits {
                    assign[4 + a] = ((aux >> a) & 1) != 0;
                }
                if evaluate_cnf_clauses(&b.clauses, &assign) {
                    return true;
                }
            }
            false
        };

        let mut amo_ok = 0usize;
        let mut exact_2 = 0usize;
        for mask in 0..(1usize << 4) {
            let pop = mask.count_ones() as usize;
            let ok_amo = satisfies_with_existential_aux(&b_amo, mask);
            let ok_alo = satisfies_with_existential_aux(&b_alo, mask);
            assert_eq!(ok_amo, pop <= 2);
            assert_eq!(ok_alo, pop >= 2);
            if ok_amo {
                amo_ok += 1;
            }
            if ok_amo && ok_alo {
                exact_2 += 1;
            }
        }
        assert_eq!(amo_ok, 11); // C(4,0)+C(4,1)+C(4,2) = 1+4+6 = 11
        assert_eq!(exact_2, 6); // C(4,2) = 6
    }

    #[test]
    fn order_encoded_strict_less_enforces_monotonicity() {
        // Two 3-valued cells: low < high => (1,2), (1,3), (2,3) -> 3 solutions
        let mut b = CardinalityCnfBuilder::new(6);
        let low_one_hot = [0, 1, 2];
        let high_one_hot = [3, 4, 5];
        let low_ge = b.encode_order_cell(&low_one_hot).unwrap();
        let high_ge = b.encode_order_cell(&high_one_hot).unwrap();
        b.encode_strict_less_order(&low_ge, &high_ge).unwrap();

        let total_vars = b.next_var;
        let aux_bits = total_vars - 6;
        let mut pairs = Vec::new();
        for lv in 1..=3usize {
            for hv in 1..=3usize {
                let mut base = vec![false; total_vars];
                base[lv - 1] = true;
                base[3 + hv - 1] = true;
                for aux in 0..(1usize << aux_bits) {
                    let mut assign = base.clone();
                    for a in 0..aux_bits {
                        assign[6 + a] = ((aux >> a) & 1) != 0;
                    }
                    if evaluate_cnf_clauses(&b.clauses, &assign) {
                        pairs.push((lv, hv));
                        break;
                    }
                }
            }
        }
        assert_eq!(pairs, vec![(1, 2), (1, 3), (2, 3)]);
    }
}
