import React, { useMemo } from "react";
import { solveClientTutor } from "../clientTutor";
import type { PuzzleSpec, TutorReport } from "../types";

interface DifficultyBreakdownModalProps {
  spec: PuzzleSpec;
  tutorReport: TutorReport | null;
  onClose: () => void;
}

function classifyDifficulty(score: number, maxTier: string, bifurcationNeeded: boolean): {
  label: string;
  color: string;
} {
  if (bifurcationNeeded || score >= 1400 || maxTier.includes("6")) {
    return { label: "Master / Bifurcation", color: "#991b1b" };
  }
  if (score >= 900 || maxTier.includes("5")) {
    return { label: "Expert", color: "#c2410c" };
  }
  if (score >= 550 || maxTier.includes("3")) {
    return { label: "Hard", color: "#b45309" };
  }
  if (score >= 300 || maxTier.includes("2")) {
    return { label: "Medium", color: "#1d4ed8" };
  }
  return { label: "Gentle / Easy", color: "#047857" };
}

/**
 * Calibrates puzzle difficulty from human deduction step traces and displays technique bars.
 */
export const DifficultyBreakdownModal: React.FC<DifficultyBreakdownModalProps> = ({
  spec,
  tutorReport,
  onClose,
}) => {
  const report = useMemo(() => {
    if (tutorReport && tutorReport.steps.length > 0) return tutorReport;
    return solveClientTutor(spec, 300);
  }, [spec, tutorReport]);

  const techniqueEntries = useMemo(() => {
    return Object.entries(report.technique_counts).sort((a, b) => b[1] - a[1]);
  }, [report.technique_counts]);

  const maxCount = Math.max(1, ...techniqueEntries.map(([, cnt]) => cnt));
  const tierInfo = classifyDifficulty(
    report.total_weight,
    report.max_tier,
    report.status === "bifurcation_required"
  );

  const givensCount = spec.givens.filter((v) => v > 0).length;
  const variantCount = Object.values(spec.variants).filter(Boolean).length;

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Difficulty Calibration Breakdown"
    >
      <div className="modal-panel modal-wide">
        <div className="modal-header">
          <h2>Multi-Factor Difficulty Calibration</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="summary-box metrics-grid" style={{ marginBottom: 14 }}>
          <span>
            Calibrated Rating:{" "}
            <strong style={{ color: tierInfo.color }}>{tierInfo.label}</strong>
          </span>
          <span>Total Logic Weight: {report.total_weight}</span>
          <span>Highest Tier: {report.max_tier}</span>
          <span>Tutor Status: {report.status}</span>
          <span>Steps Executed: {report.steps.length}</span>
          <span>Remaining Open Cells: {report.remaining_unassigned}</span>
          <span>Initial Givens: {givensCount} / {spec.dims.size * spec.dims.size}</span>
          <span>Active Rule Plugins: {variantCount}</span>
        </div>

        <h3>Technique Frequency Histogram</h3>
        {techniqueEntries.length === 0 ? (
          <p className="muted-text">
            No deterministic steps were applied yet (either already solved or immediate bifurcation required).
          </p>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8, marginBottom: 12 }}>
            {techniqueEntries.map(([name, count]) => {
              const pct = Math.round((count / maxCount) * 100);
              return (
                <div key={name}>
                  <div
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      fontSize: 13,
                      marginBottom: 2,
                    }}
                  >
                    <span>{name}</span>
                    <strong>{count} step(s)</strong>
                  </div>
                  <div
                    style={{
                      height: 10,
                      background: "#e2e8f0",
                      borderRadius: 6,
                      overflow: "hidden",
                    }}
                  >
                    <div
                      style={{
                        width: `${pct}%`,
                        height: "100%",
                        background: "#2563eb",
                      }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {report.bifurcation && (
          <div className="bifurcation-card">
            <strong>Bifurcation Bottleneck:</strong> {report.bifurcation.reason}
          </div>
        )}
      </div>
    </div>
  );
};
