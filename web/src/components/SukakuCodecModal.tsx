import React, { useState } from "react";
import {
  formatTextVariantsApi,
  parseSimpleSudokuApi,
  parseSukakuApi,
} from "../api";
import { formatCompactGrid, parseCompactIntoSpec } from "../formats";
import type { PuzzleSpec } from "../types";

interface SukakuCodecModalProps {
  spec: PuzzleSpec;
  playGrid: number[];
  onImportSpec: (next: PuzzleSpec, label: string) => void;
  onClose: () => void;
}

type FormatChoice = "compact" | "simple_sudoku" | "sukaku" | "json";

export const SukakuCodecModal: React.FC<SukakuCodecModalProps> = ({
  spec,
  playGrid,
  onImportSpec,
  onClose,
}) => {
  const [format, setFormat] = useState<FormatChoice>("compact");
  const [text, setText] = useState(() => formatCompactGrid(playGrid, spec.dims.size));
  const [err, setErr] = useState<string | null>(null);

  const br =
    spec.dims.layout.kind === "rectangular" ? spec.dims.layout.block_rows : 3;
  const bc =
    spec.dims.layout.kind === "rectangular" ? spec.dims.layout.block_cols : 3;

  const handleExportCurrent = async (fmt: FormatChoice) => {
    setFormat(fmt);
    setErr(null);
    if (fmt === "compact") {
      setText(formatCompactGrid(playGrid, spec.dims.size));
    } else if (fmt === "json") {
      setText(JSON.stringify(spec, null, 2));
    } else {
      try {
        const res = await formatTextVariantsApi(spec);
        setText(fmt === "simple_sudoku" ? res.simple_sudoku : res.sukaku);
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
      }
    }
  };

  const handleImport = async () => {
    setErr(null);
    try {
      if (format === "compact" || format === "json") {
        const next = parseCompactIntoSpec(text, spec);
        onImportSpec(next, `Imported (${format})`);
        onClose();
      } else if (format === "simple_sudoku") {
        const next = await parseSimpleSudokuApi(text, br, bc);
        onImportSpec(next, "Imported Simple Sudoku (.ss)");
        onClose();
      } else {
        const res = await parseSukakuApi(text, br, bc);
        onImportSpec(res.spec, "Imported Sukaku Candidates");
        onClose();
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Puzzle Format Codecs">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Multi-Format Puzzle Codec Studio</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="inline-row">
          {(
            [
              ["compact", "Compact (81-char)"],
              ["simple_sudoku", "Simple Sudoku (.ss)"],
              ["sukaku", "Sukaku Candidates"],
              ["json", "Canonical JSON"],
            ] as [FormatChoice, string][]
          ).map(([f, label]) => (
            <button
              key={f}
              type="button"
              className={format === f ? "btn-primary btn-sm" : "btn-secondary btn-sm"}
              onClick={() => void handleExportCurrent(f)}
            >
              {label}
            </button>
          ))}
        </div>

        <textarea
          rows={11}
          value={text}
          onChange={(e) => setText(e.target.value)}
          aria-label="Puzzle codec text buffer"
        />

        {err && <p className="error-text">{err}</p>}

        <div className="inline-row">
          <button type="button" className="btn-primary" onClick={() => void handleImport()}>
            Import Buffer into Lab
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => void navigator.clipboard?.writeText(text)}
          >
            Copy to Clipboard
          </button>
        </div>
      </div>
    </div>
  );
};
