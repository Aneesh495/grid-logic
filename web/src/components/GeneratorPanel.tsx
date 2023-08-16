import React, { useState } from "react";
import type { GeneratedPuzzle, PuzzlePreset, PuzzleSpec } from "../types";

interface GeneratorPanelProps {
  presets: PuzzlePreset[];
  busy: boolean;
  onLoadPreset: (preset: PuzzlePreset) => void;
  onGenerate: (params: {
    seed: number;
    block_rows: number;
    block_cols: number;
    variants: PuzzleSpec["variants"];
    symmetry: string;
    target_difficulty: string | null;
    target_given_ratio: number | null;
  }) => Promise<GeneratedPuzzle>;
}

export const GeneratorPanel: React.FC<GeneratorPanelProps> = ({
  presets,
  busy,
  onLoadPreset,
  onGenerate,
}) => {
  const [seed, setSeed] = useState(2026);
  const [sizeChoice, setSizeChoice] = useState("3x3");
  const [symmetry, setSymmetry] = useState("rotational180");
  const [difficulty, setDifficulty] = useState("any");
  const [diag, setDiag] = useState(false);
  const [ak, setAk] = useState(false);
  const [killer, setKiller] = useState(false);
  const [thermo, setThermo] = useState(false);
  const [arrow, setArrow] = useState(false);
  const [jigsaw, setJigsaw] = useState(false);
  const [lastGenerated, setLastGenerated] = useState<GeneratedPuzzle | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const handleGen = async () => {
    setErr(null);
    const [br, bc] = sizeChoice.split("x").map(Number);
    try {
      const gp = await onGenerate({
        seed,
        block_rows: br,
        block_cols: bc,
        variants: {
          classic: !jigsaw,
          diagonal: diag,
          jigsaw,
          anti_knight: ak,
          killer,
          thermometer: thermo,
          arrow,
        },
        symmetry,
        target_difficulty: difficulty === "any" ? null : difficulty,
        target_given_ratio: killer || arrow || br * bc >= 12 ? 0.35 : null,
      });
      setLastGenerated(gp);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <section className="panel-card" aria-label="Presets and Seeded Generator">
      <h2 className="panel-title">Presets &amp; Seeded Generator</h2>

      <div className="field-group">
        <span className="group-label">Curated Lab Presets</span>
        <div className="preset-grid">
          {presets.map((p) => (
            <button
              key={p.key}
              type="button"
              className="preset-btn"
              onClick={() => onLoadPreset(p)}
              title={p.description}
            >
              <strong>{p.title}</strong>
              <span className="muted-note">{p.category}</span>
            </button>
          ))}
        </div>
      </div>

      <hr className="divider" />

      <div className="inline-row">
        <label className="small-label">
          Seed
          <input
            type="number"
            value={seed}
            onChange={(e) => setSeed(Number(e.target.value))}
          />
        </label>
        <label className="small-label">
          Size
          <select value={sizeChoice} onChange={(e) => setSizeChoice(e.target.value)}>
            <option value="2x2">4x4</option>
            <option value="2x3">6x6</option>
            <option value="3x3">9x9</option>
            <option value="3x4">12x12</option>
            <option value="4x4">16x16</option>
          </select>
        </label>
        <label className="small-label">
          Symmetry
          <select value={symmetry} onChange={(e) => setSymmetry(e.target.value)}>
            <option value="rotational180">Rotational 180</option>
            <option value="rotational90">Rotational 90</option>
            <option value="mirror_horizontal">Mirror H</option>
            <option value="diagonal_main">Diagonal</option>
            <option value="none">None</option>
          </select>
        </label>
        <label className="small-label">
          Target Difficulty
          <select value={difficulty} onChange={(e) => setDifficulty(e.target.value)}>
            <option value="any">Any</option>
            <option value="beginner">Beginner</option>
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
            <option value="expert">Expert</option>
          </select>
        </label>
      </div>

      <div className="toggle-grid">
        <label className="checkbox-pill">
          <input type="checkbox" checked={diag} onChange={(e) => setDiag(e.target.checked)} />
          <span>Diagonal</span>
        </label>
        <label className="checkbox-pill">
          <input type="checkbox" checked={jigsaw} onChange={(e) => setJigsaw(e.target.checked)} />
          <span>Jigsaw</span>
        </label>
        <label className="checkbox-pill">
          <input type="checkbox" checked={ak} onChange={(e) => setAk(e.target.checked)} />
          <span>Anti-Knight</span>
        </label>
        <label className="checkbox-pill">
          <input type="checkbox" checked={killer} onChange={(e) => setKiller(e.target.checked)} />
          <span>Killer</span>
        </label>
        <label className="checkbox-pill">
          <input type="checkbox" checked={thermo} onChange={(e) => setThermo(e.target.checked)} />
          <span>Thermometer</span>
        </label>
        <label className="checkbox-pill">
          <input type="checkbox" checked={arrow} onChange={(e) => setArrow(e.target.checked)} />
          <span>Arrow</span>
        </label>
      </div>

      <button
        type="button"
        className="btn-primary"
        disabled={busy}
        onClick={handleGen}
      >
        Generate Verified Unique Puzzle
      </button>

      {err && <p className="error-text">{err}</p>}
      {lastGenerated && (
        <div className="summary-box">
          <strong>
            Calibrated Difficulty: {lastGenerated.difficulty.band} (score {lastGenerated.difficulty.score})
          </strong>
          <div className="metrics-grid">
            <span>Givens: {lastGenerated.difficulty.given_count} ({lastGenerated.difficulty.given_percent}%)</span>
            <span>Max Tier: {lastGenerated.difficulty.max_tier}</span>
            <span>Tutor Steps: {lastGenerated.difficulty.tutor_steps}</span>
            <span>Branch Width: {lastGenerated.difficulty.branch_width}</span>
          </div>
        </div>
      )}
    </section>
  );
};
