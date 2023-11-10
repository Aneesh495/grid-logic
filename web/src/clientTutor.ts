import { buildClientHouses, validateClientSpec } from "./clientSolver";
import { getRegionOfCell, symbolToLabel } from "./formats";
import type {
  BifurcationAdvice,
  CandidateElimination,
  DeductionStep,
  InferenceLink,
  PuzzleSpec,
  TutorReport,
  TutorStepResponse,
} from "./types";
import { computeKillerCombinations, computePencilMarks } from "./validation";

function cellLabel(cell: number, size: number): string {
  const r = Math.floor(cell / size) + 1;
  const c = (cell % size) + 1;
  return `R${r}C${c}`;
}

function buildCandidateMap(
  spec: PuzzleSpec,
  grid: number[],
  eliminations: [number, number][]
): Set<number>[] {
  const base = computePencilMarks(spec, grid);
  const map = base.map((arr) => new Set<number>(arr));
  for (const [cell, sym] of eliminations) {
    if (cell >= 0 && cell < map.length && (grid[cell] ?? 0) === 0) {
      map[cell].delete(sym);
    }
  }
  return map;
}

function findNakedSingle(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;
  for (let cell = 0; cell < cands.length; cell++) {
    if ((grid[cell] ?? 0) > 0) continue;
    if (cands[cell].size === 1) {
      const sym = cands[cell].values().next().value!;
      return {
        step_index: stepIndex,
        technique: "Naked Single",
        tier: "Tier 1 Basic",
        weight: 10,
        placements: [{ cell, symbol: sym }],
        eliminations: [],
        highlight_cells: [cell],
        highlight_houses: [],
        links: [],
        explanation: `${cellLabel(cell, size)} has only candidate ${symbolToLabel(sym, size)} remaining after peer eliminations.`,
      };
    }
  }
  return null;
}

function findHiddenSingle(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;
  const houses = buildClientHouses(spec);
  for (const house of houses) {
    for (let sym = 1; sym <= size; sym++) {
      const alreadyPlaced = house.cells.some((c) => grid[c] === sym);
      if (alreadyPlaced) continue;
      const holders: number[] = [];
      for (const c of house.cells) {
        if ((grid[c] ?? 0) === 0 && cands[c].has(sym)) {
          holders.push(c);
        }
      }
      if (holders.length === 1) {
        const cell = holders[0];
        return {
          step_index: stepIndex,
          technique: "Hidden Single",
          tier: "Tier 1 Basic",
          weight: 14,
          placements: [{ cell, symbol: sym }],
          eliminations: [],
          highlight_cells: [cell],
          highlight_houses: [house.name],
          links: [],
          explanation: `In ${house.name}, digit ${symbolToLabel(sym, size)} fits only at ${cellLabel(cell, size)}.`,
        };
      }
    }
  }
  return null;
}

function findPointingTuple(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;
  const total = size * size;
  const regionCells: number[][] = Array.from({ length: size }, () => []);
  for (let i = 0; i < total; i++) {
    const reg = getRegionOfCell(spec, i);
    if (reg >= 0 && reg < size) regionCells[reg].push(i);
  }

  for (let reg = 0; reg < size; reg++) {
    for (let sym = 1; sym <= size; sym++) {
      const holders = regionCells[reg].filter(
        (c) => (grid[c] ?? 0) === 0 && cands[c].has(sym)
      );
      if (holders.length < 2) continue;
      const rows = new Set(holders.map((c) => Math.floor(c / size)));
      if (rows.size === 1) {
        const targetRow = rows.values().next().value!;
        const eliminations: CandidateElimination[] = [];
        for (let col = 0; col < size; col++) {
          const idx = targetRow * size + col;
          if (getRegionOfCell(spec, idx) !== reg && (grid[idx] ?? 0) === 0 && cands[idx].has(sym)) {
            eliminations.push({ cell: idx, symbol: sym });
          }
        }
        if (eliminations.length > 0) {
          return {
            step_index: stepIndex,
            technique: "Pointing Tuple",
            tier: "Tier 2 Intersection",
            weight: 26,
            placements: [],
            eliminations,
            highlight_cells: holders,
            highlight_houses: [`Region ${reg + 1}`, `Row ${targetRow + 1}`],
            links: [],
            explanation: `In Region ${reg + 1}, candidates for ${symbolToLabel(sym, size)} lie exclusively on Row ${targetRow + 1}, eliminating it from other cells in that row.`,
          };
        }
      }

      const cols = new Set(holders.map((c) => c % size));
      if (cols.size === 1) {
        const targetCol = cols.values().next().value!;
        const eliminations: CandidateElimination[] = [];
        for (let row = 0; row < size; row++) {
          const idx = row * size + targetCol;
          if (getRegionOfCell(spec, idx) !== reg && (grid[idx] ?? 0) === 0 && cands[idx].has(sym)) {
            eliminations.push({ cell: idx, symbol: sym });
          }
        }
        if (eliminations.length > 0) {
          return {
            step_index: stepIndex,
            technique: "Pointing Tuple",
            tier: "Tier 2 Intersection",
            weight: 26,
            placements: [],
            eliminations,
            highlight_cells: holders,
            highlight_houses: [`Region ${reg + 1}`, `Col ${targetCol + 1}`],
            links: [],
            explanation: `In Region ${reg + 1}, candidates for ${symbolToLabel(sym, size)} lie exclusively on Col ${targetCol + 1}, eliminating it from other cells in that column.`,
          };
        }
      }
    }
  }
  return null;
}

function findClaimingLine(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;
  const houses = buildClientHouses(spec).filter(
    (h) => h.name.startsWith("Row ") || h.name.startsWith("Col ")
  );

  for (const house of houses) {
    for (let sym = 1; sym <= size; sym++) {
      const holders = house.cells.filter((c) => (grid[c] ?? 0) === 0 && cands[c].has(sym));
      if (holders.length < 2) continue;
      const regs = new Set(holders.map((c) => getRegionOfCell(spec, c)));
      if (regs.size === 1) {
        const reg = regs.values().next().value!;
        const eliminations: CandidateElimination[] = [];
        for (let idx = 0; idx < size * size; idx++) {
          if (
            getRegionOfCell(spec, idx) === reg &&
            !house.cells.includes(idx) &&
            (grid[idx] ?? 0) === 0 &&
            cands[idx].has(sym)
          ) {
            eliminations.push({ cell: idx, symbol: sym });
          }
        }
        if (eliminations.length > 0) {
          return {
            step_index: stepIndex,
            technique: "Claiming / Box-Line Reduction",
            tier: "Tier 2 Intersection",
            weight: 28,
            placements: [],
            eliminations,
            highlight_cells: holders,
            highlight_houses: [house.name, `Region ${reg + 1}`],
            links: [],
            explanation: `All candidates for ${symbolToLabel(sym, size)} in ${house.name} belong to Region ${reg + 1}, eliminating ${symbolToLabel(sym, size)} elsewhere in Region ${reg + 1}.`,
          };
        }
      }
    }
  }
  return null;
}

function findNakedPair(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;
  const houses = buildClientHouses(spec);
  for (const house of houses) {
    const bivalueCells = house.cells.filter(
      (c) => (grid[c] ?? 0) === 0 && cands[c].size === 2
    );
    for (let i = 0; i < bivalueCells.length; i++) {
      for (let j = i + 1; j < bivalueCells.length; j++) {
        const a = bivalueCells[i];
        const b = bivalueCells[j];
        const valsA = [...cands[a]];
        if (!cands[b].has(valsA[0]) || !cands[b].has(valsA[1])) continue;
        const eliminations: CandidateElimination[] = [];
        for (const other of house.cells) {
          if (other === a || other === b || (grid[other] ?? 0) > 0) continue;
          for (const sym of valsA) {
            if (cands[other].has(sym)) {
              eliminations.push({ cell: other, symbol: sym });
            }
          }
        }
        if (eliminations.length > 0) {
          return {
            step_index: stepIndex,
            technique: "Naked Pair",
            tier: "Tier 3 Subset",
            weight: 34,
            placements: [],
            eliminations,
            highlight_cells: [a, b],
            highlight_houses: [house.name],
            links: [],
            explanation: `${cellLabel(a, size)} and ${cellLabel(b, size)} form a naked pair {${valsA.map((v) => symbolToLabel(v, size)).join(", ")}} in ${house.name}.`,
          };
        }
      }
    }
  }
  return null;
}

function findHiddenPair(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;
  const houses = buildClientHouses(spec);
  for (const house of houses) {
    const symCells: Map<number, number[]> = new Map();
    for (let sym = 1; sym <= size; sym++) {
      const holders = house.cells.filter((c) => (grid[c] ?? 0) === 0 && cands[c].has(sym));
      if (holders.length === 2) symCells.set(sym, holders);
    }
    const syms = [...symCells.keys()];
    for (let i = 0; i < syms.length; i++) {
      for (let j = i + 1; j < syms.length; j++) {
        const s1 = syms[i];
        const s2 = syms[j];
        const h1 = symCells.get(s1)!;
        const h2 = symCells.get(s2)!;
        if (h1[0] !== h2[0] || h1[1] !== h2[1]) continue;
        const eliminations: CandidateElimination[] = [];
        for (const c of h1) {
          for (const candidate of cands[c]) {
            if (candidate !== s1 && candidate !== s2) {
              eliminations.push({ cell: c, symbol: candidate });
            }
          }
        }
        if (eliminations.length > 0) {
          return {
            step_index: stepIndex,
            technique: "Hidden Pair",
            tier: "Tier 3 Subset",
            weight: 38,
            placements: [],
            eliminations,
            highlight_cells: h1,
            highlight_houses: [house.name],
            links: [],
            explanation: `Digits ${symbolToLabel(s1, size)} and ${symbolToLabel(s2, size)} only appear in ${cellLabel(h1[0], size)} and ${cellLabel(h1[1], size)} within ${house.name}.`,
          };
        }
      }
    }
  }
  return null;
}

function findVariantBoundsStep(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[],
  stepIndex: number
): DeductionStep | null {
  const size = spec.dims.size;

  // Thermometer forward & backward monotonic tightening
  for (const thermo of spec.thermometers) {
    const eliminations: CandidateElimination[] = [];
    const links: InferenceLink[] = [];
    for (let i = 0; i + 1 < thermo.cells.length; i++) {
      const a = thermo.cells[i];
      const b = thermo.cells[i + 1];
      const minA = (grid[a] ?? 0) > 0 ? grid[a] : Math.min(...cands[a]);
      const maxB = (grid[b] ?? 0) > 0 ? grid[b] : Math.max(...cands[b]);
      if ((grid[a] ?? 0) === 0) {
        for (const v of cands[a]) {
          if (v >= maxB) eliminations.push({ cell: a, symbol: v });
        }
      }
      if ((grid[b] ?? 0) === 0) {
        for (const v of cands[b]) {
          if (v <= minA) eliminations.push({ cell: b, symbol: v });
        }
      }
      links.push({ from_cell: a, to_cell: b, symbol: 0, strong: true });
    }
    if (eliminations.length > 0) {
      return {
        step_index: stepIndex,
        technique: "Thermometer Bounds Propagation",
        tier: "Tier 5 Variant",
        weight: 30,
        placements: [],
        eliminations,
        highlight_cells: [...thermo.cells],
        highlight_houses: [`Thermo ${thermo.id}`],
        links,
        explanation: `Strict monotonic inequality along ${thermo.id} narrows endpoints beyond current bounds.`,
      };
    }
  }

  // Killer cage valid combination pruning
  for (const cage of spec.killer_cages) {
    if (cage.cells.length > 6 || size > 16) continue;
    let remainingSum = cage.target;
    const emptyCells: number[] = [];
    const fixedVals = new Set<number>();
    for (const c of cage.cells) {
      if ((grid[c] ?? 0) > 0) {
        remainingSum -= grid[c];
        fixedVals.add(grid[c]);
      } else {
        emptyCells.push(c);
      }
    }
    if (emptyCells.length === 0) continue;
    const combos = computeKillerCombinations(size, emptyCells.length, remainingSum, cage.distinct);
    const compatibleDigits = new Set<number>();
    for (const combo of combos) {
      if (cage.distinct && combo.some((v) => fixedVals.has(v))) continue;
      // Check if some assignment matches cell candidates (quick superset check)
      for (const v of combo) compatibleDigits.add(v);
    }
    const eliminations: CandidateElimination[] = [];
    for (const c of emptyCells) {
      for (const v of cands[c]) {
        if (!compatibleDigits.has(v)) {
          eliminations.push({ cell: c, symbol: v });
        }
      }
    }
    if (eliminations.length > 0) {
      return {
        step_index: stepIndex,
        technique: "Killer Cage Combination Pruning",
        tier: "Tier 5 Variant",
        weight: 35,
        placements: [],
        eliminations,
        highlight_cells: [...cage.cells],
        highlight_houses: [`Cage ${cage.id} (${cage.target})`],
        links: [],
        explanation: `No valid sum decomposition for Killer cage ${cage.id} (target ${cage.target}) supports the eliminated candidate(s).`,
      };
    }
  }

  return null;
}

function pickBifurcationAdvice(
  spec: PuzzleSpec,
  grid: number[],
  cands: Set<number>[]
): BifurcationAdvice | null {
  const size = spec.dims.size;
  let bestCell = -1;
  let bestSize = size + 1;
  for (let i = 0; i < grid.length; i++) {
    if ((grid[i] ?? 0) === 0 && cands[i].size < bestSize) {
      bestSize = cands[i].size;
      bestCell = i;
    }
  }
  if (bestCell === -1) return null;
  return {
    recommended_cell: bestCell,
    cell_label: cellLabel(bestCell, size),
    candidates: [...cands[bestCell]].sort((a, b) => a - b),
    reason: `No local deterministic pattern applies; ${cellLabel(bestCell, size)} has the smallest candidate set (${cands[bestCell].size}).`,
  };
}

/**
 * Pure TypeScript offline next-deduction advisor using only local propositions (no solution peeking).
 */
export function nextClientTutorStep(params: {
  spec: PuzzleSpec;
  currentGrid: number[];
  userEliminations: [number, number][];
  stepIndex: number;
}): TutorStepResponse {
  const validation = validateClientSpec(params.spec);
  if (!validation.valid) {
    return {
      valid: false,
      solved: false,
      error: validation.diagnostics[0]?.message ?? "Invalid puzzle specification",
    };
  }

  const remaining = params.currentGrid.filter((v) => v === 0).length;
  if (remaining === 0) {
    return { valid: true, solved: true, step: null, bifurcation: null };
  }

  const cands = buildCandidateMap(params.spec, params.currentGrid, params.userEliminations);
  for (let i = 0; i < params.currentGrid.length; i++) {
    if ((params.currentGrid[i] ?? 0) === 0 && cands[i].size === 0) {
      return {
        valid: false,
        solved: false,
        error: `Contradiction: ${cellLabel(i, params.spec.dims.size)} has 0 candidates`,
      };
    }
  }

  const finders = [
    findNakedSingle,
    findHiddenSingle,
    findVariantBoundsStep,
    findPointingTuple,
    findClaimingLine,
    findNakedPair,
    findHiddenPair,
  ];

  for (const fn of finders) {
    const step = fn(params.spec, params.currentGrid, cands, params.stepIndex);
    if (step) {
      return { valid: true, solved: false, step, bifurcation: null };
    }
  }

  return {
    valid: true,
    solved: false,
    step: null,
    bifurcation: pickBifurcationAdvice(params.spec, params.currentGrid, cands),
  };
}

/**
 * Runs the offline local-logic tutor iteratively to produce a full trace up to solvability or bifurcation.
 */
export function solveClientTutor(spec: PuzzleSpec, maxSteps = 250): TutorReport {
  const grid = [...spec.givens];
  const eliminations: [number, number][] = [];
  const steps: DeductionStep[] = [];
  const techniqueCounts: Record<string, number> = {};
  let totalWeight = 0;
  let maxTier = "Tier 1 Basic";
  let maxTechnique: string | null = null;

  for (let idx = 1; idx <= maxSteps; idx++) {
    const resp = nextClientTutorStep({
      spec,
      currentGrid: grid,
      userEliminations: eliminations,
      stepIndex: idx,
    });
    if (!resp.valid) {
      return {
        status: "contradiction",
        steps,
        max_tier: maxTier,
        max_technique: maxTechnique,
        total_weight: totalWeight,
        technique_counts: techniqueCounts,
        final_grid: grid,
        remaining_unassigned: grid.filter((v) => v === 0).length,
        bifurcation: null,
      };
    }
    if (resp.solved) {
      return {
        status: "solved",
        steps,
        max_tier: maxTier,
        max_technique: maxTechnique,
        total_weight: totalWeight,
        technique_counts: techniqueCounts,
        final_grid: grid,
        remaining_unassigned: 0,
        bifurcation: null,
      };
    }
    if (resp.step) {
      steps.push(resp.step);
      totalWeight += resp.step.weight;
      techniqueCounts[resp.step.technique] =
        (techniqueCounts[resp.step.technique] ?? 0) + 1;
      maxTier = resp.step.tier;
      maxTechnique = resp.step.technique;
      for (const p of resp.step.placements) {
        grid[p.cell] = p.symbol;
      }
      for (const e of resp.step.eliminations) {
        eliminations.push([e.cell, e.symbol]);
      }
      continue;
    }
    return {
      status: "bifurcation_required",
      steps,
      max_tier: maxTier,
      max_technique: maxTechnique,
      total_weight: totalWeight,
      technique_counts: techniqueCounts,
      final_grid: grid,
      remaining_unassigned: grid.filter((v) => v === 0).length,
      bifurcation: resp.bifurcation ?? null,
    };
  }

  return {
    status: "progress_made",
    steps,
    max_tier: maxTier,
    max_technique: maxTechnique,
    total_weight: totalWeight,
    technique_counts: techniqueCounts,
    final_grid: grid,
    remaining_unassigned: grid.filter((v) => v === 0).length,
    bifurcation: null,
  };
}
