import React, { useState } from "react";
import { formatCompactGrid, parseCompactIntoSpec } from "../formats";
import type { BranchingHistory } from "../history";
import type { PuzzleSpec, SavedSession } from "../types";

interface HistoryPanelProps {
  spec: PuzzleSpec;
  playGrid: number[];
  history: BranchingHistory;
  savedSessions: SavedSession[];
  onUndo: () => void;
  onRedo: () => void;
  onJumpNode: (nodeId: string) => void;
  onSaveSession: (title: string) => void;
  onLoadSession: (session: SavedSession) => void;
  onImportSpec: (spec: PuzzleSpec, label: string) => void;
}

export const HistoryPanel: React.FC<HistoryPanelProps> = ({
  spec,
  playGrid,
  history,
  savedSessions,
  onUndo,
  onRedo,
  onJumpNode,
  onSaveSession,
  onLoadSession,
  onImportSpec,
}) => {
  const [sessionTitle, setSessionTitle] = useState("Lab Session");
  const [pasteText, setPasteText] = useState("");
  const [pasteErr, setPasteErr] = useState<string | null>(null);
  const [exportOut, setExportOut] = useState("");

  const renderTree = (nodeId: string, depth: number): React.ReactNode => {
    const node = history.nodes[nodeId];
    if (!node) return null;
    const isActive = nodeId === history.activeId;
    return (
      <div key={nodeId} style={{ marginLeft: depth * 14 }} className="history-node-item">
        <button
          type="button"
          className={`history-node-btn ${isActive ? "active" : ""}`}
          onClick={() => onJumpNode(nodeId)}
        >
          {isActive ? "* " : ""}
          {node.label}
        </button>
        {node.childrenIds.map((cid) => renderTree(cid, depth + 1))}
      </div>
    );
  };

  const handlePaste = () => {
    setPasteErr(null);
    try {
      const next = parseCompactIntoSpec(pasteText, spec);
      onImportSpec(next, "Imported from paste");
      setPasteText("");
    } catch (e) {
      setPasteErr(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <section className="panel-card" aria-label="Branching History and Persistence">
      <h2 className="panel-title">Branching History &amp; Save/Export</h2>

      <div className="inline-row">
        <button type="button" className="btn-secondary btn-sm" onClick={onUndo}>
          Undo (Ctrl+Z)
        </button>
        <button type="button" className="btn-secondary btn-sm" onClick={onRedo}>
          Redo (Ctrl+Y)
        </button>
      </div>

      <div className="history-tree-box" aria-label="Branching history tree">
        {renderTree(history.rootId, 0)}
      </div>

      <div className="inline-row">
        <input
          type="text"
          value={sessionTitle}
          onChange={(e) => setSessionTitle(e.target.value)}
          aria-label="Session title"
        />
        <button
          type="button"
          className="btn-primary btn-sm"
          onClick={() => onSaveSession(sessionTitle)}
        >
          Save Session
        </button>
      </div>

      {savedSessions.length > 0 && (
        <div className="session-list">
          <span className="group-label">Saved Sessions ({savedSessions.length})</span>
          {savedSessions.map((s) => (
            <button
              key={s.session_id}
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => onLoadSession(s)}
            >
              Restore: {s.title}
            </button>
          ))}
        </div>
      )}

      <hr className="divider" />

      <div className="field-group">
        <span className="group-label">Paste / Export Puzzle</span>
        <textarea
          rows={3}
          placeholder="Paste 81-char grid string or Canonical JSON..."
          value={pasteText}
          onChange={(e) => setPasteText(e.target.value)}
        />
        <div className="inline-row">
          <button type="button" className="btn-secondary btn-sm" onClick={handlePaste}>
            Import Paste
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setExportOut(formatCompactGrid(playGrid, spec.dims.size))}
          >
            Export Compact
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setExportOut(JSON.stringify(spec, null, 2))}
          >
            Export JSON
          </button>
        </div>
        {pasteErr && <p className="error-text">{pasteErr}</p>}
        {exportOut && (
          <textarea
            rows={3}
            readOnly
            value={exportOut}
            aria-label="Exported puzzle text"
          />
        )}
      </div>
    </section>
  );
};
