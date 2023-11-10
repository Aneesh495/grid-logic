import { getKnightPeers, getRegionOfCell } from "./formats";
import type {
  PuzzleSpec,
  SolveApiResponse,
  SolveStatus,
  TypedCertificate,
  ValidationDiagnostic,
  ValidationReport,
  VerificationVerdict,
} from "./types";

export interface ClientSolveOptions {
  limit?: number;
  maxNodes?: number;
  maxTimeMs?: number;
}

export interface HouseGroup {
  name: string;
  cells: number[];
}

/**
 * Builds all peer houses (rows, columns, regions, optional main/anti diagonals) for `spec`.
 */
export function buildClientHouses(spec: PuzzleSpec): HouseGroup[] {
  const size = spec.dims.size;
  const houses: HouseGroup[] = [];

  for (let r = 0; r < size; r++) {
    const cells: number[] = [];
    for (let c = 0; c < size; c++) cells.push(r * size + c);
    houses.push({ name: `Row ${r + 1}`, cells });
  }

  for (let c = 0; c < size; c++) {
    const cells: number[] = [];
    for (let r = 0; r < size; r++) cells.push(r * size + c);
    houses.push({ name: `Col ${c + 1}`, cells });
  }

  const regBuckets: number[][] = Array.from({ length: size }, () => []);
  for (let idx = 0; idx < size * size; idx++) {
    const reg = getRegionOfCell(spec, idx);
    if (reg >= 0 && reg < size) {
      regBuckets[reg].push(idx);
    }
  }
  for (let reg = 0; reg < size; reg++) {
    houses.push({ name: `Region ${reg + 1}`, cells: regBuckets[reg] });
  }

  if (spec.variants.diagonal) {
    const mainDiag: number[] = [];
    const antiDiag: number[] = [];
    for (let i = 0; i < size; i++) {
      mainDiag.push(i * size + i);
      antiDiag.push(i * size + (size - 1 - i));
    }
    houses.push({ name: "Main Diagonal", cells: mainDiag });
    houses.push({ name: "Anti Diagonal", cells: antiDiag });
  }

  return houses;
}

/**
 * Validates static structural, rule-plugin, and given-consistency invariants client-side.
 */
export function validateClientSpec(spec: PuzzleSpec): ValidationReport {
  const diagnostics: ValidationDiagnostic[] = [];
  const warnings: string[] = [];
  const size = spec.dims.size;

  if (size < 2 || size > spec.profile.max_size) {
    diagnostics.push({
      code: "invalid_dimensions",
      message: `Grid size ${size} is outside active profile limit [2, ${spec.profile.max_size}]`,
      cell_indices: [],
    });
  }

  if (spec.givens.length !== size * size) {
    diagnostics.push({
      code: "invalid_dimensions",
      message: `Expected ${size * size} givens entries, found ${spec.givens.length}`,
      cell_indices: [],
    });
  }

  if (spec.dims.layout.kind === "rectangular") {
    const { block_rows, block_cols } = spec.dims.layout;
    if (block_rows <= 0 || block_cols <= 0 || block_rows * block_cols !== size) {
      diagnostics.push({
        code: "block_product_mismatch",
        message: `Block dimensions ${block_rows}x${block_cols} do not multiply to ${size}`,
        cell_indices: [],
      });
    }
  } else {
    const counts = new Array<number>(size).fill(0);
    for (const reg of spec.dims.layout.regions) {
      if (reg >= 0 && reg < size) counts[reg]++;
    }
    for (let r = 0; r < size; r++) {
      if (counts[r] !== size) {
        diagnostics.push({
          code: "jigsaw_region_size_invalid",
          message: `Jigsaw region ${r + 1} has ${counts[r]} cells instead of ${size}`,
          cell_indices: [],
        });
      }
    }
  }

  for (let idx = 0; idx < spec.givens.length; idx++) {
    const v = spec.givens[idx];
    if (v < 0 || v > size) {
      diagnostics.push({
        code: "illegal_symbol",
        message: `Cell ${idx} holds out-of-range symbol ${v}`,
        cell_indices: [idx],
      });
    }
  }

  const houses = buildClientHouses(spec);
  for (const h of houses) {
    const seen = new Map<number, number>();
    for (const c of h.cells) {
      const v = spec.givens[c] ?? 0;
      if (v <= 0) continue;
      if (seen.has(v)) {
        diagnostics.push({
          code: "duplicate_given_in_house",
          message: `${h.name} repeats given ${v}`,
          cell_indices: [seen.get(v)!, c],
          constraint_id: h.name,
        });
      } else {
        seen.set(v, c);
      }
    }
  }

  if (spec.variants.anti_knight) {
    for (let idx = 0; idx < spec.givens.length; idx++) {
      const v = spec.givens[idx];
      if (v <= 0) continue;
      for (const peer of getKnightPeers(size, idx)) {
        if (peer > idx && spec.givens[peer] === v) {
          diagnostics.push({
            code: "duplicate_given_anti_knight",
            message: `Knight-move cells ${idx} and ${peer} both contain given ${v}`,
            cell_indices: [idx, peer],
          });
        }
      }
    }
  }

  const cageUsed = new Set<number>();
  for (const cage of spec.killer_cages) {
    if (cage.cells.length === 0) {
      diagnostics.push({
        code: "killer_empty_cage",
        message: `Killer cage ${cage.id} has zero cells`,
        cell_indices: [],
        constraint_id: cage.id,
      });
      continue;
    }
    const minSum = cage.distinct
      ? (cage.cells.length * (cage.cells.length + 1)) / 2
      : cage.cells.length;
    const maxSum = cage.distinct
      ? (cage.cells.length * (2 * size - cage.cells.length + 1)) / 2
      : cage.cells.length * size;
    if (cage.target < minSum || cage.target > maxSum) {
      diagnostics.push({
        code: "killer_impossible_sum",
        message: `Killer cage ${cage.id} target ${cage.target} outside [${minSum}, ${maxSum}]`,
        cell_indices: [...cage.cells],
        constraint_id: cage.id,
      });
    }
    for (const c of cage.cells) {
      if (!spec.allow_overlapping_cages && cageUsed.has(c)) {
        diagnostics.push({
          code: "killer_overlapping_cages",
          message: `Cell ${c} appears in multiple killer cages while overlap is disabled`,
          cell_indices: [c],
          constraint_id: cage.id,
        });
      }
      cageUsed.add(c);
    }
  }

  for (const t of spec.thermometers) {
    if (t.cells.length < 2) {
      diagnostics.push({
        code: "thermometer_too_short",
        message: `Thermometer ${t.id} needs at least 2 cells`,
        cell_indices: [...t.cells],
        constraint_id: t.id,
      });
    }
    if (t.cells.length > size) {
      diagnostics.push({
        code: "thermometer_exceeds_alphabet",
        message: `Thermometer ${t.id} length ${t.cells.length} exceeds alphabet size ${size}`,
        cell_indices: [...t.cells],
        constraint_id: t.id,
      });
    }
  }

  for (const arrow of spec.arrows) {
    if (arrow.bulb_cells.length < 1 || arrow.bulb_cells.length > 2) {
      diagnostics.push({
        code: "arrow_invalid_bulb_size",
        message: `Arrow ${arrow.id} bulb must contain 1 or 2 cells`,
        cell_indices: [...arrow.bulb_cells],
        constraint_id: arrow.id,
      });
    }
    if (arrow.shaft_cells.length === 0) {
      diagnostics.push({
        code: "arrow_empty_shaft",
        message: `Arrow ${arrow.id} has an empty shaft`,
        cell_indices: [],
        constraint_id: arrow.id,
      });
    }
  }

  if (size > 25) {
    warnings.push("Extended grid size uses bounded arithmetic reasoning.");
  }

  return {
    valid: diagnostics.length === 0,
    diagnostics,
    warnings,
  };
}

/**
 * Checks a complete solution grid offline against every active rule plugin.
 */
export function verifyClientSolution(
  spec: PuzzleSpec,
  grid: number[]
): VerificationVerdict {
  const size = spec.dims.size;
  const errors: string[] = [];
  if (grid.length !== size * size) {
    return {
      accepted: false,
      reason: `Solution length ${grid.length} != ${size * size}`,
      checked_oracle_replay: true,
      errors: [`Expected ${size * size} cells`],
    };
  }

  for (let i = 0; i < grid.length; i++) {
    const v = grid[i];
    if (v < 1 || v > size) {
      errors.push(`Cell ${i} value ${v} out of range 1..${size}`);
      break;
    }
    if ((spec.givens[i] ?? 0) > 0 && spec.givens[i] !== v) {
      errors.push(`Cell ${i} value ${v} contradicts given ${spec.givens[i]}`);
      break;
    }
  }

  for (const h of buildClientHouses(spec)) {
    const seen = new Set<number>();
    for (const c of h.cells) {
      if (seen.has(grid[c])) {
        errors.push(`${h.name} repeats ${grid[c]}`);
        break;
      }
      seen.add(grid[c]);
    }
    if (errors.length > 0) break;
  }

  if (errors.length === 0 && spec.variants.anti_knight) {
    for (let i = 0; i < grid.length; i++) {
      for (const peer of getKnightPeers(size, i)) {
        if (grid[peer] === grid[i]) {
          errors.push(`Anti-knight conflict between cells ${i} and ${peer}`);
          break;
        }
      }
      if (errors.length > 0) break;
    }
  }

  if (errors.length === 0) {
    for (const cage of spec.killer_cages) {
      let sum = 0;
      const seen = new Set<number>();
      for (const c of cage.cells) {
        sum += grid[c];
        if (cage.distinct && seen.has(grid[c])) {
          errors.push(`Killer cage ${cage.id} duplicates ${grid[c]}`);
          break;
        }
        seen.add(grid[c]);
      }
      if (sum !== cage.target) {
        errors.push(`Killer cage ${cage.id} sums to ${sum}, expected ${cage.target}`);
      }
      if (errors.length > 0) break;
    }
  }

  if (errors.length === 0) {
    for (const t of spec.thermometers) {
      for (let i = 0; i + 1 < t.cells.length; i++) {
        if (grid[t.cells[i]] >= grid[t.cells[i + 1]]) {
          errors.push(`Thermometer ${t.id} fails strict increase at step ${i}`);
          break;
        }
      }
      if (errors.length > 0) break;
    }
  }

  if (errors.length === 0) {
    for (const arrow of spec.arrows) {
      const base = arrow.base_size_pill ? size : 10;
      const bulbVal =
        arrow.bulb_cells.length === 1
          ? grid[arrow.bulb_cells[0]]
          : base * grid[arrow.bulb_cells[0]] + grid[arrow.bulb_cells[1]];
      const shaftSum = arrow.shaft_cells.reduce((acc, c) => acc + grid[c], 0);
      if (bulbVal !== shaftSum) {
        errors.push(`Arrow ${arrow.id} bulb=${bulbVal} != shaft=${shaftSum}`);
        break;
      }
    }
  }

  return {
    accepted: errors.length === 0,
    reason: errors.length === 0 ? "Client oracle verified all constraints" : errors[0],
    checked_oracle_replay: true,
    errors,
  };
}

interface InternalSolverState {
  domains: Set<number>[];
  values: number[];
}

function cloneState(s: InternalSolverState): InternalSolverState {
  return {
    domains: s.domains.map((d) => new Set(d)),
    values: [...s.values],
  };
}

/**
 * Pure TypeScript offline MRV + constraint-propagation exact solver fallback.
 */
export function solveClientPuzzle(
  spec: PuzzleSpec,
  options: ClientSolveOptions = {}
): SolveApiResponse {
  const startMs = Date.now();
  const limit = Math.max(1, options.limit ?? 2);
  const maxNodes = options.maxNodes ?? 200_000;
  const maxTimeMs = options.maxTimeMs ?? 2_500;

  const validation = validateClientSpec(spec);
  if (!validation.valid) {
    return {
      status: "invalid_spec",
      validation,
      certificates: [],
      verifier_verdicts: [],
      elapsed_ms: Date.now() - startMs,
      nodes: 0,
      conflicts: 0,
    };
  }

  const size = spec.dims.size;
  const total = size * size;
  const houses = buildClientHouses(spec);
  const peers: number[][] = Array.from({ length: total }, () => []);
  const peerSets: Set<number>[] = Array.from({ length: total }, () => new Set());

  for (const h of houses) {
    for (const a of h.cells) {
      for (const b of h.cells) {
        if (a !== b) peerSets[a].add(b);
      }
    }
  }
  if (spec.variants.anti_knight) {
    for (let idx = 0; idx < total; idx++) {
      for (const kp of getKnightPeers(size, idx)) {
        peerSets[idx].add(kp);
      }
    }
  }
  for (let i = 0; i < total; i++) {
    peers[i] = [...peerSets[i]];
  }

  const state: InternalSolverState = {
    domains: Array.from({ length: total }, (_, idx) => {
      const g = spec.givens[idx] ?? 0;
      if (g > 0) return new Set([g]);
      const full = new Set<number>();
      for (let d = 1; d <= size; d++) full.add(d);
      return full;
    }),
    values: [...spec.givens],
  };

  let nodes = 0;
  let conflicts = 0;
  let budgetHit = false;
  const solutions: number[][] = [];

  function propagate(st: InternalSolverState): boolean {
    let changed = true;
    while (changed) {
      changed = false;

      // Singleton assignments & peer elimination
      for (let idx = 0; idx < total; idx++) {
        const dom = st.domains[idx];
        if (dom.size === 0) return false;
        if (dom.size === 1) {
          const val = dom.values().next().value!;
          if (st.values[idx] === 0) {
            st.values[idx] = val;
            changed = true;
          }
          for (const p of peers[idx]) {
            if (st.domains[p].delete(val)) {
              if (st.domains[p].size === 0) return false;
              changed = true;
            }
          }
        }
      }

      // Hidden singles per house
      for (const h of houses) {
        for (let d = 1; d <= size; d++) {
          let holder = -1;
          let count = 0;
          for (const c of h.cells) {
            if (st.domains[c].has(d)) {
              holder = c;
              count++;
              if (count > 1) break;
            }
          }
          if (count === 0) return false;
          if (count === 1 && st.domains[holder].size > 1) {
            st.domains[holder] = new Set([d]);
            st.values[holder] = d;
            changed = true;
          }
        }
      }

      // Thermometer monotonicity bounds
      for (const thermo of spec.thermometers) {
        for (let i = 0; i + 1 < thermo.cells.length; i++) {
          const a = thermo.cells[i];
          const b = thermo.cells[i + 1];
          const minA = Math.min(...st.domains[a]);
          const maxB = Math.max(...st.domains[b]);
          for (const v of [...st.domains[a]]) {
            if (v >= maxB) {
              st.domains[a].delete(v);
              changed = true;
            }
          }
          for (const v of [...st.domains[b]]) {
            if (v <= minA) {
              st.domains[b].delete(v);
              changed = true;
            }
          }
          if (st.domains[a].size === 0 || st.domains[b].size === 0) return false;
        }
      }

      // Killer cage sum & distinctness bounds
      for (const cage of spec.killer_cages) {
        let minPossible = 0;
        let maxPossible = 0;
        for (const c of cage.cells) {
          let mn = size + 1;
          let mx = 0;
          for (const v of st.domains[c]) {
            if (v < mn) mn = v;
            if (v > mx) mx = v;
          }
          minPossible += mn;
          maxPossible += mx;
        }
        if (cage.target < minPossible || cage.target > maxPossible) return false;

        if (cage.distinct) {
          for (const c of cage.cells) {
            if (st.domains[c].size === 1) {
              const chosen = st.domains[c].values().next().value!;
              for (const other of cage.cells) {
                if (other !== c && st.domains[other].delete(chosen)) {
                  if (st.domains[other].size === 0) return false;
                  changed = true;
                }
              }
            }
          }
        }

        // Prune infeasible individual values using remaining min/max bounds
        for (const c of cage.cells) {
          let restMin = 0;
          let restMax = 0;
          for (const other of cage.cells) {
            if (other === c) continue;
            let mn = size + 1;
            let mx = 0;
            for (const v of st.domains[other]) {
              if (v < mn) mn = v;
              if (v > mx) mx = v;
            }
            restMin += mn;
            restMax += mx;
          }
          for (const v of [...st.domains[c]]) {
            if (v + restMin > cage.target || v + restMax < cage.target) {
              st.domains[c].delete(v);
              changed = true;
            }
          }
          if (st.domains[c].size === 0) return false;
        }
      }

      // Arrow sum bounds
      for (const arrow of spec.arrows) {
        const base = arrow.base_size_pill ? size : 10;
        let minBulb = 0;
        let maxBulb = 0;
        if (arrow.bulb_cells.length === 1) {
          const b0 = st.domains[arrow.bulb_cells[0]];
          minBulb = Math.min(...b0);
          maxBulb = Math.max(...b0);
        } else {
          const b0 = st.domains[arrow.bulb_cells[0]];
          const b1 = st.domains[arrow.bulb_cells[1]];
          minBulb = base * Math.min(...b0) + Math.min(...b1);
          maxBulb = base * Math.max(...b0) + Math.max(...b1);
        }
        let minShaft = 0;
        let maxShaft = 0;
        for (const sc of arrow.shaft_cells) {
          minShaft += Math.min(...st.domains[sc]);
          maxShaft += Math.max(...st.domains[sc]);
        }
        if (maxBulb < minShaft || minBulb > maxShaft) return false;
      }
    }
    return true;
  }

  function search(st: InternalSolverState) {
    if (solutions.length >= limit || budgetHit) return;
    if (nodes >= maxNodes || Date.now() - startMs >= maxTimeMs) {
      budgetHit = true;
      return;
    }
    nodes++;

    if (!propagate(st)) {
      conflicts++;
      return;
    }

    // Find unassigned cell with smallest domain (MRV)
    let bestCell = -1;
    let bestLen = size + 1;
    for (let i = 0; i < total; i++) {
      const sz = st.domains[i].size;
      if (sz > 1 && sz < bestLen) {
        bestLen = sz;
        bestCell = i;
        if (bestLen === 2) break;
      }
    }

    if (bestCell === -1) {
      const candidate = [...st.values];
      const check = verifyClientSolution(spec, candidate);
      if (check.accepted) {
        solutions.push(candidate);
      } else {
        conflicts++;
      }
      return;
    }

    for (const val of [...st.domains[bestCell]].sort((a, b) => a - b)) {
      if (solutions.length >= limit || budgetHit) return;
      const next = cloneState(st);
      next.domains[bestCell] = new Set([val]);
      next.values[bestCell] = val;
      search(next);
    }
  }

  search(state);

  let status: SolveStatus;
  if (budgetHit) {
    status = "budget_exceeded";
  } else if (solutions.length === 0) {
    status = "unsat";
  } else if (solutions.length === 1 && limit >= 2) {
    status = "unique";
  } else {
    status = solutions.length > 1 ? "multiple" : "unique";
  }

  const certificates: TypedCertificate[] = [];
  const verdicts: VerificationVerdict[] = [];
  const puzzleHash = `client-${spec.dims.size}x${spec.dims.size}`;

  if (solutions.length > 0) {
    verdicts.push(verifyClientSolution(spec, solutions[0]));
    certificates.push({
      certificate_kind: limit >= 2 && solutions.length === 1 && !budgetHit ? "uniqueness" : "existence",
      puzzle_hash: puzzleHash,
      backend: "client_mrv_offline",
      solution: solutions[0],
    });
    certificates.push({
      certificate_kind: "count",
      puzzle_hash: puzzleHash,
      backend: "client_mrv_offline",
      count: solutions.length,
      limit,
      exhaustive: !budgetHit && solutions.length < limit,
      witnesses: solutions,
    });
  } else if (!budgetHit) {
    certificates.push({
      certificate_kind: "unsat",
      puzzle_hash: puzzleHash,
      backend: "client_mrv_offline",
    });
  } else {
    certificates.push({
      certificate_kind: "unresolved",
      puzzle_hash: puzzleHash,
      backend: "client_mrv_offline",
      reason: "Client offline solver budget reached",
      partial_witnesses: solutions,
    });
  }

  return {
    status,
    validation,
    certificates,
    verifier_verdicts: verdicts,
    elapsed_ms: Date.now() - startMs,
    nodes,
    conflicts,
  };
}
