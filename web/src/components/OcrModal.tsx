import React, { useState } from "react";
import { ocrImportApi, ocrSamplePngApi } from "../api";
import { labelToSymbol, symbolToLabel } from "../formats";
import type { OcrImportResult, PuzzleSpec } from "../types";

interface OcrModalProps {
  spec: PuzzleSpec;
  onImportGivens: (givens: number[]) => void;
  onClose: () => void;
}

export const OcrModal: React.FC<OcrModalProps> = ({
  spec,
  onImportGivens,
  onClose,
}) => {
  const size = spec.dims.size;
  const [threshold, setThreshold] = useState(0.7);
  const [ocrResult, setOcrResult] = useState<OcrImportResult | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const runOcr = async (base64: string) => {
    setBusy(true);
    setErr(null);
    try {
      const res = await ocrImportApi({ imageBase64: base64, size, threshold });
      setOcrResult(res);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = String(reader.result || "");
      setPreviewUrl(dataUrl);
      const b64 = dataUrl.split(",")[1] || dataUrl;
      void runOcr(b64);
    };
    reader.readAsDataURL(file);
  };

  const handleRenderSample = async () => {
    setBusy(true);
    setErr(null);
    try {
      const sample = await ocrSamplePngApi(spec.givens, size);
      setPreviewUrl(`data:image/png;base64,${sample.png_base64}`);
      await runOcr(sample.png_base64);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };

  const updateCellOverride = (cellIdx: number, rawSymbol: string, newConf: number) => {
    if (!ocrResult) return;
    const parsed = labelToSymbol(rawSymbol, size);
    if (parsed === null) return;
    const nextCells = ocrResult.cells.map((c) => {
      if (c.cell_index !== cellIdx) return c;
      return {
        ...c,
        user_override: parsed,
        user_confidence: newConf,
        requires_review: newConf < threshold,
      };
    });
    setOcrResult({
      ...ocrResult,
      cells: nextCells,
      low_confidence_indices: nextCells
        .filter((c) => c.requires_review)
        .map((c) => c.cell_index),
    });
  };

  const commitImport = () => {
    if (!ocrResult) return;
    const nextGivens = ocrResult.cells.map(
      (c) => c.user_override ?? c.predicted_symbol
    );
    onImportGivens(nextGivens);
    onClose();
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="OCR Image Import">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Optional Grid Image OCR Import (Editable Confidence)</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <p className="muted-note">
          Upload a PNG or PGM/PPM grid image (for {size}x{size}), or synthesize a PNG from the current board to inspect confidence scores and edit any cell before importing.
        </p>

        <div className="inline-row">
          <input
            type="file"
            accept=".png,.pgm,.ppm,image/png"
            onChange={handleFileChange}
            aria-label="Upload puzzle grid image"
          />
          <button
            type="button"
            className="btn-secondary btn-sm"
            disabled={busy}
            onClick={handleRenderSample}
          >
            Test with Rendered Board PNG
          </button>
          <label className="small-label">
            Confidence Threshold ({threshold.toFixed(2)})
            <input
              type="range"
              min={0.3}
              max={0.95}
              step={0.05}
              value={threshold}
              onChange={(e) => setThreshold(Number(e.target.value))}
            />
          </label>
        </div>

        {err && <p className="error-text">{err}</p>}

        {previewUrl && (
          <div className="ocr-preview-row">
            <img src={previewUrl} alt="Uploaded puzzle grid preview" className="ocr-img-preview" />
          </div>
        )}

        {ocrResult && (
          <div className="ocr-review-area">
            <p className="muted-note">
              Image {ocrResult.image_width}x{ocrResult.image_height} | Cells needing review:{" "}
              <strong>{ocrResult.low_confidence_indices.length}</strong>
            </p>
            <div
              className="ocr-edit-grid"
              style={{ gridTemplateColumns: `repeat(${size}, minmax(34px, 1fr))` }}
            >
              {ocrResult.cells.map((cell) => {
                const effSym = cell.user_override ?? cell.predicted_symbol;
                const effConf = cell.user_confidence ?? cell.confidence;
                const tierClass =
                  effConf >= 0.85
                    ? "conf-high"
                    : effConf >= threshold
                    ? "conf-mid"
                    : "conf-low";
                return (
                  <div key={cell.cell_index} className={`ocr-cell-box ${tierClass}`}>
                    <input
                      type="text"
                      aria-label={`OCR R${cell.row + 1}C${cell.col + 1} symbol`}
                      value={effSym === 0 ? "" : symbolToLabel(effSym, size)}
                      placeholder="."
                      maxLength={2}
                      onChange={(e) =>
                        updateCellOverride(cell.cell_index, e.target.value || ".", 1.0)
                      }
                    />
                    <input
                      type="number"
                      aria-label={`OCR R${cell.row + 1}C${cell.col + 1} confidence`}
                      min={0}
                      max={1}
                      step={0.05}
                      value={Number(effConf.toFixed(2))}
                      onChange={(e) =>
                        updateCellOverride(
                          cell.cell_index,
                          effSym === 0 ? "." : symbolToLabel(effSym, size),
                          Math.max(0, Math.min(1, Number(e.target.value)))
                        )
                      }
                    />
                  </div>
                );
              })}
            </div>

            <div className="inline-row">
              <button type="button" className="btn-primary" onClick={commitImport}>
                Import Reviewed Givens into Editor
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
