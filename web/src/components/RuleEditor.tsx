import React, { useState } from "react";
import { createEmptySpec } from "../formats";
import type {
  ConnectivityPolicy,
  EditorToolMode,
  PuzzleSpec,
  ValidationReport,
} from "../types";

interface RuleEditorProps {
  spec: PuzzleSpec;
  toolMode: EditorToolMode;
  draftCells: number[];
  jigsawBrush: number;
  validation: ValidationReport | null;
  onChangeToolMode: (mode: EditorToolMode) => void;
  onChangeJigsawBrush: (regionId: number) => void;
  onUpdateSpec: (next: PuzzleSpec, historyLabel: string) => void;
  onClearDraft: () => void;
  onCommitKiller: (targetSum: number, distinct: boolean) => void;
  onCommitThermo: () => void;
  onCommitArrow: (bulbCells: number[], shaftCells: number[]) => void;
}

const SIZE_PROFILES = [
  { label: "4x4 (2x2 blocks)", br: 2, bc: 2 },
  { label: "6x6 (2x3 blocks)", br: 2, bc: 3 },
  { label: "9x9 (3x3 standard)", br: 3, bc: 3 },
  { label: "12x12 (3x4 blocks)", br: 3, bc: 4 },
  { label: "16x16 (4x4 hex)", br: 4, bc: 4 },
  { label: "25x25 (5x5 max standard)", br: 5, bc: 5 },
  { label: "36x36 (6x6 extended profile)", br: 6, bc: 6 },
];

export const RuleEditor: React.FC<RuleEditorProps> = ({
  spec,
  toolMode,
  draftCells,
  jigsawBrush,
  validation,
  onChangeToolMode,
  onChangeJigsawBrush,
  onUpdateSpec,
  onClearDraft,
  onCommitKiller,
  onCommitThermo,
  onCommitArrow,
}) => {
  const [killerSum, setKillerSum] = useState(10);
  const [killerDistinct, setKillerDistinct] = useState(true);
  const [arrowBulbDraft, setArrowBulbDraft] = useState<number[]>([]);
  const [customBr, setCustomBr] = useState(3);
  const [customBc, setCustomBc] = useState(3);

  const toggleVariant = (key: keyof PuzzleSpec["variants"]) => {
    const next = structuredClone(spec);
    next.variants[key] = !next.variants[key];
    if (key === "jigsaw") {
      if (next.variants.jigsaw) {
        next.variants.classic = false;
        const size = next.dims.size;
        if (next.dims.layout.kind !== "jigsaw") {
          const br =
            spec.dims.layout.kind === "rectangular"
              ? spec.dims.layout.block_rows
              : Math.floor(Math.sqrt(size));
          const bc =
            spec.dims.layout.kind === "rectangular"
              ? spec.dims.layout.block_cols
              : Math.floor(size / Math.max(1, br));
          const bpr = Math.max(1, Math.floor(size / Math.max(1, bc)));
          const regions: number[] = [];
          for (let r = 0; r < size; r++) {
            for (let c = 0; c < size; c++) {
              regions.push(Math.floor(r / br) * bpr + Math.floor(c / bc));
            }
          }
          next.dims.layout = { kind: "jigsaw", regions, connectivity: "orthogonal4" };
        }
      } else {
        next.variants.classic = true;
      }
    }
    onUpdateSpec(next, `Toggle variant: ${key}`);
  };

  const applyLayoutSize = (br: number, bc: number) => {
    const next = createEmptySpec(br, bc, spec.variants.jigsaw);
    next.variants.diagonal = spec.variants.diagonal;
    next.variants.anti_knight = spec.variants.anti_knight;
    next.variants.killer = spec.variants.killer;
    next.variants.thermometer = spec.variants.thermometer;
    next.variants.arrow = spec.variants.arrow;
    onUpdateSpec(next, `Resize grid to ${br * bc}x${br * bc}`);
  };

  const changeConnectivity = (policy: ConnectivityPolicy) => {
    if (spec.dims.layout.kind !== "jigsaw") return;
    const next = structuredClone(spec);
    if (next.dims.layout.kind === "jigsaw") {
      next.dims.layout.connectivity = policy;
    }
    onUpdateSpec(next, `Jigsaw connectivity: ${policy}`);
  };

  return (
    <section className="panel-card" aria-label="Rule and Layout Editor">
      <h2 className="panel-title">Rule &amp; Layout Editor</h2>

      <div className="field-group">
        <label htmlFor="size-preset-select">Dimension Profile</label>
        <select
          id="size-preset-select"
          value={
            spec.dims.layout.kind === "rectangular"
              ? `${spec.dims.layout.block_rows}x${spec.dims.layout.block_cols}`
              : "custom"
          }
          onChange={(e) => {
            const [br, bc] = e.target.value.split("x").map(Number);
            if (br > 0 && bc > 0) applyLayoutSize(br, bc);
          }}
        >
          {SIZE_PROFILES.map((p) => (
            <option key={p.label} value={`${p.br}x${p.bc}`}>
              {p.label}
            </option>
          ))}
          <option value="custom">Custom ({spec.dims.size}x{spec.dims.size})</option>
        </select>

        <div className="inline-row compact-row">
          <label className="small-label">
            Block Rows
            <input
              type="number"
              min={1}
              max={12}
              value={customBr}
              onChange={(e) => setCustomBr(Number(e.target.value))}
            />
          </label>
          <label className="small-label">
            Block Cols
            <input
              type="number"
              min={1}
              max={12}
              value={customBc}
              onChange={(e) => setCustomBc(Number(e.target.value))}
            />
          </label>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => applyLayoutSize(Math.max(1, customBr), Math.max(1, customBc))}
          >
            Apply Rect
          </button>
        </div>
      </div>

      <div className="field-group">
        <span className="group-label">Variant Rules</span>
        <div className="toggle-grid">
          {(
            [
              ["classic", "Classic Blocks"],
              ["diagonal", "Diagonal (X)"],
              ["jigsaw", "Jigsaw Regions"],
              ["anti_knight", "Anti-Knight"],
              ["killer", "Killer Cages"],
              ["thermometer", "Thermometers"],
              ["arrow", "Arrows"],
            ] as const
          ).map(([key, label]) => (
            <label key={key} className="checkbox-pill">
              <input
                type="checkbox"
                checked={spec.variants[key]}
                onChange={() => toggleVariant(key)}
              />
              <span>{label}</span>
            </label>
          ))}
        </div>
      </div>

      {spec.dims.layout.kind === "jigsaw" && (
        <div className="field-group">
          <label htmlFor="jigsaw-policy-select">Jigsaw Connectivity Policy</label>
          <select
            id="jigsaw-policy-select"
            value={spec.dims.layout.connectivity}
            onChange={(e) => changeConnectivity(e.target.value as ConnectivityPolicy)}
          >
            <option value="orthogonal4">Orthogonal 4-connected</option>
            <option value="diagonal8">Diagonal 8-connected</option>
            <option value="unconstrained">Unconstrained (disconnected allowed)</option>
          </select>
        </div>
      )}

      <div className="field-group">
        <span className="group-label">Interactive Tool Mode</span>
        <div className="mode-btn-row">
          {(
            [
              ["play", "Play"],
              ["givens", "Edit Givens"],
              ["jigsaw", "Paint Jigsaw"],
              ["killer", "Draw Cage"],
              ["thermo", "Draw Thermo"],
              ["arrow_bulb", "Arrow Bulb"],
              ["arrow_shaft", "Arrow Shaft"],
            ] as [EditorToolMode, string][]
          ).map(([m, label]) => (
            <button
              key={m}
              type="button"
              className={toolMode === m ? "btn-primary btn-sm" : "btn-secondary btn-sm"}
              onClick={() => onChangeToolMode(m)}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {toolMode === "jigsaw" && (
        <div className="tool-subbox">
          <label>
            Active Region ID (1..{spec.dims.size}):
            <input
              type="number"
              min={1}
              max={spec.dims.size}
              value={jigsawBrush + 1}
              onChange={(e) =>
                onChangeJigsawBrush(Math.max(0, Math.min(spec.dims.size - 1, Number(e.target.value) - 1)))
              }
            />
          </label>
          <p className="muted-note">Click cells on the grid to assign them to Region {jigsawBrush + 1}.</p>
        </div>
      )}

      {toolMode === "killer" && (
        <div className="tool-subbox">
          <p className="muted-note">Selected cells ({draftCells.length}): {draftCells.join(", ") || "none"}</p>
          <div className="inline-row">
            <label className="small-label">
              Target Sum
              <input
                type="number"
                min={1}
                value={killerSum}
                onChange={(e) => setKillerSum(Number(e.target.value))}
              />
            </label>
            <label className="checkbox-pill">
              <input
                type="checkbox"
                checked={killerDistinct}
                onChange={(e) => setKillerDistinct(e.target.checked)}
              />
              <span>Distinct</span>
            </label>
          </div>
          <div className="inline-row">
            <button
              type="button"
              className="btn-primary btn-sm"
              disabled={draftCells.length === 0}
              onClick={() => onCommitKiller(killerSum, killerDistinct)}
            >
              Add Killer Cage
            </button>
            <button type="button" className="btn-secondary btn-sm" onClick={onClearDraft}>
              Clear Selection
            </button>
          </div>
        </div>
      )}

      {toolMode === "thermo" && (
        <div className="tool-subbox">
          <p className="muted-note">Click bulb to tip ({draftCells.length} cells): {draftCells.join(" -> ") || "none"}</p>
          <div className="inline-row">
            <button
              type="button"
              className="btn-primary btn-sm"
              disabled={draftCells.length < 2}
              onClick={onCommitThermo}
            >
              Add Thermometer
            </button>
            <button type="button" className="btn-secondary btn-sm" onClick={onClearDraft}>
              Clear
            </button>
          </div>
        </div>
      )}

      {(toolMode === "arrow_bulb" || toolMode === "arrow_shaft") && (
        <div className="tool-subbox">
          <p className="muted-note">
            Bulb cells: [{arrowBulbDraft.join(", ")}] | Shaft cells: [{draftCells.join(", ")}]
          </p>
          <div className="inline-row">
            {toolMode === "arrow_bulb" && (
              <button
                type="button"
                className="btn-secondary btn-sm"
                disabled={draftCells.length === 0 || draftCells.length > 2}
                onClick={() => {
                  setArrowBulbDraft([...draftCells]);
                  onClearDraft();
                  onChangeToolMode("arrow_shaft");
                }}
              >
                Set Bulb &amp; Draw Shaft
              </button>
            )}
            <button
              type="button"
              className="btn-primary btn-sm"
              disabled={arrowBulbDraft.length === 0 || draftCells.length === 0}
              onClick={() => {
                onCommitArrow(arrowBulbDraft, draftCells);
                setArrowBulbDraft([]);
              }}
            >
              Add Arrow
            </button>
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => {
                setArrowBulbDraft([]);
                onClearDraft();
              }}
            >
              Reset
            </button>
          </div>
        </div>
      )}

      {/* Existing constraint list with delete controls */}
      {(spec.killer_cages.length > 0 || spec.thermometers.length > 0 || spec.arrows.length > 0) && (
        <div className="constraint-list">
          {spec.killer_cages.map((k) => (
            <div key={k.id} className="constraint-chip">
              <span>Cage {k.id}: sum {k.target} ({k.cells.length} cells)</span>
              <button
                type="button"
                className="chip-del"
                aria-label={`Remove cage ${k.id}`}
                onClick={() => {
                  const next = structuredClone(spec);
                  next.killer_cages = next.killer_cages.filter((x) => x.id !== k.id);
                  onUpdateSpec(next, `Remove cage ${k.id}`);
                }}
              >
                x
              </button>
            </div>
          ))}
          {spec.thermometers.map((t) => (
            <div key={t.id} className="constraint-chip">
              <span>Thermo {t.id} ({t.cells.length} cells)</span>
              <button
                type="button"
                className="chip-del"
                aria-label={`Remove thermometer ${t.id}`}
                onClick={() => {
                  const next = structuredClone(spec);
                  next.thermometers = next.thermometers.filter((x) => x.id !== t.id);
                  onUpdateSpec(next, `Remove thermometer ${t.id}`);
                }}
              >
                x
              </button>
            </div>
          ))}
          {spec.arrows.map((a) => (
            <div key={a.id} className="constraint-chip">
              <span>Arrow {a.id} ({a.bulb_cells.length} bulb, {a.shaft_cells.length} shaft)</span>
              <button
                type="button"
                className="chip-del"
                aria-label={`Remove arrow ${a.id}`}
                onClick={() => {
                  const next = structuredClone(spec);
                  next.arrows = next.arrows.filter((x) => x.id !== a.id);
                  onUpdateSpec(next, `Remove arrow ${a.id}`);
                }}
              >
                x
              </button>
            </div>
          ))}
        </div>
      )}

      {validation && !validation.valid && (
        <div className="diag-box" role="alert">
          <strong>Validation Diagnostics ({validation.diagnostics.length})</strong>
          <ul>
            {validation.diagnostics.map((d, i) => (
              <li key={i}>
                <code>{d.code}</code>: {d.message}
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
};
