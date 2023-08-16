import type { PuzzleSpec } from "./types";

export interface HistoryNode {
  id: string;
  parentId: string | null;
  childrenIds: string[];
  label: string;
  timestamp: number;
  spec: PuzzleSpec;
  playGrid: number[];
  notes: number[][];
  eliminations: [number, number][];
}

export interface BranchingHistory {
  nodes: Record<string, HistoryNode>;
  rootId: string;
  activeId: string;
  counter: number;
}

export function createInitialHistory(
  spec: PuzzleSpec,
  label = "Initial Puzzle"
): BranchingHistory {
  const count = spec.dims.size * spec.dims.size;
  const rootId = "node-0";
  return {
    rootId,
    activeId: rootId,
    counter: 1,
    nodes: {
      [rootId]: {
        id: rootId,
        parentId: null,
        childrenIds: [],
        label,
        timestamp: Date.now(),
        spec: structuredClone(spec),
        playGrid: [...spec.givens],
        notes: Array.from({ length: count }, () => []),
        eliminations: [],
      },
    },
  };
}

export function pushHistoryBranch(
  history: BranchingHistory,
  label: string,
  spec: PuzzleSpec,
  playGrid: number[],
  notes: number[][],
  eliminations: [number, number][]
): BranchingHistory {
  const newId = `node-${history.counter}`;
  const parent = history.nodes[history.activeId];
  const updatedParent: HistoryNode = {
    ...parent,
    childrenIds: [...parent.childrenIds, newId],
  };
  const nextNode: HistoryNode = {
    id: newId,
    parentId: history.activeId,
    childrenIds: [],
    label,
    timestamp: Date.now(),
    spec: structuredClone(spec),
    playGrid: [...playGrid],
    notes: notes.map((n) => [...n]),
    eliminations: eliminations.map(([c, s]) => [c, s]),
  };

  return {
    ...history,
    activeId: newId,
    counter: history.counter + 1,
    nodes: {
      ...history.nodes,
      [parent.id]: updatedParent,
      [newId]: nextNode,
    },
  };
}

export function stepUndo(history: BranchingHistory): BranchingHistory {
  const curr = history.nodes[history.activeId];
  if (!curr || !curr.parentId) return history;
  return { ...history, activeId: curr.parentId };
}

export function stepRedo(history: BranchingHistory): BranchingHistory {
  const curr = history.nodes[history.activeId];
  if (!curr || curr.childrenIds.length === 0) return history;
  const lastChild = curr.childrenIds[curr.childrenIds.length - 1];
  return { ...history, activeId: lastChild };
}

export function jumpToHistoryNode(
  history: BranchingHistory,
  nodeId: string
): BranchingHistory {
  if (!history.nodes[nodeId]) return history;
  return { ...history, activeId: nodeId };
}
