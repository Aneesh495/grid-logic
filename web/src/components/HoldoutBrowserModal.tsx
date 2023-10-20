import React, { useEffect, useState } from "react";
import { batchSolveApi, fetchHoldoutsApi, type BatchSolveResultItem, type HoldoutFixture } from "../api";
import type { PuzzleSpec } from "../types";

interface HoldoutBrowserModalProps {
  onLoadHoldout: (spec: PuzzleSpec, title: string) => void;
  onClose: () => void;
}

export const HoldoutBrowserModal: React.FC<HoldoutBrowserModalProps> = ({
  onLoadHoldout,
  onClose,
}) => {
  const [fixtures, setFixtures] = useState<HoldoutFixture[]>([]);
  const [batchResults, setBatchResults] = useState<Record<string, BatchSolveResultItem>>({});
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void fetchHoldoutsApi()
      .then(setFixtures)
      .catch((e) => setErr(e instanceof Error ? e.message : String(e)));
  }, []);

  const handleRunBatch = async () => {
    if (fixtures.length === 0) return;
    setBusy(true);
    setErr(null);
    try {
      const res = await batchSolveApi(
        fixtures.map((f) => ({ id: f.id, spec: f.spec, strategy: "auto" })),
        2500
      );
      const map: Record<string, BatchSolveResultItem> = {};
      for (const r of res.results) map[r.id] = r;
      setBatchResults(map);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Holdout Benchmark Library">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Holdout Benchmark &amp; Diagnostic Library</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <p className="muted-note">
          Curated expert hard, multi-solution, UNSAT, multi-variant, and large-profile holdout boards with clear provenance.
        </p>

        <div className="inline-row">
          <button
            type="button"
            className="btn-primary btn-sm"
            disabled={busy || fixtures.length === 0}
            onClick={() => void handleRunBatch()}
          >
            {busy ? "Running Batch Verification..." : "Verify All Holdouts via Batch Solver"}
          </button>
        </div>

        {err && <p className="error-text">{err}</p>}

        <table className="bench-table">
          <thead>
            <tr>
              <th>Fixture</th>
              <th>Size</th>
              <th>Expected</th>
              <th>Observed</th>
              <th>Time</th>
              <th>Action</th>
            </tr>
          </thead>
          <tbody>
            {fixtures.map((f) => {
              const obs = batchResults[f.id];
              return (
                <tr key={f.id}>
                  <td>
                    <strong>{f.title}</strong>
                    <div className="muted-note">{f.attribution}</div>
                  </td>
                  <td>{f.spec.dims.size}x{f.spec.dims.size}</td>
                  <td>{f.expectation}</td>
                  <td>
                    {obs ? (
                      <span className={obs.all_verified ? "verdict-pass" : "verdict-fail"}>
                        {obs.status} ({obs.all_verified ? "verified" : "rejected"})
                      </span>
                    ) : (
                      "-"
                    )}
                  </td>
                  <td>{obs ? `${obs.elapsed_ms}ms` : "-"}</td>
                  <td>
                    <button
                      type="button"
                      className="btn-secondary btn-sm"
                      onClick={() => {
                        onLoadHoldout(f.spec, f.title);
                        onClose();
                      }}
                    >
                      Load
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
