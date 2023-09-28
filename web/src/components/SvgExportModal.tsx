import React, { useMemo, useState } from "react";
import { exportSvgServerApi } from "../api";
import { buildClientSvg } from "../svgGenerator";
import type { PuzzleSpec } from "../types";

interface SvgExportModalProps {
  spec: PuzzleSpec;
  playGrid: number[];
  notes: number[][];
  onClose: () => void;
}

export const SvgExportModal: React.FC<SvgExportModalProps> = ({
  spec,
  playGrid,
  notes,
  onClose,
}) => {
  const [showCoords, setShowCoords] = useState(true);
  const [includePlayValues, setIncludePlayValues] = useState(true);
  const [includeNotes, setIncludeNotes] = useState(false);
  const [theme, setTheme] = useState<"light" | "print">("light");
  const [serverSvg, setServerSvg] = useState<string | null>(null);

  const clientSvg = useMemo(
    () =>
      buildClientSvg(spec, playGrid, notes, {
        cellPx: 48,
        marginPx: 26,
        showCoords,
        includePlayValues,
        includeNotes,
        theme,
      }),
    [spec, playGrid, notes, showCoords, includePlayValues, includeNotes, theme]
  );

  const activeSvg = serverSvg ?? clientSvg;

  const handleDownload = () => {
    const blob = new Blob([activeSvg], { type: "image/svg+xml;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `grid-logic-${spec.dims.size}x${spec.dims.size}.svg`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="SVG Board Exporter">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Publication SVG Board Export</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="inline-row">
          <label className="checkbox-pill">
            <input
              type="checkbox"
              checked={showCoords}
              onChange={(e) => {
                setServerSvg(null);
                setShowCoords(e.target.checked);
              }}
            />
            <span>Coordinates</span>
          </label>
          <label className="checkbox-pill">
            <input
              type="checkbox"
              checked={includePlayValues}
              onChange={(e) => {
                setServerSvg(null);
                setIncludePlayValues(e.target.checked);
              }}
            />
            <span>Player Entries</span>
          </label>
          <label className="checkbox-pill">
            <input
              type="checkbox"
              checked={includeNotes}
              onChange={(e) => {
                setServerSvg(null);
                setIncludeNotes(e.target.checked);
              }}
            />
            <span>Notes</span>
          </label>
          <select
            value={theme}
            onChange={(e) => {
              setServerSvg(null);
              setTheme(e.target.value as "light" | "print");
            }}
          >
            <option value="light">Color Tint Theme</option>
            <option value="print">Monochrome Print</option>
          </select>
        </div>

        <div
          className="svg-preview-box"
          dangerouslySetInnerHTML={{ __html: activeSvg }}
        />

        <div className="inline-row">
          <button type="button" className="btn-primary" onClick={handleDownload}>
            Download SVG
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => {
              void exportSvgServerApi(spec).then(setServerSvg);
            }}
          >
            Render via Server Rust Kernel
          </button>
        </div>
      </div>
    </div>
  );
};
