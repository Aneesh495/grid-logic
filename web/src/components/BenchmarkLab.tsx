import React from "react";
import type { HeuristicComparisonRow } from "../types";

interface BenchmarkLabProps {
  rows: HeuristicComparisonRow[];
  busy: boolean;
  onRunComparison: () => void;
}

export const BenchmarkLab: React.FC<BenchmarkLabProps> = ({
  rows,
  busy,
  onRunComparison,
}) => {
  const maxNodes = Math.max(1, ...rows.map((r) => r.nodes));
  const maxConflicts = Math.max(1, ...rows.map((r) => r.conflicts));

  return (
    <div className="benchmark-lab">
      <div className="inline-row">
        <button
          type="button"
          className="btn-secondary btn-sm"
          disabled={busy}
          onClick={onRunComparison}
        >
          Refresh Heuristic Charts
        </button>
      </div>

      {rows.length > 0 && (
        <div className="chart-box">
          <span className="group-label">Search Nodes &amp; Conflicts Comparison</span>
          <svg
            width="100%"
            height={rows.length * 38 + 24}
            viewBox={`0 0 560 ${rows.length * 38 + 24}`}
            role="img"
            aria-label="Bar chart comparing solver heuristic search nodes"
          >
            {rows.map((r, idx) => {
              const y = idx * 38 + 8;
              const nodeW = Math.max(4, Math.round((r.nodes / maxNodes) * 240));
              const confW = Math.max(2, Math.round((r.conflicts / maxConflicts) * 180));
              return (
                <g key={idx}>
                  <text x={4} y={y + 13} fontSize="11" fill="#0f172a" fontWeight="600">
                    {r.label}
                  </text>
                  <rect x={210} y={y + 2} width={nodeW} height={11} rx={3} fill="#2563eb" />
                  <text x={216 + nodeW} y={y + 11} fontSize="10" fill="#1e3a8a">
                    {r.nodes} nodes ({r.elapsed_ms}ms)
                  </text>
                  <rect x={210} y={y + 16} width={confW} height={9} rx={3} fill="#f59e0b" />
                  <text x={216 + confW} y={y + 24} fontSize="10" fill="#92400e">
                    {r.conflicts} conflicts
                  </text>
                </g>
              );
            })}
          </svg>
        </div>
      )}
    </div>
  );
};
