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

  it("round-trips compact 81-char grid and computes knight peers", () => {
    const base = createEmptySpec(3, 3);
    const s =
      "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    const parsed = parseCompactIntoSpec(s, base);
    expect(formatCompactGrid(parsed.givens, 9)).toBe(s);

    const peers = getKnightPeers(9, 40); // center cell (4,4)
    expect(peers.size).toBe(8);
  });
});
