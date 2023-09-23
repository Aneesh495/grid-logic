import React from "react";

interface BoardToolbarProps {
  size: number;
  filledCount: number;
  notesCount: number;
  showConflicts: boolean;
  conflictCount: number;
  onAutoFillNotes: () => void;
  onClearNotes: () => void;
  onResetPlayEntries: () => void;
  onToggleConflicts: () => void;
  onOpenRuleGraph: () => void;
  onOpenSvgExport: () => void;
  onOpenSukakuModal: () => void;
  onOpenKeyboardHelp: () => void;
}

export const BoardToolbar: React.FC<BoardToolbarProps> = ({
  size,
  filledCount,
  notesCount,
  showConflicts,
  conflictCount,
  onAutoFillNotes,
  onClearNotes,
  onResetPlayEntries,
  onToggleConflicts,
  onOpenRuleGraph,
  onOpenSvgExport,
  onOpenSukakuModal,
  onOpenKeyboardHelp,
}) => {
  const total = size * size;
  return (
    <div className="board-toolbar" role="toolbar" aria-label="Board actions and inspection tools">
      <div className="toolbar-stats">
        <span>
          Filled: <strong>{filledCount}/{total}</strong>
        </span>
        <span>
          Noted cells: <strong>{notesCount}</strong>
        </span>
        {showConflicts && (
          <span className={conflictCount > 0 ? "conflict-pill" : "ok-pill"}>
            Conflicts: {conflictCount}
          </span>
        )}
      </div>

      <div className="toolbar-buttons">
        <button type="button" className="btn-secondary btn-sm" onClick={onAutoFillNotes}>
          Auto-Fill Notes
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onClearNotes}>
          Clear Notes
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onResetPlayEntries}>
          Reset Entries
        </button>
        <button
          type="button"
          className={showConflicts ? "btn-primary btn-sm" : "btn-secondary btn-sm"}
          aria-pressed={showConflicts}
          onClick={onToggleConflicts}
        >
          Check Conflicts
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onOpenRuleGraph}>
          Rule Graph
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onOpenSvgExport}>
          Export SVG
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onOpenSukakuModal}>
          Codecs
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onOpenKeyboardHelp}>
          Shortcuts
        </button>
      </div>
    </div>
  );
};
