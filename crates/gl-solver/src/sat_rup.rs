//! Reverse Unit Propagation (RUP) clause certificate verification for CNF UNSAT proofs.

use crate::sat::Lit;
use serde::{Deserialize, Serialize};

/// A sequence of derived clauses ending in the empty clause, verifiable by RUP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RupProof {
    pub num_vars: usize,
    pub original_clause_count: usize,
    pub derived_clauses: Vec<Vec<i32>>,
}

/// Converts internal `Lit` to DIMACS signed integer (`var + 1`, negative if negated).
#[inline]
pub fn lit_to_dimacs(lit: Lit) -> i32 {
    let v = (lit.var() + 1) as i32;
    if lit.is_neg() {
        -v
    } else {
        v
    }
}

/// Converts DIMACS signed integer back into internal [`Lit`].
#[inline]
pub fn dimacs_to_lit(d: i32) -> Option<Lit> {
    if d == 0 {
        return None;
    }
    let var = (d.unsigned_abs() as usize).checked_sub(1)?;
    if d < 0 {
        Some(Lit::neg(var))
    } else {
        Some(Lit::pos(var))
    }
}

/// Independently verifies that every derived clause in `proof` is implied by Reverse Unit
/// Propagation (RUP) from `original_clauses` plus prior derived clauses, ending with `[]`.
pub fn verify_rup_proof(original_clauses: &[Vec<Lit>], proof: &RupProof) -> Result<(), String> {
    if proof.derived_clauses.last().map(|c| c.is_empty()) != Some(true) {
        return Err("RUP proof does not terminate with the empty conflict clause".into());
    }
    let mut db: Vec<Vec<Lit>> = original_clauses.to_vec();

    for (step, raw_cl) in proof.derived_clauses.iter().enumerate() {
        let mut lits = Vec::with_capacity(raw_cl.len());
        for &d in raw_cl {
            let l = dimacs_to_lit(d).ok_or_else(|| format!("invalid DIMACS literal {d} at step {step}"))?;
            if l.var() >= proof.num_vars {
                return Err(format!("literal {d} out of variable range at step {step}"));
            }
            lits.push(l);
        }
        if !has_rup_property(&db, proof.num_vars, &lits) {
            return Err(format!("derived clause at RUP step {step} failed unit-propagation check"));
        }
        db.push(lits);
    }
    Ok(())
}

fn has_rup_property(db: &[Vec<Lit>], num_vars: usize, clause: &[Lit]) -> bool {
    let mut assigns: Vec<Option<bool>> = vec![None; num_vars];
    let mut trail: Vec<Lit> = Vec::new();

    // Assume negation of every literal in `clause`
    for &lit in clause {
        let target = lit.not();
        let truth = !target.is_neg();
        if let Some(prev) = assigns[target.var()] {
            if prev != truth {
                return true; // Tautological assumption immediately conflicts
            }
        } else {
            assigns[target.var()] = Some(truth);
            trail.push(target);
        }
    }

    // Saturate unit propagation across clause database
    loop {
        let mut propagated = false;
        for cl in db {
            let mut sat = false;
            let mut unassigned_lit: Option<Lit> = None;
            let mut unassigned_count = 0usize;

            for &l in cl {
                match assigns[l.var()].map(|b| if l.is_neg() { !b } else { b }) {
                    Some(true) => {
                        sat = true;
                        break;
                    }
                    Some(false) => {}
                    None => {
                        unassigned_count += 1;
                        unassigned_lit = Some(l);
                        if unassigned_count > 1 {
                            break;
                        }
                    }
                }
            }
            if sat {
                continue;
            }
            if unassigned_count == 0 {
                return true; // Conflict reached -> RUP property holds!
            }
            if unassigned_count == 1 {
                let u = unassigned_lit.unwrap();
                assigns[u.var()] = Some(!u.is_neg());
                trail.push(u);
                propagated = true;
            }
        }
        if !propagated {
            return false;
        }
    }
}
