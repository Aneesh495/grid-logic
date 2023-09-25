import React, { useEffect, useState } from "react";
import { inspectRuleGraphApi, type RuleGraphAuditResponse } from "../api";
import type { PuzzleSpec } from "../types";

interface RuleGraphModalProps {
  spec: PuzzleSpec;
  onClose: () => void;
}

export const RuleGraphModal: React.FC<RuleGraphModalProps> = ({ spec, onClose }) => {
  const [data, setData] = useState<RuleGraphAuditResponse | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void inspectRuleGraphApi(spec)
      .then((res) => {
        if (active) setData(res);
      })
      .catch((e) => {
        if (active) setErr(e instanceof Error ? e.message : String(e));
      });
    return () => {
      active = false;
    };
  }, [spec]);

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Canonical Rule Graph Explorer">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Canonical Rule Graph &amp; Formulation Cost</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        {err && <p className="error-text">Unable to inspect rule graph: {err}</p>}

        {data && (
          <>
            <div className="metrics-grid summary-box">
              <span>Grid Size: {data.graph.size}x{data.graph.size}</span>
              <span>Rule Audit: <strong>{data.audit.valid ? "VALID" : "ISSUES"}</strong></span>
              <span>Houses: {data.audit.house_count}</span>
              <span>Inequality Edges: {data.audit.edge_count}</span>
              <span>Arithmetic Constraints: {data.audit.arithmetic_count}</span>
              <span>Open Cells: {data.cost_estimate.open_cells}</span>
              <span>Est. DLX Matrix: {data.cost_estimate.estimated_dlx_rows} x {data.cost_estimate.estimated_dlx_columns}</span>
              <span>Est. SAT CNF: {data.cost_estimate.estimated_sat_vars} vars, {data.cost_estimate.estimated_sat_clauses} clauses</span>
            </div>

            {data.cost_estimate.advisory_notes.length > 0 && (
              <div className="bifurcation-card">
                {data.cost_estimate.advisory_notes.map((n, i) => (
                  <p key={i} style={{ margin: 0 }}>{n}</p>
                ))}
              </div>
            )}

            {/* Compact SVG Topology Diagram of Active Constraint Layer */}
            <svg width="100%" height="170" viewBox="0 0 680 170" className="rule-graph-svg">
              <rect x="0" y="0" width="680" height="170" fill="#f8fafc" rx="8" />
              {[
                { x: 30, y: 55, title: "Cells", count: `${data.graph.cell_count} nodes`, color: "#dbeafe" },
                { x: 195, y: 55, title: "Houses", count: `${data.audit.house_count} units`, color: "#dcfce7" },
                { x: 360, y: 55, title: "Inequalities", count: `${data.audit.edge_count} edges`, color: "#fef3c7" },
                { x: 525, y: 55, title: "Arithmetic", count: `${data.audit.arithmetic_count} sums`, color: "#f3e8ff" },
              ].map((b, i) => (
                <g key={i}>
                  <rect x={b.x} y={b.y} width="130" height="62" rx="8" fill={b.color} stroke="#334155" strokeWidth="1.5" />
                  <text x={b.x + 65} y={b.y + 26} textAnchor="middle" fontSize="13" fontWeight="700" fill="#0f172a">
                    {b.title}
                  </text>
                  <text x={b.x + 65} y={b.y + 45} textAnchor="middle" fontSize="11" fill="#334155">
                    {b.count}
                  </text>
                  {i < 3 && (
                    <line
                      x1={b.x + 130}
                      y1={b.y + 31}
                      x2={b.x + 165}
                      y2={b.y + 31}
                      stroke="#475569"
                      strokeWidth="2"
                    />
                  )}
                </g>
              ))}
            </svg>

            <details>
              <summary>Inspect Compiled Houses ({data.graph.houses.length})</summary>
              <div className="house-chip-list">
                {data.graph.houses.slice(0, 48).map((h) => (
                  <span key={h.id} className="constraint-chip">
                    {h.label} ({h.kind}, {h.cells.length}c)
                  </span>
                ))}
              </div>
            </details>
          </>
        )}
      </div>
    </div>
  );
};
