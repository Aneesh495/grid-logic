import React, { useMemo, useState } from "react";
import { symbolToLabel } from "../formats";
import { computeKillerCombinations } from "../validation";
import type { PuzzleSpec } from "../types";

interface ConstraintInspectorProps {
  spec: PuzzleSpec;
  selectedCell: number;
}

export const ConstraintInspector: React.FC<ConstraintInspectorProps> = ({
  spec,
  selectedCell,
}) => {
  const size = spec.dims.size;
  const [helperLen, setHelperLen] = useState(2);
  const [helperSum, setHelperSum] = useState(10);

  const cellRow = Math.floor(selectedCell / size) + 1;
  const cellCol = (selectedCell % size) + 1;

  const matchingCages = useMemo(
    () => spec.killer_cages.filter((k) => k.cells.includes(selectedCell)),
    [spec.killer_cages, selectedCell]
  );
  const matchingThermos = useMemo(
    () => spec.thermometers.filter((t) => t.cells.includes(selectedCell)),
    [spec.thermometers, selectedCell]
  );
  const matchingArrows = useMemo(
    () =>
      spec.arrows.filter(
        (a) => a.bulb_cells.includes(selectedCell) || a.shaft_cells.includes(selectedCell)
      ),
    [spec.arrows, selectedCell]
  );

  const combos = useMemo(
    () => computeKillerCombinations(size, helperLen, helperSum, true),
    [size, helperLen, helperSum]
  );

  return (
    <div className="constraint-inspector">
      <div className="summary-box">
        <strong>
          Selected Cell R{cellRow}C{cellCol}
        </strong>
        <span className="muted-note">
          Active variants:{" "}
          {Object.entries(spec.variants)
            .filter(([, on]) => on)
            .map(([k]) => k)
            .join(", ") || "none"}
        </span>
        {matchingCages.map((k) => {
          const cands = computeKillerCombinations(size, k.cells.length, k.target, k.distinct);
          return (
            <div key={k.id} className="inspector-item">
              <span>
                <strong>Cage {k.id}</strong> (sum {k.target}, {k.cells.length} cells,{" "}
                {k.distinct ? "distinct" : "repeat allowed"})
              </span>
              <span className="muted-note">
                Combos ({cands.length}):{" "}
                {cands
                  .slice(0, 8)
                  .map((arr) => arr.map((x) => symbolToLabel(x, size)).join("+"))
                  .join(" | ")}
                {cands.length > 8 ? " ..." : ""}
              </span>
            </div>
          );
        })}
        {matchingThermos.map((t) => {
          const pos = t.cells.indexOf(selectedCell);
          const minV = pos + 1;
          const maxV = size - (t.cells.length - 1 - pos);
          return (
            <div key={t.id} className="inspector-item">
              <span>
                <strong>Thermometer {t.id}</strong> pos {pos + 1}/{t.cells.length}, strict range [
                {minV}..{maxV}]
              </span>
            </div>
          );
        })}
        {matchingArrows.map((a) => (
          <div key={a.id} className="inspector-item">
            <span>
              <strong>Arrow {a.id}</strong> ({a.bulb_cells.includes(selectedCell) ? "Bulb" : "Shaft"}
              , {a.shaft_cells.length} shaft cell(s))
            </span>
          </div>
        ))}
      </div>

      <details className="helper-details">
        <summary>Killer Sum Combination Lookup ({size}x{size})</summary>
        <div className="inline-row">
          <label className="small-label">
            Cells
            <input
              type="number"
              min={1}
              max={8}
              value={helperLen}
              onChange={(e) => setHelperLen(Number(e.target.value))}
            />
          </label>
          <label className="small-label">
            Target Sum
            <input
              type="number"
              min={1}
              max={200}
              value={helperSum}
              onChange={(e) => setHelperSum(Number(e.target.value))}
            />
          </label>
        </div>
        <p className="muted-note">
          {combos.length === 0
            ? "No valid distinct combinations."
            : combos
                .slice(0, 24)
                .map((arr) => `[${arr.map((x) => symbolToLabel(x, size)).join(",")}]`)
                .join(" ")}
        </p>
      </details>
    </div>
  );
};
