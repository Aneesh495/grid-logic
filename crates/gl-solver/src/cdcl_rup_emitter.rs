//! RUP-emitting CDCL SAT wrapper generating independently checkable CNF UNSAT proofs.

use crate::sat::{CnfFormula, Lit};
use crate::sat_rup::{lit_to_dimacs, verify_rup_proof, RupProof};
use gl_core::{BudgetGuard, TerminationReason};

/// Outcome of solving a [`CnfFormula`] with explicit RUP UNSAT proof generation.
#[derive(Debug, Clone)]
pub enum SatWithRupOutcome {
    Sat(Vec<bool>),
    Unsat { proof: RupProof, verified: bool },
    Stopped(TerminationReason),
}

/// Solves a [`CnfFormula`] with 1-UIP conflict learning and records every learned clause
/// into a [`RupProof`] when unsatisfiable, then verifies the proof via [`verify_rup_proof`].
pub fn solve_cnf_with_rup(
    formula: &CnfFormula,
    guard: &mut BudgetGuard,
) -> SatWithRupOutcome {
    let num_vars = formula.num_vars;
    let mut clauses: Vec<Vec<Lit>> = Vec::with_capacity(formula.clauses.len() + 256);
    let mut watches: Vec<Vec<usize>> = vec![Vec::new(); num_vars * 2];
    let mut assigns: Vec<Option<bool>> = vec![None; num_vars];
    let mut level: Vec<u32> = vec![0; num_vars];
    let mut reason: Vec<Option<usize>> = vec![None; num_vars];
    let mut trail: Vec<Lit> = Vec::with_capacity(num_vars);
    let mut trail_lim: Vec<usize> = Vec::with_capacity(num_vars);
    let mut qhead = 0usize;
    let mut seen = vec![false; num_vars];
    let mut derived_clauses: Vec<Vec<i32>> = Vec::new();
    let mut root_unsat = false;

    for raw in &formula.clauses {
        let mut lits = raw.clone();
        lits.sort_unstable();
        lits.dedup();
        if lits.len() == 1 {
            let l = lits[0];
            if let Some(prev) = assigns[l.var()].map(|b| if l.is_neg() { !b } else { b }) {
                if !prev {
                    root_unsat = true;
                    break;
                }
            } else {
                assigns[l.var()] = Some(!l.is_neg());
                level[l.var()] = 0;
                reason[l.var()] = None;
                trail.push(l);
            }
        } else if lits.len() >= 2 {
            let cid = clauses.len();
            watches[lits[0].not().idx()].push(cid);
            watches[lits[1].not().idx()].push(cid);
            clauses.push(lits);
        } else {
            root_unsat = true;
            break;
        }
    }

    if root_unsat {
        derived_clauses.push(Vec::new());
        let proof = RupProof {
            num_vars,
            original_clause_count: formula.clauses.len(),
            derived_clauses,
        };
        let verified = verify_rup_proof(&formula.clauses, &proof).is_ok();
        return SatWithRupOutcome::Unsat { proof, verified };
    }

    loop {
        if let Some(reason_stop) = guard.tick_node() {
            return SatWithRupOutcome::Stopped(reason_stop);
        }

        // Unit propagation
        let mut conflict: Option<usize> = None;
        while qhead < trail.len() {
            let p = trail[qhead];
            qhead += 1;
            let mut ws = std::mem::take(&mut watches[p.idx()]);
            let mut i = 0;
            while i < ws.len() {
                let cid = ws[i];
                if clauses[cid][0] == p.not() {
                    clauses[cid].swap(0, 1);
                }
                let first = clauses[cid][0];
                let fval = assigns[first.var()].map(|b| if first.is_neg() { !b } else { b });
                if fval == Some(true) {
                    i += 1;
                    continue;
                }
                let mut moved = false;
                for k in 2..clauses[cid].len() {
                    let lk = clauses[cid][k];
                    let kval = assigns[lk.var()].map(|b| if lk.is_neg() { !b } else { b });
                    if kval != Some(false) {
                        clauses[cid].swap(1, k);
                        watches[lk.not().idx()].push(cid);
                        ws.swap_remove(i);
                        moved = true;
                        break;
                    }
                }
                if moved {
                    continue;
                }
                if fval == Some(false) {
                    conflict = Some(cid);
                    break;
                } else {
                    assigns[first.var()] = Some(!first.is_neg());
                    level[first.var()] = trail_lim.len() as u32;
                    reason[first.var()] = Some(cid);
                    trail.push(first);
                    i += 1;
                }
            }
            if conflict.is_some() {
                watches[p.idx()].extend_from_slice(&ws);
                break;
            }
            watches[p.idx()] = ws;
        }

        if let Some(cid) = conflict {
            if let Some(stop) = guard.tick_conflict() {
                return SatWithRupOutcome::Stopped(stop);
            }
            let curr_lvl = trail_lim.len() as u32;
            if curr_lvl == 0 {
                derived_clauses.push(Vec::new());
                let proof = RupProof {
                    num_vars,
                    original_clause_count: formula.clauses.len(),
                    derived_clauses,
                };
                let verified = verify_rup_proof(&formula.clauses, &proof).is_ok();
                return SatWithRupOutcome::Unsat { proof, verified };
            }

            // 1-UIP analysis
            let mut learnt = vec![Lit(0)];
            let mut path_c = 0usize;
            let mut p: Option<Lit> = None;
            let mut idx = trail.len();
            let mut cur_cid = Some(cid);
            loop {
                if let Some(c) = cur_cid {
                    let cl = clauses[c].clone();
                    let start = if p.is_some() { 1 } else { 0 };
                    for q in cl.into_iter().skip(start) {
                        let v = q.var();
                        if !seen[v] && level[v] > 0 {
                            seen[v] = true;
                            if level[v] >= curr_lvl {
                                path_c += 1;
                            } else {
                                learnt.push(q);
                            }
                        }
                    }
                }
                while {
                    idx -= 1;
                    !seen[trail[idx].var()]
                } {}
                let np = trail[idx];
                seen[np.var()] = false;
                path_c -= 1;
                p = Some(np);
                cur_cid = reason[np.var()];
                if path_c == 0 {
                    break;
                }
            }
            learnt[0] = p.unwrap().not();
            for &l in &learnt {
                seen[l.var()] = false;
            }

            derived_clauses.push(learnt.iter().map(|&l| lit_to_dimacs(l)).collect());

            let bt_level = if learnt.len() == 1 {
                0
            } else {
                let mut max_i = 1;
                let mut max_l = level[learnt[1].var()];
                for j in 2..learnt.len() {
                    if level[learnt[j].var()] > max_l {
                        max_l = level[learnt[j].var()];
                        max_i = j;
                    }
                }
                learnt.swap(1, max_i);
                max_l
            };

            while (trail_lim.len() as u32) > bt_level {
                let mark = trail_lim.pop().unwrap();
                while trail.len() > mark {
                    let l = trail.pop().unwrap();
                    assigns[l.var()] = None;
                    reason[l.var()] = None;
                }
            }
            qhead = trail.len();

            if learnt.len() == 1 {
                let u = learnt[0];
                assigns[u.var()] = Some(!u.is_neg());
                level[u.var()] = 0;
                reason[u.var()] = None;
                trail.push(u);
            } else {
                let new_cid = clauses.len();
                watches[learnt[0].not().idx()].push(new_cid);
                watches[learnt[1].not().idx()].push(new_cid);
                let u = learnt[0];
                clauses.push(learnt);
                assigns[u.var()] = Some(!u.is_neg());
                level[u.var()] = bt_level;
                reason[u.var()] = Some(new_cid);
                trail.push(u);
            }
        } else if let Some(v) = (0..num_vars).find(|&x| assigns[x].is_none()) {
            trail_lim.push(trail.len());
            let lit = if v < formula.primary_grid_vars {
                Lit::pos(v)
            } else {
                Lit::neg(v)
            };
            assigns[v] = Some(!lit.is_neg());
            level[v] = trail_lim.len() as u32;
            reason[v] = None;
            trail.push(lit);
        } else {
            let model: Vec<bool> = assigns.into_iter().map(|o| o.unwrap_or(false)).collect();
            return SatWithRupOutcome::Sat(model);
        }
    }
}
