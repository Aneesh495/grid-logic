import React from "react";
import type { BifurcationAdvice, DeductionStep, TutorReport } from "../types";

interface TutorPanelProps {
  activeDeduction: DeductionStep | null;
  deductionHistory: DeductionStep[];
  bifurcation: BifurcationAdvice | null;
  fullReport: TutorReport | null;
  busy: boolean;
  onRequestStep: () => void;
  onApplyStep: (step: DeductionStep) => void;
  onRunHumanSolve: () => void;
  onSelectStepForHighlight: (step: DeductionStep | null) => void;
}

export const TutorPanel: React.FC<TutorPanelProps> = ({
  activeDeduction,
  deductionHistory,
  bifurcation,
  fullReport,
  busy,
  onRequestStep,
  onApplyStep,
  onRunHumanSolve,
  onSelectStepForHighlight,
}) => {
  return (
    <section className="panel-card" aria-label="Human Deduction Tutor">
      <h2 className="panel-title">Human Deduction Tutor</h2>
      <p className="muted-note">
        Replayable local propositions without peeking at exact solutions.
      </p>

      <div className="inline-row">
        <button
          type="button"
          className="btn-primary"
          disabled={busy}
          onClick={onRequestStep}
        >
          Request Checked Step (H)
        </button>
        <button
          type="button"
          className="btn-secondary"
          disabled={busy}
          onClick={onRunHumanSolve}
        >
          Run Full Human Tier
        </button>
      </div>

      {activeDeduction && (
        <div className="deduction-card" aria-live="polite">
          <div className="deduction-header">
            <span className="badge badge-tier">{activeDeduction.technique}</span>
            <span className="badge badge-weight">Weight {activeDeduction.weight}</span>
          </div>
          <p className="deduction-text">{activeDeduction.explanation}</p>
          {activeDeduction.highlight_houses.length > 0 && (
            <p className="muted-note">
              Houses: {activeDeduction.highlight_houses.join(", ")}
            </p>
          )}
          <div className="inline-row">
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={() => onApplyStep(activeDeduction)}
            >
              Apply Step
            </button>
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => onSelectStepForHighlight(null)}
            >
              Clear Highlight
            </button>
          </div>
        </div>
      )}

      {bifurcation && (
        <div className="bifurcation-card" role="status" aria-live="polite">
          <strong>Exact Branching Required ({bifurcation.cell_label})</strong>
          <p>{bifurcation.reason}</p>
        </div>
      )}

      {fullReport && (
        <div className="summary-box">
          <strong>Human Solve Summary: {fullReport.status}</strong>
          <div className="metrics-grid">
            <span>Steps: {fullReport.steps.length}</span>
            <span>Max Tier: {fullReport.max_tier}</span>
            <span>Total Weight: {fullReport.total_weight}</span>
            <span>Remaining: {fullReport.remaining_unassigned}</span>
          </div>
        </div>
      )}

      {deductionHistory.length > 0 && (
        <div className="step-log">
          <span className="group-label">Applied Reasoning Steps ({deductionHistory.length})</span>
          <ul>
            {deductionHistory.map((st, idx) => (
              <li key={idx}>
                <button
                  type="button"
                  className="step-link-btn"
                  onClick={() => onSelectStepForHighlight(st)}
                >
                  #{idx + 1} {st.technique} ({st.placements.length} place, {st.eliminations.length} elim)
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
};
