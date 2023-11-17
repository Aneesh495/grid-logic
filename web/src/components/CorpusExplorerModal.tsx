import React, { useMemo, useState } from "react";
import { createEmptySpec, formatCompactGrid } from "../formats";
import type { PuzzleSpec } from "../types";

interface CorpusExplorerModalProps {
  onLoadSpec: (spec: PuzzleSpec, label: string) => void;
  onClose: () => void;
}

interface CorpusPreviewRow {
  index: number;
  slice: string;
  size: number;
  givensCount: number;
  spec: PuzzleSpec;
  compact: string;
}

function splitMix64Next(seedState: { s: number }): number {
  seedState.s = (seedState.s + 0x9e3779b9) >>> 0;
  let z = seedState.s;
  z = Math.imul(z ^ (z >>> 16), 0x85ebca6b) >>> 0;
  z = Math.imul(z ^ (z >>> 13), 0xc2b2ae35) >>> 0;
  return (z ^ (z >>> 16)) >>> 0;
}

function buildCanonicalSolved(br: number, bc: number, seedState: { s: number }): number[] {
  const n = br * bc;
  const digits = Array.from({ length: n }, (_, i) => i + 1);
  for (let i = digits.length - 1; i > 0; i--) {
    const j = splitMix64Next(seedState) % (i + 1);
    const tmp = digits[i];
    digits[i] = digits[j];
    digits[j] = tmp;
  }
  const grid = new Array<number>(n * n).fill(0);
  for (let r = 0; r < n; r++) {
    const shift = Math.floor(r / br) + (r % br) * bc;
    for (let c = 0; c < n; c++) {
      grid[r * n + c] = digits[(shift + c) % n];
    }
  }
  return grid;
}

/**
 * Interactive deterministic corpus preview & JSONL/CSV dataset builder.
 */
export const CorpusExplorerModal: React.FC<CorpusExplorerModalProps> = ({
  onLoadSpec,
  onClose,
}) => {
  const [seed, setSeed] = useState(2026);
  const [countPerSlice, setCountPerSlice] = useState(4);
  const [sliceFilter, setSliceFilter] = useState<string>("all");

  const rows = useMemo<CorpusPreviewRow[]>(() => {
    const slices: {
      id: string;
      br: number;
      bc: number;
      diagonal?: boolean;
      antiKnight?: boolean;
      carveTarget: number;
    }[] = [
      { id: "classic_4x4", br: 2, bc: 2, carveTarget: 8 },
      { id: "rectangular_6x6", br: 2, bc: 3, carveTarget: 16 },
      { id: "classic_9x9", br: 3, bc: 3, carveTarget: 46 },
      { id: "diagonal_9x9", br: 3, bc: 3, diagonal: true, carveTarget: 44 },
      { id: "anti_knight_9x9", br: 3, bc: 3, antiKnight: true, carveTarget: 48 },
    ];

    const out: CorpusPreviewRow[] = [];
    const rng = { s: seed >>> 0 };
    let idx = 0;
    for (const sl of slices) {
      for (let k = 0; k < countPerSlice; k++) {
        const solved = buildCanonicalSolved(sl.br, sl.bc, rng);
        const givens = [...solved];
        const size = sl.br * sl.bc;
        const total = size * size;
        let removed = 0;
        let guard = 0;
        while (removed < sl.carveTarget && guard < total * 3) {
          guard++;
          const pos = splitMix64Next(rng) % (Math.ceil(total / 2));
          const mirror = total - 1 - pos;
          if (givens[pos] > 0) {
            givens[pos] = 0;
            removed++;
          }
          if (mirror !== pos && givens[mirror] > 0 && removed < sl.carveTarget) {
            givens[mirror] = 0;
            removed++;
          }
        }
        const spec = createEmptySpec(sl.br, sl.bc, false);
        spec.givens = givens;
        spec.variants.diagonal = Boolean(sl.diagonal);
        spec.variants.anti_knight = Boolean(sl.antiKnight);
        spec.origin = {
          source: "client_corpus_explorer",
          license: "Apache-2.0",
          seed,
          symmetry: "central_180",
        };
        out.push({
          index: idx++,
          slice: sl.id,
          size,
          givensCount: givens.filter((v) => v > 0).length,
          spec,
          compact: formatCompactGrid(givens, size),
        });
      }
    }
    return out;
  }, [seed, countPerSlice]);

  const visibleRows = useMemo(
    () => (sliceFilter === "all" ? rows : rows.filter((r) => r.slice === sliceFilter)),
    [rows, sliceFilter]
  );

  const exportJsonl = () => {
    const content = visibleRows
      .map((r) =>
        JSON.stringify({
          index: r.index,
          slice: r.slice,
          size: r.size,
          givens_count: r.givensCount,
          compact: r.compact,
          spec: r.spec,
        })
      )
      .join("\n");
    const blob = new Blob([content], { type: "application/x-ndjson" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `grid-logic-corpus-seed-${seed}.jsonl`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Seeded Corpus Explorer"
    >
      <div className="modal-panel modal-wide">
        <div className="modal-header">
          <h2>Seeded Corpus Slice Explorer</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="form-grid" style={{ marginBottom: 12 }}>
          <label>
            PRNG Seed
            <input
              type="number"
              value={seed}
              onChange={(e) => setSeed(Math.max(1, Number(e.target.value) || 1))}
            />
          </label>
          <label>
            Samples Per Slice
            <input
              type="number"
              min={1}
              max={20}
              value={countPerSlice}
              onChange={(e) =>
                setCountPerSlice(Math.min(20, Math.max(1, Number(e.target.value) || 1)))
              }
            />
          </label>
          <label>
            Slice Filter
            <select value={sliceFilter} onChange={(e) => setSliceFilter(e.target.value)}>
              <option value="all">All Slices ({rows.length})</option>
              <option value="classic_4x4">classic_4x4</option>
              <option value="rectangular_6x6">rectangular_6x6</option>
              <option value="classic_9x9">classic_9x9</option>
              <option value="diagonal_9x9">diagonal_9x9</option>
              <option value="anti_knight_9x9">anti_knight_9x9</option>
            </select>
          </label>
        </div>

        <div className="table-scroll" style={{ maxHeight: 280, overflow: "auto", marginBottom: 12 }}>
          <table className="data-table">
            <thead>
              <tr>
                <th>#</th>
                <th>Slice</th>
                <th>Size</th>
                <th>Givens</th>
                <th>Action</th>
              </tr>
            </thead>
            <tbody>
              {visibleRows.map((row) => (
                <tr key={row.index}>
                  <td>{row.index}</td>
                  <td>{row.slice}</td>
                  <td>{row.size}x{row.size}</td>
                  <td>{row.givensCount}</td>
                  <td>
                    <button
                      type="button"
                      className="btn-primary btn-sm"
                      onClick={() => {
                        onLoadSpec(row.spec, `Corpus #${row.index} (${row.slice})`);
                        onClose();
                      }}
                    >
                      Load Board
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="action-row">
          <button type="button" className="btn-secondary" onClick={exportJsonl}>
            Export Visible Slice as JSONL
          </button>
        </div>
      </div>
    </div>
  );
};
