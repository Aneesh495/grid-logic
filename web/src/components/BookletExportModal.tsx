import React, { useMemo, useState } from "react";
import { buildClientSvg } from "../svgGenerator";
import { computePencilMarks } from "../validation";
import type { PuzzlePreset, PuzzleSpec } from "../types";

interface BookletExportModalProps {
  spec: PuzzleSpec;
  playGrid: number[];
  presets: PuzzlePreset[];
  onClose: () => void;
}

/**
 * Generates printable multi-puzzle HTML/Markdown booklet sheets with crisp SVG boards.
 */
export const BookletExportModal: React.FC<BookletExportModalProps> = ({
  spec,
  playGrid,
  presets,
  onClose,
}) => {
  const [title, setTitle] = useState("Grid Logic Puzzle Booklet");
  const [includeNotes, setIncludeNotes] = useState(false);
  const [includeCurrentState, setIncludeCurrentState] = useState(true);
  const [selectedPresetKeys, setSelectedPresetKeys] = useState<string[]>(() =>
    presets.slice(0, 3).map((p) => p.key)
  );
  const [theme, setTheme] = useState<"light" | "print">("light");

  const entries = useMemo(() => {
    const items: { label: string; spec: PuzzleSpec; grid: number[] }[] = [
      {
        label: `Active Workspace (${spec.dims.size}x${spec.dims.size})`,
        spec,
        grid: includeCurrentState ? playGrid : spec.givens,
      },
    ];
    for (const p of presets) {
      if (selectedPresetKeys.includes(p.key)) {
        items.push({
          label: `${p.title} (${p.category})`,
          spec: p.spec,
          grid: p.spec.givens,
        });
      }
    }
    return items;
  }, [spec, playGrid, presets, selectedPresetKeys, includeCurrentState]);

  const htmlDocument = useMemo(() => {
    const cards = entries
      .map((entry, idx) => {
        const notes = includeNotes ? computePencilMarks(entry.spec, entry.grid) : [];
        const svg = buildClientSvg(entry.spec, entry.grid, notes, {
          cellPx: entry.spec.dims.size >= 16 ? 26 : 38,
          marginPx: 22,
          showCoords: true,
          includePlayValues: true,
          includeNotes,
          theme,
        });
        const activeVariants = Object.entries(entry.spec.variants)
          .filter(([, enabled]) => enabled)
          .map(([k]) => k)
          .join(", ");
        return `<section class="card">
  <h2>#${idx + 1}: ${entry.label}</h2>
  <p class="meta">Size: ${entry.spec.dims.size}x${entry.spec.dims.size} | Rules: ${activeVariants || "none"}</p>
  <div class="svg-wrap">${svg}</div>
</section>`;
      })
      .join("\n");

    return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<title>${title}</title>
<style>
  body { font-family: system-ui, sans-serif; margin: 24px; color: #0f172a; }
  h1 { margin-bottom: 16px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(340px, 1fr)); gap: 20px; }
  .card { border: 1px solid #cbd5e1; border-radius: 8px; padding: 14px; page-break-inside: avoid; }
  .card h2 { margin: 0 0 6px; font-size: 16px; }
  .meta { color: #475569; font-size: 12px; margin: 0 0 10px; }
  @media print { body { margin: 8mm; } }
</style>
</head>
<body>
<h1>${title}</h1>
<div class="grid">
${cards}
</div>
</body>
</html>`;
  }, [entries, includeNotes, theme, title]);

  const handleDownloadHtml = () => {
    const blob = new Blob([htmlDocument], { type: "text/html" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "grid-logic-booklet.html";
    a.click();
    URL.revokeObjectURL(url);
  };

  const togglePreset = (key: string) => {
    setSelectedPresetKeys((prev) =>
      prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]
    );
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Printable Booklet Composer"
    >
      <div className="modal-panel modal-wide">
        <div className="modal-header">
          <h2>Printable Puzzle Booklet Composer</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="form-grid" style={{ marginBottom: 12 }}>
          <label>
            Booklet Title
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>
          <label>
            SVG Theme
            <select
              value={theme}
              onChange={(e) => setTheme(e.target.value as "light" | "print")}
            >
              <option value="light">Publication Light</option>
              <option value="print">Print Monochrome</option>
            </select>
          </label>
        </div>

        <div className="toggle-row" style={{ marginBottom: 12 }}>
          <label className="checkbox-inline">
            <input
              type="checkbox"
              checked={includeCurrentState}
              onChange={(e) => setIncludeCurrentState(e.target.checked)}
            />
            Include Current Player Entries
          </label>
          <label className="checkbox-inline">
            <input
              type="checkbox"
              checked={includeNotes}
              onChange={(e) => setIncludeNotes(e.target.checked)}
            />
            Render Peer-Filtered Candidate Notes
          </label>
        </div>

        {presets.length > 0 && (
          <div className="summary-box" style={{ marginBottom: 12 }}>
            <strong>Include Preset Pages ({selectedPresetKeys.length} selected):</strong>
            <div className="preset-check-grid" style={{ display: "flex", flexWrap: "wrap", gap: 8, marginTop: 6 }}>
              {presets.map((p) => (
                <label key={p.key} className="checkbox-inline">
                  <input
                    type="checkbox"
                    checked={selectedPresetKeys.includes(p.key)}
                    onChange={() => togglePreset(p.key)}
                  />
                  {p.title}
                </label>
              ))}
            </div>
          </div>
        )}

        <div className="summary-box" style={{ maxHeight: 240, overflow: "auto", marginBottom: 12 }}>
          <strong>Preview ({entries.length} board(s))</strong>
          <ul>
            {entries.map((e, i) => (
              <li key={i}>
                #{i + 1}: {e.label} ({e.spec.dims.size}x{e.spec.dims.size})
              </li>
            ))}
          </ul>
        </div>

        <div className="action-row">
          <button type="button" className="btn-primary" onClick={handleDownloadHtml}>
            Download Printable HTML Booklet
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => void navigator.clipboard?.writeText(htmlDocument)}
          >
            Copy HTML Source
          </button>
        </div>
      </div>
    </div>
  );
};
