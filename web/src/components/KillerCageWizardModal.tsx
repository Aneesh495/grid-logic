import React, { useMemo, useState } from "react";
import { computeKillerCombinations } from "../validation";
import type { KillerCage, PuzzleSpec } from "../types";

interface KillerCageWizardModalProps {
  spec: PuzzleSpec;
  draftCells: number[];
  onAddCages: (cages: KillerCage[], label: string) => void;
  onClose: () => void;
}

/**
 * Assistant modal for building valid symmetric or single killer cages with live sum bounds.
 */
export const KillerCageWizardModal: React.FC<KillerCageWizardModalProps> = ({
  spec,
  draftCells,
  onAddCages,
  onClose,
}) => {
  const size = spec.dims.size;
  const total = size * size;
  const cells = draftCells.length > 0 ? draftCells : [0, 1];
  const minSum = (cells.length * (cells.length + 1)) / 2;
  const maxSum = (cells.length * (2 * size - cells.length + 1)) / 2;

  const [target, setTarget] = useState<number>(() =>
    Math.round((minSum + maxSum) / 2)
  );
  const [distinct, setDistinct] = useState(true);
  const [mirrorCentral, setMirrorCentral] = useState(true);

  const combos = useMemo(
    () => computeKillerCombinations(size, cells.length, target, distinct),
    [size, cells.length, target, distinct]
  );

  const mirroredCells = useMemo(() => {
    const mapped = cells.map((c) => total - 1 - c);
    return Array.from(new Set(mapped)).sort((a, b) => a - b);
  }, [cells, total]);

  const handleApply = () => {
    const baseIdx = spec.killer_cages.length + 1;
    const primary: KillerCage = {
      id: `K${baseIdx}`,
      cells: [...cells].sort((a, b) => a - b),
      target,
      distinct,
    };
    const nextCages: KillerCage[] = [primary];

    if (
      mirrorCentral &&
      mirroredCells.length === cells.length &&
      mirroredCells.some((c) => !cells.includes(c))
    ) {
      nextCages.push({
        id: `K${baseIdx + 1}`,
        cells: mirroredCells,
        target,
        distinct,
      });
    }

    onAddCages(
      nextCages,
      `Add ${nextCages.length} Killer Cage(s) (${target})`
    );
    onClose();
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Killer Cage Symmetry Wizard"
    >
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Killer Cage Builder &amp; Combination Oracle</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <p className="muted-text">
          Selected cells: {cells.map((c) => `R${Math.floor(c / size) + 1}C${(c % size) + 1}`).join(", ")}{" "}
          ({cells.length} cell(s)). Valid distinct sum range: [{minSum}, {maxSum}].
        </p>

        <div className="form-grid" style={{ marginBottom: 12 }}>
          <label>
            Cage Target Sum
            <input
              type="number"
              min={distinct ? minSum : cells.length}
              max={distinct ? maxSum : cells.length * size}
              value={target}
              onChange={(e) => setTarget(Number(e.target.value) || minSum)}
            />
          </label>
        </div>

        <div className="toggle-row" style={{ marginBottom: 12 }}>
          <label className="checkbox-inline">
            <input
              type="checkbox"
              checked={distinct}
              onChange={(e) => setDistinct(e.target.checked)}
            />
            Enforce Distinct Digits Inside Cage
          </label>
          <label className="checkbox-inline">
            <input
              type="checkbox"
              checked={mirrorCentral}
              onChange={(e) => setMirrorCentral(e.target.checked)}
            />
            Also Create 180-Degree Symmetric Twin Cage
          </label>
        </div>

        <div className="summary-box" style={{ maxHeight: 160, overflow: "auto", marginBottom: 12 }}>
          <strong>Valid Sum Decompositions ({combos.length})</strong>
          {combos.length === 0 ? (
            <p className="error-text" style={{ margin: "4px 0 0" }}>
              No valid combinations exist for this target sum and length.
            </p>
          ) : (
            <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginTop: 6 }}>
              {combos.slice(0, 24).map((c, idx) => (
                <span key={idx} className="combo-pill">
                  [{c.join(", ")}]
                </span>
              ))}
              {combos.length > 24 && (
                <span className="muted-text">+{combos.length - 24} more</span>
              )}
            </div>
          )}
        </div>

        <div className="action-row">
          <button
            type="button"
            className="btn-primary"
            disabled={combos.length === 0}
            onClick={handleApply}
          >
            Add Cage(s) to Puzzle Spec
          </button>
        </div>
      </div>
    </div>
  );
};
