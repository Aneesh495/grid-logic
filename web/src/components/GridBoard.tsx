import React, { useEffect, useMemo, useState } from "react";
import { getKnightPeers, getRegionOfCell, symbolToLabel } from "../formats";
import type { DeductionStep, EditorToolMode, PuzzleSpec, ValidationDiagnostic } from "../types";

interface GridBoardProps {
  spec: PuzzleSpec;
  playGrid: number[];
  notes: number[][];
  selectedCell: number;
  notesMode: boolean;
  toolMode: EditorToolMode;
  activeDeduction: DeductionStep | null;
  diagnostics: ValidationDiagnostic[];
  draftCells: number[];
  highContrast: boolean;
  zoomScale: number;
  onSelectCell: (cellIndex: number) => void;
  onDragAddCell?: (cellIndex: number) => void;
  onCellKeyDown: (e: React.KeyboardEvent, cellIndex: number) => void;
}

const JIGSAW_PALETTE = [
  "#eef5fb",
  "#fdf3e7",
  "#eef9f0",
  "#f6effb",
  "#fef0f3",
  "#f1f7ed",
  "#eaf6f6",
  "#fbf5e9",
  "#f2f2fa",
];

export const GridBoard: React.FC<GridBoardProps> = ({
  spec,
  playGrid,
  notes,
  selectedCell,
  toolMode,
  activeDeduction,
  diagnostics,
  draftCells,
  highContrast,
  zoomScale,
  onSelectCell,
  onDragAddCell,
  onCellKeyDown,
}) => {
  const [isPointerDragging, setIsPointerDragging] = useState(false);
  const isDrawingMode =
    toolMode === "jigsaw" ||
    toolMode === "killer" ||
    toolMode === "thermo" ||
    toolMode === "arrow_bulb" ||
    toolMode === "arrow_shaft";

  useEffect(() => {
    const stopDrag = () => setIsPointerDragging(false);
    window.addEventListener("pointerup", stopDrag);
    return () => window.removeEventListener("pointerup", stopDrag);
  }, []);
  const size = spec.dims.size;
  const totalCells = size * size;
  const noteCols = Math.ceil(Math.sqrt(size));
  // Keep the complete candidate lattice legible at the default zoom.
  // Extended grids scroll instead of compressing 64 labels into 28 pixels.
  const baseCellPx = size <= 9 ? 54 : size <= 16 ? 48 : noteCols * (size > 35 ? 16 : 14) + 6;
  const cellPx = Math.max(24, Math.round(baseCellPx * zoomScale));
  const noteFontPx = Math.min(11, Math.max(4, cellPx * .85 / noteCols / (size > 35 ? 1.5 : 1)));
  const boardPx = size * cellPx;

  const selRow = Math.floor(selectedCell / size);
  const selCol = selectedCell % size;
  const selRegion = getRegionOfCell(spec, selectedCell);
  const selValue = playGrid[selectedCell] ?? 0;

  const knightPeers = useMemo(() => {
    if (!spec.variants.anti_knight) return new Set<number>();
    return getKnightPeers(size, selectedCell);
  }, [spec.variants.anti_knight, size, selectedCell]);

  const errorCells = useMemo(() => {
    const s = new Set<number>();
    for (const d of diagnostics) {
      for (const c of d.cell_indices) s.add(c);
    }
    return s;
  }, [diagnostics]);

  const deductionCells = useMemo(
    () => new Set(activeDeduction?.highlight_cells ?? []),
    [activeDeduction]
  );

  const elimMap = useMemo(() => {
    const map = new Map<number, Set<number>>();
    for (const e of activeDeduction?.eliminations ?? []) {
      if (!map.has(e.cell)) map.set(e.cell, new Set());
      map.get(e.cell)!.add(e.symbol);
    }
    return map;
  }, [activeDeduction]);

  const placeMap = useMemo(() => {
    const map = new Map<number, number>();
    for (const p of activeDeduction?.placements ?? []) {
      map.set(p.cell, p.symbol);
    }
    return map;
  }, [activeDeduction]);

  // Precompute killer cage lookup for top-left sum label & dashed inset edges
  const killerLookup = useMemo(() => {
    const cellToCage = new Map<number, { id: string; target: number; cells: Set<number>; anchor: number }>();
    for (const cage of spec.killer_cages) {
      const set = new Set(cage.cells);
      const anchor = Math.min(...cage.cells);
      for (const c of cage.cells) {
        cellToCage.set(c, { id: cage.id, target: cage.target, cells: set, anchor });
      }
    }
    return cellToCage;
  }, [spec.killer_cages]);

  const centerOf = (idx: number) => {
    const r = Math.floor(idx / size);
    const c = idx % size;
    return { x: c * cellPx + cellPx / 2, y: r * cellPx + cellPx / 2 };
  };

  return (
    <div className={`board-scroll-wrap ${size > 16 ? "board-scroll-extended" : ""}`}>
      <div
        className={`sudoku-board ${highContrast ? "high-contrast" : ""}`}
        style={{ width: boardPx, height: boardPx }}
        role="grid"
        aria-label={`${size} by ${size} Sudoku grid in ${toolMode} mode`}
        aria-rowcount={size}
        aria-colcount={size}
      >
        {/* SVG Overlay: Diagonals, Thermometers, Arrows, Killer dashed borders, Inference links */}
        <svg
          className="board-svg-overlay"
          width={boardPx}
          height={boardPx}
          viewBox={`0 0 ${boardPx} ${boardPx}`}
          aria-hidden="true"
        >
          {spec.variants.diagonal && (
            <g className="diag-lines">
              <line x1={0} y1={0} x2={boardPx} y2={boardPx} stroke="#94a3b8" strokeWidth={1.5} strokeDasharray="6 4" />
              <line x1={boardPx} y1={0} x2={0} y2={boardPx} stroke="#94a3b8" strokeWidth={1.5} strokeDasharray="6 4" />
            </g>
          )}

          {/* Thermometers */}
          {spec.thermometers.map((t) => {
            if (t.cells.length < 2) return null;
            const pts = t.cells.map(centerOf);
            const pathD = pts.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
            return (
              <g key={t.id} className="thermo-graphic">
                <circle cx={pts[0].x} cy={pts[0].y} r={cellPx * 0.34} fill="rgba(148, 163, 184, 0.45)" />
                <path
                  d={pathD}
                  fill="none"
                  stroke="rgba(148, 163, 184, 0.45)"
                  strokeWidth={cellPx * 0.24}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
              </g>
            );
          })}

          {/* Arrows */}
          {spec.arrows.map((a) => {
            if (a.bulb_cells.length === 0 || a.shaft_cells.length === 0) return null;
            const bulbPts = a.bulb_cells.map(centerOf);
            const shaftPts = a.shaft_cells.map(centerOf);
            const start = bulbPts[bulbPts.length - 1];
            const pathPts = [start, ...shaftPts];
            const pathD = pathPts.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
            const last = shaftPts[shaftPts.length - 1];
            const prev = pathPts[pathPts.length - 2];
            const ang = Math.atan2(last.y - prev.y, last.x - prev.x);
            const headLen = cellPx * 0.22;
            const hx1 = last.x - headLen * Math.cos(ang - 0.5);
            const hy1 = last.y - headLen * Math.sin(ang - 0.5);
            const hx2 = last.x - headLen * Math.cos(ang + 0.5);
            const hy2 = last.y - headLen * Math.sin(ang + 0.5);
            return (
              <g key={a.id} className="arrow-graphic">
                {bulbPts.map((bp, bi) => (
                  <circle
                    key={bi}
                    cx={bp.x}
                    cy={bp.y}
                    r={cellPx * 0.36}
                    fill="rgba(59, 130, 246, 0.12)"
                    stroke="#3b82f6"
                    strokeWidth={2}
                  />
                ))}
                <path
                  d={pathD}
                  fill="none"
                  stroke="#3b82f6"
                  strokeWidth={2.5}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
                <path
                  d={`M ${hx1} ${hy1} L ${last.x} ${last.y} L ${hx2} ${hy2}`}
                  fill="none"
                  stroke="#3b82f6"
                  strokeWidth={2.5}
                  strokeLinecap="round"
                />
              </g>
            );
          })}

          {/* Killer Cage Dashed Outlines */}
          {spec.killer_cages.map((cage) => {
            const set = new Set(cage.cells);
            const inset = 4;
            const lines: string[] = [];
            for (const idx of cage.cells) {
              const r = Math.floor(idx / size);
              const c = idx % size;
              const x = c * cellPx;
              const y = r * cellPx;
              if (r === 0 || !set.has((r - 1) * size + c)) {
                lines.push(`M ${x + inset} ${y + inset} L ${x + cellPx - inset} ${y + inset}`);
              }
              if (r === size - 1 || !set.has((r + 1) * size + c)) {
                lines.push(
                  `M ${x + inset} ${y + cellPx - inset} L ${x + cellPx - inset} ${y + cellPx - inset}`
                );
              }
              if (c === 0 || !set.has(r * size + (c - 1))) {
                lines.push(`M ${x + inset} ${y + inset} L ${x + inset} ${y + cellPx - inset}`);
              }
              if (c === size - 1 || !set.has(r * size + (c + 1))) {
                lines.push(
                  `M ${x + cellPx - inset} ${y + inset} L ${x + cellPx - inset} ${y + cellPx - inset}`
                );
              }
            }
            return (
              <path
                key={cage.id}
                d={lines.join(" ")}
                fill="none"
                stroke="#475569"
                strokeWidth={1.3}
                strokeDasharray="3 3"
              />
            );
          })}

          {/* Tutor Strong / Weak Inference Links */}
          {activeDeduction?.links.map((lk, i) => {
            const p1 = centerOf(lk.from_cell);
            const p2 = centerOf(lk.to_cell);
            return (
              <g key={i}>
                <line
                  x1={p1.x}
                  y1={p1.y}
                  x2={p2.x}
                  y2={p2.y}
                  stroke={lk.strong ? "#059669" : "#d97706"}
                  strokeWidth={lk.strong ? 2.6 : 1.8}
                  strokeDasharray={lk.strong ? undefined : "5 3"}
                />
                <circle cx={p1.x} cy={p1.y} r={4} fill={lk.strong ? "#059669" : "#d97706"} />
                <circle cx={p2.x} cy={p2.y} r={4} fill={lk.strong ? "#059669" : "#d97706"} />
              </g>
            );
          })}
        </svg>

        {/* Grid Cells */}
        {Array.from({ length: size }, (_, r) => (
          <div key={r} className="board-row" role="row">
            {Array.from({ length: size }, (_, c) => {
              const idx = r * size + c;
              const reg = getRegionOfCell(spec, idx);
              const givenVal = spec.givens[idx] ?? 0;
              const val = playGrid[idx] ?? 0;
              const cellNotes = notes[idx] ?? [];
              const isSelected = idx === selectedCell;
              const isPeer =
                !isSelected &&
                (r === selRow || c === selCol || reg === selRegion || knightPeers.has(idx));
              const isSameVal = selValue > 0 && val === selValue && !isSelected;
              const isDiag =
                spec.variants.diagonal && (r === c || r + c === size - 1);
              const isDraft = draftCells.includes(idx);
              const isDedHl = deductionCells.has(idx);
              const isErr = errorCells.has(idx);
              const placedByStep = placeMap.get(idx);
              const cellElims = elimMap.get(idx);

              // Thick region borders
              const topThick = r === 0 || getRegionOfCell(spec, (r - 1) * size + c) !== reg;
              const bottomThick =
                r === size - 1 || getRegionOfCell(spec, (r + 1) * size + c) !== reg;
              const leftThick = c === 0 || getRegionOfCell(spec, r * size + (c - 1)) !== reg;
              const rightThick =
                c === size - 1 || getRegionOfCell(spec, r * size + (c + 1)) !== reg;

              const cageInfo = killerLookup.get(idx);
              const showCageSum = cageInfo && cageInfo.anchor === idx;

              let bg =
                spec.dims.layout.kind === "jigsaw" && !highContrast
                  ? JIGSAW_PALETTE[reg % JIGSAW_PALETTE.length]
                  : isDiag
                  ? "#f4f6fb"
                  : "#ffffff";
              if (isPeer) bg = "#eef3fc";
              if (isSameVal) bg = "#dbeafe";
              if (isDedHl) bg = "#fef3c7";
              if (isDraft) bg = "#e0f2fe";
              if (isErr) bg = "#fee2e2";
              if (isSelected) bg = "#bfdbfe";
              if (highContrast) {
                bg = isSelected ? "#facc15" : isErr ? "#fca5a5" : isPeer ? "#e2e8f0" : "#ffffff";
              }

              const ariaParts = [
                `Row ${r + 1} Column ${c + 1}`,
                `Region ${reg + 1}`,
                givenVal > 0
                  ? `Given ${symbolToLabel(givenVal, size)}`
                  : val > 0
                  ? `Entered ${symbolToLabel(val, size)}`
                  : cellNotes.length > 0
                  ? `Notes ${cellNotes.map((n) => symbolToLabel(n, size)).join(" ")}`
                  : "Empty",
              ];
              if (showCageSum && cageInfo) {
                ariaParts.push(`Killer cage sum ${cageInfo.target}`);
              }
              if (knightPeers.has(idx)) {
                ariaParts.push("Knight peer of selected");
              }

              const visibleNotes = [...new Set([...cellNotes, ...(cellElims ?? [])])]
                .filter(sym => Number.isInteger(sym) && sym >= 1 && sym <= size)
                .sort((a, b) => a - b);
              if (cellElims?.size) {
                ariaParts.push(`Eliminated ${[...cellElims].sort((a, b) => a - b).map(n => symbolToLabel(n, size)).join(" ")}`);
              }

              return (
                <button
                  key={c}
                  type="button"
                  role="gridcell"
                  aria-label={ariaParts.join(", ")}
                  aria-selected={isSelected}
                  aria-readonly={toolMode === "play" && givenVal > 0}
                  tabIndex={isSelected ? 0 : -1}
                  data-cell-index={idx}
                  className={`board-cell ${givenVal > 0 ? "is-given" : "is-editable"} ${
                    isSelected ? "is-selected" : ""
                  } ${knightPeers.has(idx) ? "is-knight-peer" : ""}`}
                  style={{
                    width: cellPx,
                    height: cellPx,
                    backgroundColor: bg,
                    borderTopWidth: topThick ? 2.5 : 1,
                    borderBottomWidth: bottomThick ? 2.5 : 0,
                    borderLeftWidth: leftThick ? 2.5 : 1,
                    borderRightWidth: rightThick ? 2.5 : 0,
                    borderTopColor: topThick ? "#1e293b" : "#cbd5e1",
                    borderBottomColor: bottomThick ? "#1e293b" : "#cbd5e1",
                    borderLeftColor: leftThick ? "#1e293b" : "#cbd5e1",
                    borderRightColor: rightThick ? "#1e293b" : "#cbd5e1",
                  }}
                  onClick={() => onSelectCell(idx)}
                  onPointerDown={() => {
                    if (isDrawingMode) {
                      setIsPointerDragging(true);
                      onDragAddCell?.(idx);
                    }
                  }}
                  onPointerEnter={() => {
                    if (isPointerDragging && isDrawingMode) {
                      onDragAddCell?.(idx);
                    }
                  }}
                  onKeyDown={(e) => onCellKeyDown(e, idx)}
                >
                  {showCageSum && cageInfo && (
                    <span className="cage-sum-label">{cageInfo.target}</span>
                  )}

                  {val > 0 ? (
                    <span
                      className={`cell-value ${
                        size > 16 ? "val-compact" : size > 9 ? "val-medium" : "val-std"
                      }`}
                    >
                      {symbolToLabel(val, size)}
                    </span>
                  ) : placedByStep ? (
                    <span className="cell-value val-hint-place">
                      {symbolToLabel(placedByStep, size)}
                    </span>
                  ) : visibleNotes.length > 0 ? (
                    <span
                      className="cell-notes-grid"
                      style={{
                        gridTemplateColumns: `repeat(${noteCols}, minmax(0, 1fr))`,
                        gridTemplateRows: `repeat(${noteCols}, minmax(0, 1fr))`,
                        fontSize: noteFontPx,
                      }}
                    >
                      {visibleNotes.map(sym => (
                        <span
                          key={sym}
                          data-note-symbol={sym}
                          className={`note-digit ${cellElims?.has(sym) ? "note-eliminated" : ""}`}
                          style={{
                            gridColumn: (sym - 1) % noteCols + 1,
                            gridRow: Math.floor((sym - 1) / noteCols) + 1,
                          }}
                        >
                          {symbolToLabel(sym, size)}
                        </span>
                      ))}
                    </span>
                  ) : null}

                  {totalCells <= 81 && spec.dims.layout.kind === "jigsaw" && toolMode === "jigsaw" && (
                    <span className="jigsaw-idx-tag">R{reg + 1}</span>
                  )}
                </button>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
};
