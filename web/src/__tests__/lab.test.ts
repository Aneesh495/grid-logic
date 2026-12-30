import { describe, expect, it } from "vitest";
import {
  createEmptySpec,
  formatCompactGrid,
  getKnightPeers,
  parseCompactIntoSpec,
} from "../formats";
import {
  createInitialHistory,
  jumpToHistoryNode,
  pushHistoryBranch,
  stepRedo,
  stepUndo,
} from "../history";

import { solveClientPuzzle, validateClientSpec, verifyClientSolution } from "../clientSolver";
import { nextClientTutorStep, solveClientTutor } from "../clientTutor";
import { buildClientSvg } from "../svgGenerator";
import {
  computeKillerCombinations,
  computePencilMarks,
  findGridConflicts,
} from "../validation";

describe("Branching history and puzzle codecs", () => {
  it("supports branching undo, redo, and ancestor jump", () => {
    const spec = createEmptySpec(3, 3);
    let h = createInitialHistory(spec, "Root");
    const grid1 = [...spec.givens];
    grid1[0] = 5;
    h = pushHistoryBranch(h, "Move A", spec, grid1, Array.from({ length: 81 }, () => []), []);
    expect(h.nodes[h.activeId].playGrid[0]).toBe(5);

    h = stepUndo(h);
    expect(h.activeId).toBe(h.rootId);

    const grid2 = [...spec.givens];
    grid2[0] = 7;
    h = pushHistoryBranch(h, "Branch B", spec, grid2, Array.from({ length: 81 }, () => []), []);
    expect(h.nodes[h.rootId].childrenIds.length).toBe(2);

    h = jumpToHistoryNode(h, h.nodes[h.rootId].childrenIds[0]);
    expect(h.nodes[h.activeId].playGrid[0]).toBe(5);

    h = stepUndo(h);
    h = stepRedo(h);
    expect(h.nodes[h.activeId].label).toBe("Branch B");
  });

  it("reports an incomplete JSON puzzle before replacing the current grid", () => {
    const base = createEmptySpec(2, 2);
    const valid = JSON.stringify(base);
    expect(parseCompactIntoSpec(valid, base)).toEqual(base);
    expect(() => parseCompactIntoSpec('{"dims":{},"givens":[]}', base))
      .toThrow("Invalid JSON puzzle specification");
    const { variants: _variants, ...withoutVariants } = base;
    expect(() => parseCompactIntoSpec(JSON.stringify(withoutVariants), base))
      .toThrow("Invalid JSON puzzle specification");
  });

  it("rejects malformed JSON given values before changing the puzzle", () => {
    const base = createEmptySpec(2, 2);
    for (const invalid of [null, "2", false, -1, 5, 1.5]) {
      const givens = [...base.givens];
      expect(() => parseCompactIntoSpec(JSON.stringify({
        ...base, givens: [invalid, ...givens.slice(1)],
      }), base)).toThrow("Invalid JSON puzzle specification");
    }
    expect(parseCompactIntoSpec(JSON.stringify({
      ...base, givens: [4, ...base.givens.slice(1)],
    }), base).givens[0]).toBe(4);
  });

  it("round-trips compact 81-char grid and computes knight peers", () => {
    const base = createEmptySpec(3, 3);
    const s =
      "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    const parsed = parseCompactIntoSpec(s, base);
    expect(formatCompactGrid(parsed.givens, 9)).toBe(s);

    const peers = getKnightPeers(9, 40); // center cell (4,4)
    expect(peers.size).toBe(8);
  });

  it("computes pencil marks, conflicts, killer combos, and SVG export", () => {
    const base = createEmptySpec(2, 2);
    base.givens[0] = 1;
    base.givens[1] = 2;
    const notes = computePencilMarks(base, base.givens);
    expect(notes[2]).toEqual([3, 4]);

    const bad = [...base.givens];
    bad[2] = 1; // duplicates 1 in row 0
    const conflicts = findGridConflicts(base, bad);
    expect(conflicts.length).toBeGreaterThan(0);

    const combos = computeKillerCombinations(9, 2, 17, true);
    expect(combos).toEqual([[8, 9]]);

    const svg = buildClientSvg(base, base.givens, notes, {
      cellPx: 40,
      marginPx: 20,
      showCoords: true,
      includePlayValues: true,
      includeNotes: true,
      theme: "light",
    });
    expect(svg.startsWith("<svg")).toBe(true);
    expect(svg.includes("</svg>")).toBe(true);
  });

  it("solves unique puzzles offline, detects invalid specs, and explains human deductions", () => {
    const spec = createEmptySpec(2, 2);
    spec.givens = [
      1, 0, 0, 4,
      0, 4, 1, 0,
      2, 3, 0, 0,
      0, 0, 2, 3,
    ];
    expect(validateClientSpec(spec).valid).toBe(true);
    const solved = solveClientPuzzle(spec, { limit: 2 });
    expect(solved.status).toBe("unique");
    expect(solved.verifier_verdicts[0]?.accepted).toBe(true);
    const sol = solved.certificates[0]?.solution;
    expect(sol).toBeDefined();
    expect(verifyClientSolution(spec, sol!).accepted).toBe(true);

    const step = nextClientTutorStep({
      spec,
      currentGrid: spec.givens,
      userEliminations: [],
      stepIndex: 1,
    });
    expect(step.valid).toBe(true);
    expect(step.step).not.toBeNull();

    const fullTutor = solveClientTutor(spec);
    expect(fullTutor.status).toBe("solved");
    expect(fullTutor.remaining_unassigned).toBe(0);

    const broken = createEmptySpec(2, 2);
    broken.givens[0] = 1;
    broken.givens[1] = 1;
    expect(validateClientSpec(broken).valid).toBe(false);
    expect(solveClientPuzzle(broken).status).toBe("invalid_spec");
  });
});

describe("Thermometer player feedback", () => {
  it("honors filled endpoints and detects contradictions across unfilled cells", () => {
    const spec = createEmptySpec(3, 3);
    spec.thermometers = [{ id: "t", cells: [0, 1, 2] }];
    const grid = [...spec.givens];
    grid[0] = 4; grid[2] = 7;
    expect(computePencilMarks(spec, grid)[1]).toEqual([5, 6]);
    grid[0] = 5; grid[2] = 6;
    expect(findGridConflicts(spec, grid)).toContainEqual(expect.objectContaining({
      code: "thermometer_violation", cell_indices: [0, 2], constraint_id: "t",
    }));
  });

  it("matches literal strict sequences for every partial 4x4 thermometer", () => {
    const spec = createEmptySpec(2, 2);
    const cells = [0, 5, 10];
    spec.thermometers = [{ id: "t", cells }];
    const sequences: number[][] = [];
    for (let a = 1; a <= 4; a++) for (let b = a + 1; b <= 4; b++)
      for (let c = b + 1; c <= 4; c++) sequences.push([a,b,c]);
    for (let a = 0; a <= 4; a++) for (let b = 0; b <= 4; b++)
      for (let c = 0; c <= 4; c++) {
        const chosen = [a,b,c];
        const grid = [...spec.givens];
        cells.forEach((cell, i) => { grid[cell] = chosen[i]; });
        const feasible = sequences.filter(row => chosen.every((v,i) => !v || v === row[i]));
        const conflicts = findGridConflicts(spec, grid).filter(d => d.code === "thermometer_violation");
        expect(conflicts.length > 0, chosen.join(",")).toBe(feasible.length === 0);
        if (feasible.length) {
          const notes = computePencilMarks(spec, grid);
          cells.forEach((cell,i) => {
            if (!chosen[i]) expect(notes[cell], chosen.join(",")).toEqual(
              [...new Set(feasible.map(row => row[i]))].sort((a,b) => a-b));
          });
        }
      }
  });
});

describe("Killer cage partial sum feasibility", () => {
  it("flags impossible partial cages before every cell is filled", () => {
    const spec = createEmptySpec(2, 2);
    spec.variants.killer = true;
    const cells = [0, 6, 9];
    const grid = [...spec.givens];
    for (const [distinct, target, first, impossible] of [
      [true, 5, 4, true], [true, 9, 1, true], [true, 6, 1, false],
      [false, 5, 4, true], [false, 11, 1, true], [false, 5, 1, false],
    ] as const) {
      spec.killer_cages = [{ id: "K", cells, target, distinct }];
      grid[0] = first;
      const mismatch = findGridConflicts(spec, grid).filter(d => d.code === "killer_sum_mismatch");
      expect(mismatch.length > 0).toBe(impossible);
      if (impossible) expect(mismatch[0].cell_indices).toEqual(cells);
    }
    spec.killer_cages = [{id: "K", cells, target: 6, distinct: true}];
    grid[0] = 1; grid[6] = 2; grid[9] = 3;
    expect(findGridConflicts(spec, grid).filter(d => d.code === "killer_sum_mismatch")).toHaveLength(0);
    grid[9] = 4;
    expect(findGridConflicts(spec, grid).filter(d => d.code === "killer_sum_mismatch")).toHaveLength(1);
  });
});

it("partial killer bounds never reject an independently attainable cage sum", () => {
  const spec = createEmptySpec(2, 2);
  spec.variants.killer = true;
  const cells = [0, 6, 9];
  for (const distinct of [false, true]) {
    for (let a = 0; a <= 4; a++) for (let b = 0; b <= 4; b++) {
      const fixed = [a, b].filter(v => v > 0);
      if (distinct && new Set(fixed).size !== fixed.length) continue;
      const grid = [...spec.givens];
      grid[cells[0]] = a; grid[cells[1]] = b;
      // Literal completion enumeration, independent of the interval bounds.
      const sums = new Set<number>();
      for (let x = 1; x <= 4; x++) for (let y = 1; y <= 4; y++) for (let z = 1; z <= 4; z++) {
        const values = [x, y, z];
        if ((a && x !== a) || (b && y !== b) ||
            (distinct && new Set(values).size !== 3)) continue;
        sums.add(x + y + z);
      }
      const minimum = Math.min(...sums), maximum = Math.max(...sums);
      for (let target = 1; target <= 12; target++) {
        spec.killer_cages = [{id: "K", cells, target, distinct}];
        const flagged = findGridConflicts(spec, grid).some(d => d.code === "killer_sum_mismatch");
        if (sums.has(target)) expect(flagged).toBe(false);
        if (target < minimum || target > maximum) expect(flagged).toBe(true);
      }
    }
  }
});
