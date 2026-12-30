import { getKnightPeers, getRegionOfCell } from "./formats";
import type { PuzzleSpec, ValidationDiagnostic } from "./types";

/**
 * Computes sound peer-eliminated candidate pencil marks for every empty cell.
 */
export function computePencilMarks(spec: PuzzleSpec, grid: number[]): number[][] {
  const size = spec.dims.size;
  const total = size * size;
  const notes: number[][] = Array.from({ length: total }, () => []);

  const rowUsed: Set<number>[] = Array.from({ length: size }, () => new Set());
  const colUsed: Set<number>[] = Array.from({ length: size }, () => new Set());
  const regUsed: Set<number>[] = Array.from({ length: size }, () => new Set());
  const mainDiagUsed = new Set<number>();
  const antiDiagUsed = new Set<number>();

  for (let idx = 0; idx < total; idx++) {
    const v = grid[idx] ?? 0;
    if (v <= 0) continue;
    const r = Math.floor(idx / size);
    const c = idx % size;
    const reg = getRegionOfCell(spec, idx);
    rowUsed[r].add(v);
    colUsed[c].add(v);
    if (regUsed[reg]) regUsed[reg].add(v);
    if (spec.variants.diagonal && r === c) mainDiagUsed.add(v);
    if (spec.variants.diagonal && r + c === size - 1) antiDiagUsed.add(v);
  }

  for (let idx = 0; idx < total; idx++) {
    if ((grid[idx] ?? 0) > 0) continue;
    const r = Math.floor(idx / size);
    const c = idx % size;
    const reg = getRegionOfCell(spec, idx);
    const knightPeers = spec.variants.anti_knight
      ? getKnightPeers(size, idx)
      : new Set<number>();

    const knightVals = new Set<number>();
    for (const kp of knightPeers) {
      if ((grid[kp] ?? 0) > 0) knightVals.add(grid[kp]);
    }

    const allowed: number[] = [];
    for (let sym = 1; sym <= size; sym++) {
      if (rowUsed[r].has(sym) || colUsed[c].has(sym)) continue;
      if (regUsed[reg]?.has(sym)) continue;
      if (spec.variants.diagonal && r === c && mainDiagUsed.has(sym)) continue;
      if (spec.variants.diagonal && r + c === size - 1 && antiDiagUsed.has(sym)) continue;
      if (knightVals.has(sym)) continue;
      allowed.push(sym);
    }
    notes[idx] = allowed;
  }

  // A filled thermometer cell constrains every later and earlier cell by
  // its distance along the strict sequence, even across unfilled gaps.
  // The two passes also retain the static 1..size endpoint bounds.
  for (const thermo of spec.thermometers) {
    let lower = 0;
    for (const cell of thermo.cells) {
      const value = grid[cell] ?? 0;
      lower = Math.max(lower + 1, value);
      if (value <= 0) notes[cell] = notes[cell].filter((s) => s >= lower);
    }
    let upper = size + 1;
    for (let pos = thermo.cells.length - 1; pos >= 0; pos--) {
      const cell = thermo.cells[pos];
      const value = grid[cell] ?? 0;
      upper = Math.min(upper - 1, value > 0 ? value : size);
      if (value <= 0) notes[cell] = notes[cell].filter((s) => s <= upper);
    }
  }

  return notes;
}

/**
 * Finds conflicting cells in the current player grid against active rules.
 */
export function findGridConflicts(spec: PuzzleSpec, grid: number[]): ValidationDiagnostic[] {
  const size = spec.dims.size;
  const total = size * size;
  const diags: ValidationDiagnostic[] = [];

  for (let idx = 0; idx < total; idx++) {
    const v = grid[idx] ?? 0;
    if (v <= 0) continue;
    const r = Math.floor(idx / size);
    const c = idx % size;
    const reg = getRegionOfCell(spec, idx);

    for (let other = idx + 1; other < total; other++) {
      if (grid[other] !== v) continue;
      const or = Math.floor(other / size);
      const oc = other % size;
      const oreg = getRegionOfCell(spec, other);
      const sameDiag =
        spec.variants.diagonal &&
        ((r === c && or === oc) || (r + c === size - 1 && or + oc === size - 1));
      const knight =
        spec.variants.anti_knight &&
        ((Math.abs(r - or) === 1 && Math.abs(c - oc) === 2) ||
          (Math.abs(r - or) === 2 && Math.abs(c - oc) === 1));

      if (r === or || c === oc || reg === oreg || sameDiag || knight) {
        diags.push({
          code: knight ? "anti_knight_conflict" : "peer_conflict",
          message: `Cells R${r + 1}C${c + 1} and R${or + 1}C${oc + 1} both hold ${v}`,
          cell_indices: [idx, other],
        });
      }
    }
  }

  for (const thermo of spec.thermometers) {
    for (let i = 0; i < thermo.cells.length; i++) {
      const a = thermo.cells[i];
      const value = grid[a] ?? 0;
      if (value <= 0) continue;
      const lower = i + 1;
      const upper = size - (thermo.cells.length - 1 - i);
      if (value < lower || value > upper) {
        diags.push({
          code: "thermometer_violation",
          message: `Thermometer ${thermo.id} position ${i + 1} requires ${lower}–${upper}, not ${value}`,
          cell_indices: [a],
          constraint_id: thermo.id,
        });
      }
      for (let j = i + 1; j < thermo.cells.length; j++) {
        const b = thermo.cells[j];
        const later = grid[b] ?? 0;
        if (later > 0 && later - value < j - i) {
          diags.push({
            code: "thermometer_violation",
            message: `Thermometer ${thermo.id} requires at least ${j - i} increase between ${value} and ${later}`,
            cell_indices: [a, b],
            constraint_id: thermo.id,
          });
        }
      }
    }
  }

  for (const cage of spec.killer_cages) {
    let sum = 0;
    let filled = 0;
    const seen = new Set<number>();
    for (const c of cage.cells) {
      const v = grid[c] ?? 0;
      if (v > 0) {
        filled++;
        sum += v;
        if (cage.distinct && seen.has(v)) {
          diags.push({
            code: "killer_duplicate",
            message: `Killer cage ${cage.id} repeats ${v}`,
            cell_indices: [...cage.cells],
            constraint_id: cage.id,
          });
        }
        seen.add(v);
      }
    }
    // Bound every unfilled cell by the smallest/largest remaining digits.
    // This is necessary, not sufficient, because row/column restrictions
    // may further narrow the cage. Never mark a merely possible sum invalid.
    const remaining = cage.cells.length - filled;
    let minRemaining = remaining;
    let maxRemaining = remaining * size;
    let impossible = false;
    if (cage.distinct) {
      const available = Array.from({ length: size }, (_, i) => i + 1)
        .filter(digit => !seen.has(digit));
      impossible = remaining > available.length;
      if (!impossible) {
        minRemaining = available.slice(0, remaining).reduce((a, b) => a + b, 0);
        maxRemaining = remaining === 0 ? 0 :
          available.slice(-remaining).reduce((a, b) => a + b, 0);
      }
    }
    if (impossible || sum + minRemaining > cage.target || sum + maxRemaining < cage.target) {
      diags.push({
        code: "killer_sum_mismatch",
        message: `Killer cage ${cage.id} cannot reach target ${cage.target} from filled sum ${sum}`,
        cell_indices: [...cage.cells],
        constraint_id: cage.id,
      });
    }
  }

  return diags;
}

/**
 * Enumerates all sorted combinations of `length` distinct digits in `1..size` summing to `target`.
 */
export function computeKillerCombinations(
  size: number,
  length: number,
  target: number,
  distinct = true
): number[][] {
  if (length <= 0 || length > 8 || size > 25) return [];
  const results: number[][] = [];
  const curr: number[] = [];

  function dfs(startDigit: number, remLen: number, remSum: number) {
    if (results.length >= 120) return;
    if (remLen === 0) {
      if (remSum === 0) results.push([...curr]);
      return;
    }
    for (let d = startDigit; d <= size; d++) {
      if (d > remSum) break;
      curr.push(d);
      dfs(distinct ? d + 1 : d, remLen - 1, remSum - d);
      curr.pop();
    }
  }

  dfs(1, length, target);
  return results;
}
