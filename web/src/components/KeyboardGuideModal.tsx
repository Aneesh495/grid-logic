import React from "react";

interface KeyboardGuideModalProps {
  onClose: () => void;
}

export const KeyboardGuideModal: React.FC<KeyboardGuideModalProps> = ({ onClose }) => {
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Keyboard and Accessibility Guide">
      <div className="modal-panel">
        <div className="modal-header">
          <h2>Keyboard, Mobile, &amp; Screen-Reader Guide</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <table className="bench-table">
          <thead>
            <tr>
              <th>Input / Shortcut</th>
              <th>Action</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>Arrow Keys</td>
              <td>Move selection across grid cells (wraps cleanly at edges)</td>
            </tr>
            <tr>
              <td>1-9, A-Z (where available)</td>
              <td>Enter symbol or toggle pencil-mark candidate when Notes is ON. For numeric symbols 36-64, Tab to the labeled keypad button and press Enter or Space.</td>
            </tr>
            <tr>
              <td>Backspace / Delete / 0</td>
              <td>Clear selected editable cell or given in Edit Givens mode</td>
            </tr>
            <tr>
              <td>Alt+N (or N when not a symbol)</td>
              <td>Toggle Candidate Notes mode</td>
            </tr>
            <tr>
              <td>Alt+H (or H when not a symbol)</td>
              <td>Request next checked local deduction step from Human Tutor</td>
            </tr>
            <tr>
              <td>Ctrl+Z / Cmd+Z</td>
              <td>Undo to parent node in branching history tree</td>
            </tr>
            <tr>
              <td>Ctrl+Y / Cmd+Y</td>
              <td>Redo along active branch in history tree</td>
            </tr>
          </tbody>
        </table>

        <div className="summary-box">
          <strong>Screen-Reader &amp; Mobile Support</strong>
          <p className="muted-note">
            Every cell exposes ARIA gridcell coordinates, region membership, given/entered values, candidate notes, killer cage sums, and knight-peer markers. Status changes and tutor steps announce through polite live regions. On narrow viewports, the inspector stacks cleanly beneath the on-screen touch keypad.
          </p>
        </div>
      </div>
    </div>
  );
};
