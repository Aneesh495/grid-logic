import React, { useMemo } from "react";
import { buildClientHouses, validateClientSpec } from "../clientSolver";
import type { PuzzleSpec, ValidationDiagnostic } from "../types";
import { findGridConflicts } from "../validation";

interface DiagnosticAuditPanelProps {
  spec: PuzzleSpec;
  playGrid: number[];
  selectedCell: number;
  onSelectCell: (idx: number) => void;
}

/**
 * Live structural, formulation-cost, and conflict audit inspector for active puzzle specs.
 */
export const DiagnosticAuditPanel: React.FC<DiagnosticAuditPanelProps> = ({
  spec,
  playGrid,
  selectedCell,
  onSelectCell,
}) => {
  const audit = useMemo(() => {
    const val = validateClientSpec(spec);
    const playDiags = findGridConflicts(spec, playGrid);
    const houses = buildClientHouses(spec);
    const size = spec.dims.size;
    const totalCells = size * size;
    const givenCount = spec.givens.filter((v) => v > 0).length;
    const emptyCount = totalCells - givenCount;

    let thermoEdges = 0;
    for (const t of spec.thermometers) {
      thermoEdges += Math.max(0, t.cells.length - 1);
    }

    const antiKnightEdges = spec.variants.anti_knight ? Math.max(0, (size - 2) * (size - 1) * 4) : 0;
    const dlxCols = totalCells + houses.length * size;
    const dlxRows = emptyCount * size + givenCount;

    const allDiagnostics: ValidationDiagnostic[] = [...val.diagnostics, ...playDiags];
    return {
      val,
      houses,
      totalCells,
      givenCount,
      emptyCount,
      thermoEdges,
      antiKnightEdges,
      dlxCols,
      dlxRows,
      allDiagnostics,
    };
  }, [spec, playGrid]);

  const size = spec.dims.size;
  const selRow = Math.floor(selectedCell / size) + 1;
  const selCol = (selectedCell % size) + 1;

  return (
    <section className="panel-card" aria-label="Rule Graph and Diagnostic Audit">
      <div className="panel-header-inline">
        <h3>Structural &amp; Formulation Audit</h3>
        <span className={audit.allDiagnostics.length === 0 ? "badge-ok" : "badge-warn"}>
          {audit.allDiagnostics.length === 0
            ? "Zero Issues"
            : `${audit.allDiagnostics.length} Finding(s)`}
        </span>
      </div>

      <div className="metrics-grid summary-box" style={{ marginBottom: 10 }}>
        <span>Focus: R{selRow}C{selCol}</span>
        <span>Givens: {audit.givenCount} / {audit.totalCells}</span>
        <span>Houses: {audit.houses.length}</span>
        <span>Thermo Arcs: {audit.thermoEdges}</span>
        <span>Anti-Knight Pairs: {audit.antiKnightEdges}</span>
        <span>DLX Estimate: {audit.dlxRows} rows x {audit.dlxCols} cols</span>
      </div>

      {audit.val.warnings.length > 0 && (
        <div className="summary-box" style={{ marginBottom: 8 }}>
          {audit.val.warnings.map((w, i) => (
            <p key={i} className="muted-text" style={{ margin: "2px 0" }}>
              Warning: {w}
            </p>
          ))}
        </div>
      )}

      {audit.allDiagnostics.length === 0 ? (
        <p className="muted-text">
          All static schema invariants, variant rules, and current cell assignments are mutually consistent.
        </p>
      ) : (
        <ul className="diag-list" style={{ listStyle: "none", padding: 0, margin: 0 }}>
          {audit.allDiagnostics.map((d, i) => (
            <li
              key={i}
              style={{
                borderLeft: "3px solid #b91c1c",
                padding: "6px 8px",
                marginBottom: 6,
                background: "#fef2f2",
                borderRadius: 4,
              }}
            >
              <div style={{ fontWeight: 600, fontSize: 12 }}>{d.code}</div>
              <div style={{ fontSize: 13 }}>{d.message}</div>
              {d.cell_indices.length > 0 && (
                <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 4 }}>
                  {d.cell_indices.map((c) => (
                    <button
                      key={c}
                      type="button"
                      className="btn-secondary btn-sm"
                      onClick={() => onSelectCell(c)}
                    >
                      R{Math.floor(c / size) + 1}C{(c % size) + 1}
                    </button>
                  ))}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
};
