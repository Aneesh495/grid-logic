import React from "react";
import type { SolveApiResponse, TypedCertificate } from "../types";

interface ProofInspectorModalProps {
  solveResp: SolveApiResponse | null;
  onClose: () => void;
}

interface TraceCheckpoint {
  step_id: number;
  depth: number;
  label: string;
  cell?: number | null;
  value?: number | null;
  detail: string;
}

interface ProofTraceView {
  backend: string;
  puzzle_hash: string;
  trace_hash: string;
  coverage: {
    total_checkpoints: number;
    branch_points: number;
    conflict_points: number;
    exhausted_branches: number;
    max_depth: number;
    truncated: boolean;
  };
  checkpoints: TraceCheckpoint[];
}

export const ProofInspectorModal: React.FC<ProofInspectorModalProps> = ({
  solveResp,
  onClose,
}) => {
  const traces: { certKind: string; trace: ProofTraceView }[] = [];
  if (solveResp) {
    for (const c of solveResp.certificates) {
      const rec = c as TypedCertificate & {
        blocked_search_trace?: ProofTraceView;
        unsat_trace?: ProofTraceView;
        exhaustion_trace?: ProofTraceView;
      };
      if (rec.blocked_search_trace) {
        traces.push({ certKind: c.certificate_kind, trace: rec.blocked_search_trace });
      }
      if (rec.unsat_trace) {
        traces.push({ certKind: c.certificate_kind, trace: rec.unsat_trace });
      }
      if (rec.exhaustion_trace) {
        traces.push({ certKind: c.certificate_kind, trace: rec.exhaustion_trace });
      }
    }
  }

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Proof Trace Inspector">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Formal Proof Trace &amp; Checkpoint Coverage</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        {!solveResp || traces.length === 0 ? (
          <p className="muted-note">
            Run Solve &amp; Verify Uniqueness first to inspect branch, conflict, and exhaustion proof checkpoints.
          </p>
        ) : (
          traces.map((entry, idx) => (
            <div key={idx} className="summary-box">
              <strong>
                Certificate: {entry.certKind} ({entry.trace.backend})
              </strong>
              <div className="metrics-grid">
                <span>Checkpoints: {entry.trace.coverage.total_checkpoints}</span>
                <span>Branch Points: {entry.trace.coverage.branch_points}</span>
                <span>Conflicts: {entry.trace.coverage.conflict_points}</span>
                <span>Exhausted Branches: {entry.trace.coverage.exhausted_branches}</span>
                <span>Max Depth: {entry.trace.coverage.max_depth}</span>
                <span>Trace Hash: {entry.trace.trace_hash.slice(0, 16)}...</span>
              </div>

              <div className="history-tree-box">
                <table className="bench-table">
                  <thead>
                    <tr>
                      <th>#</th>
                      <th>Depth</th>
                      <th>Label</th>
                      <th>Detail</th>
                    </tr>
                  </thead>
                  <tbody>
                    {entry.trace.checkpoints.slice(0, 80).map((cp) => (
                      <tr key={cp.step_id}>
                        <td>{cp.step_id}</td>
                        <td>{cp.depth}</td>
                        <td><code>{cp.label}</code></td>
                        <td>{cp.detail}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
