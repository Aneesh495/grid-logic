import React, { useState } from "react";
import { BenchmarkLab } from "./BenchmarkLab";
import type {
  HeuristicComparisonRow,
  PuzzleSpec,
  SolveApiResponse,
  SolverStrategy,
  TypedCertificate,
  VerificationVerdict,
} from "../types";

interface SolverPanelProps {
  spec: PuzzleSpec;
  solveResp: SolveApiResponse | null;
  heuristics: HeuristicComparisonRow[];
  busy: boolean;
  onSolve: (strategy: SolverStrategy, limit: number, maxTimeMs: number) => void;
  onCancel: () => void;
  onApplySolution: (solution: number[]) => void;
  onCompareHeuristics: () => void;
  onVerifyExternal: (cert: TypedCertificate) => Promise<VerificationVerdict>;
}

export const SolverPanel: React.FC<SolverPanelProps> = ({
  solveResp,
  heuristics,
  busy,
  onSolve,
  onCancel,
  onApplySolution,
  onCompareHeuristics,
  onVerifyExternal,
}) => {
  const [strategy, setStrategy] = useState<SolverStrategy>("auto");
  const [limit, setLimit] = useState(2);
  const [maxTimeMs, setMaxTimeMs] = useState(5000);
  const [extCertText, setExtCertText] = useState("");
  const [extVerdict, setExtVerdict] = useState<VerificationVerdict | null>(null);
  const [extErr, setExtErr] = useState<string | null>(null);

  const witnessSolution = solveResp?.certificates.find(
    (c) => Array.isArray(c.solution) && c.solution.length > 0
  )?.solution;

  const multipleWitnesses =
    solveResp?.certificates.find((c) => c.certificate_kind === "count")?.witnesses ?? [];

  const handleVerifyExternal = async () => {
    setExtErr(null);
    setExtVerdict(null);
    try {
      const parsed = JSON.parse(extCertText) as TypedCertificate;
      const verdict = await onVerifyExternal(parsed);
      setExtVerdict(verdict);
    } catch (e) {
      setExtErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <section className="panel-card" aria-label="Exact Solver and Proof Verifier">
      <h2 className="panel-title">Exact Solver &amp; Verifier</h2>

      <div className="inline-row">
        <label className="small-label">
          Backend
          <select
            value={strategy}
            onChange={(e) => setStrategy(e.target.value as SolverStrategy)}
          >
            <option value="auto">Auto (DLX / CP)</option>
            <option value="dlx">Exact Cover (DLX)</option>
            <option value="sat">CDCL SAT</option>
            <option value="cp_trail">CP Trail (MRV+Degree)</option>
          </select>
        </label>
        <label className="small-label">
          Solution Limit
          <input
            type="number"
            min={1}
            max={16}
            value={limit}
            onChange={(e) => setLimit(Number(e.target.value))}
          />
        </label>
        <label className="small-label">
          Budget (ms)
          <input
            type="number"
            min={50}
            max={60000}
            value={maxTimeMs}
            onChange={(e) => setMaxTimeMs(Number(e.target.value))}
          />
        </label>
      </div>

      <div className="inline-row">
        <button
          type="button"
          className="btn-primary"
          disabled={busy}
          onClick={() => onSolve(strategy, limit, maxTimeMs)}
        >
          Solve &amp; Verify Uniqueness
        </button>
        {busy && (
          <button type="button" className="btn-danger" onClick={onCancel}>
            Cancel
          </button>
        )}
        <button
          type="button"
          className="btn-secondary"
          disabled={busy}
          onClick={onCompareHeuristics}
        >
          Compare Heuristics
        </button>
      </div>

      {solveResp && (
        <div className="solve-result-box" aria-live="polite">
          <div className="metrics-grid">
            <span>Status: <strong>{solveResp.status}</strong></span>
            <span>Time: {solveResp.elapsed_ms} ms</span>
            <span>Nodes: {solveResp.nodes}</span>
            <span>Conflicts: {solveResp.conflicts}</span>
          </div>

          {solveResp.verifier_verdicts.map((v, i) => (
            <div
              key={i}
              className={v.accepted ? "verdict-pass" : "verdict-fail"}
            >
              Independent Verifier #{i + 1}: {v.accepted ? "ACCEPTED" : "REJECTED"} ({v.reason})
              {v.checked_oracle_replay ? " [Oracle Replayed]" : ""}
            </div>
          ))}

          {witnessSolution && (
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={() => onApplySolution(witnessSolution)}
            >
              Reveal Witness Solution on Grid
            </button>
          )}

          {multipleWitnesses.length > 1 && (
            <div className="witness-switch-row">
              <span>Ambiguous Witnesses ({multipleWitnesses.length}):</span>
              {multipleWitnesses.map((w, idx) => (
                <button
                  key={idx}
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => onApplySolution(w)}
                >
                  Witness #{idx + 1}
                </button>
              ))}
            </div>
          )}

          {solveResp.certificates.length > 0 && (
            <details className="cert-details">
              <summary>Inspect Typed Certificates ({solveResp.certificates.length})</summary>
              <pre>{JSON.stringify(solveResp.certificates, null, 2)}</pre>
            </details>
          )}
        </div>
      )}

      {heuristics.length > 0 && (
        <div className="table-wrap">
          <span className="group-label">Heuristic Comparison</span>
          <BenchmarkLab
            rows={heuristics}
            busy={busy}
            onRunComparison={onCompareHeuristics}
          />
          <table className="bench-table">
            <thead>
              <tr>
                <th>Configuration</th>
                <th>Status</th>
                <th>Nodes</th>
                <th>Conflicts</th>
                <th>Time</th>
              </tr>
            </thead>
            <tbody>
              {heuristics.map((h, i) => (
                <tr key={i}>
                  <td>{h.label}</td>
                  <td>{h.status}</td>
                  <td>{h.nodes}</td>
                  <td>{h.conflicts}</td>
                  <td>{h.elapsed_ms}ms</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <details className="external-verify-box">
        <summary>Verify External Certificate JSON</summary>
        <textarea
          rows={4}
          placeholder="Paste external TypedCertificate JSON..."
          value={extCertText}
          onChange={(e) => setExtCertText(e.target.value)}
        />
        <button type="button" className="btn-secondary btn-sm" onClick={handleVerifyExternal}>
          Run Independent Checker
        </button>
        {extErr && <p className="error-text">{extErr}</p>}
        {extVerdict && (
          <p className={extVerdict.accepted ? "verdict-pass" : "verdict-fail"}>
            {extVerdict.accepted ? "ACCEPTED" : "REJECTED"}: {extVerdict.reason}
          </p>
        )}
      </details>
    </section>
  );
};
