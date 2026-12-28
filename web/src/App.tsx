import React, { useCallback, useEffect, useState } from "react";
import {
  cancelSolveApi,
  compareHeuristicsApi,
  fetchPresets,
  generatePuzzleApi,
  listSessionsApi,
  saveSessionApi,
  solvePuzzleApi,
  tutorSolveApi,
  tutorStepApi,
  validateSpecApi,
  verifyCertificateApi,
} from "./api";
import { BoardToolbar } from "./components/BoardToolbar";
import { BookletExportModal } from "./components/BookletExportModal";
import { ConstraintInspector } from "./components/ConstraintInspector";
import { CorpusExplorerModal } from "./components/CorpusExplorerModal";
import { DiagnosticAuditPanel } from "./components/DiagnosticAuditPanel";
import { DifficultyBreakdownModal } from "./components/DifficultyBreakdownModal";
import { GeneratorPanel } from "./components/GeneratorPanel";
import { GridBoard } from "./components/GridBoard";
import { HistoryPanel } from "./components/HistoryPanel";
import { HoldoutBrowserModal } from "./components/HoldoutBrowserModal";
import { KeyboardGuideModal } from "./components/KeyboardGuideModal";
import { KillerCageWizardModal } from "./components/KillerCageWizardModal";
import { OcrModal } from "./components/OcrModal";
import { ProofInspectorModal } from "./components/ProofInspectorModal";
import { RuleEditor } from "./components/RuleEditor";
import { RuleGraphModal } from "./components/RuleGraphModal";
import { SolverPanel } from "./components/SolverPanel";
import { SvgExportModal } from "./components/SvgExportModal";
import { SukakuCodecModal } from "./components/SukakuCodecModal";
import { TutorPanel } from "./components/TutorPanel";
import { VariantGuideModal } from "./components/VariantGuideModal";
import { solveClientPuzzle, validateClientSpec } from "./clientSolver";
import { nextClientTutorStep, solveClientTutor } from "./clientTutor";
import { createEmptySpec, labelToSymbol, symbolToLabel } from "./formats";
import { OFFLINE_BUILTIN_PRESETS } from "./puzzlePresets";
import { computePencilMarks, findGridConflicts } from "./validation";
import {
  BranchingHistory,
  createInitialHistory,
  jumpToHistoryNode,
  pushHistoryBranch,
  stepRedo,
  stepUndo,
} from "./history";
import type {
  BifurcationAdvice,
  DeductionStep,
  EditorToolMode,
  HeuristicComparisonRow,
  PuzzlePreset,
  PuzzleSpec,
  SavedSession,
  SolveApiResponse,
  SolverStrategy,
  TutorReport,
  ValidationReport,
} from "./types";

type TabId = "tutor" | "solver" | "rules" | "generator" | "history";

export const App: React.FC = () => {
  const initialSpec = createEmptySpec(3, 3, false);
  const [history, setHistory] = useState<BranchingHistory>(() =>
    createInitialHistory(initialSpec, "Blank 9x9")
  );
  const activeNode = history.nodes[history.activeId];
  const spec = activeNode.spec;
  const playGrid = activeNode.playGrid;
  const notes = activeNode.notes;
  const eliminations = activeNode.eliminations;

  const [presets, setPresets] = useState<PuzzlePreset[]>(OFFLINE_BUILTIN_PRESETS);
  const [savedSessions, setSavedSessions] = useState<SavedSession[]>([]);
  const [selection, setSelectedCell] = useState(0);
  const selectedCell = selection < spec.dims.size * spec.dims.size ? selection : 0;
  const [notesMode, setNotesMode] = useState(false);
  const [toolMode, setToolMode] = useState<EditorToolMode>("play");
  const [jigsawBrush, setJigsawBrush] = useState(0);
  const [draftCells, setDraftCells] = useState<number[]>([]);
  const [activeTab, setActiveTab] = useState<TabId>("tutor");
  const [highContrast, setHighContrast] = useState(false);
  const [zoomScale, setZoomScale] = useState(1.0);
  const [showOcr, setShowOcr] = useState(false);
  const [showRuleGraph, setShowRuleGraph] = useState(false);
  const [showSvgExport, setShowSvgExport] = useState(false);
  const [showSukakuModal, setShowSukakuModal] = useState(false);
  const [showKeyboardHelp, setShowKeyboardHelp] = useState(false);
  const [showHoldouts, setShowHoldouts] = useState(false);
  const [showProofInspector, setShowProofInspector] = useState(false);
  const [showBooklet, setShowBooklet] = useState(false);
  const [showVariantGuide, setShowVariantGuide] = useState(false);
  const [showDifficulty, setShowDifficulty] = useState(false);
  const [showCorpusExplorer, setShowCorpusExplorer] = useState(false);
  const [showKillerWizard, setShowKillerWizard] = useState(false);
  const [showConflicts, setShowConflicts] = useState(true);

  const [validation, setValidation] = useState<ValidationReport | null>(null);
  const [solveResp, setSolveResp] = useState<SolveApiResponse | null>(null);
  const [heuristics, setHeuristics] = useState<HeuristicComparisonRow[]>([]);
  const [activeDeduction, setActiveDeduction] = useState<DeductionStep | null>(null);
  const [deductionHistory, setDeductionHistory] = useState<DeductionStep[]>([]);
  const [bifurcation, setBifurcation] = useState<BifurcationAdvice | null>(null);
  const [tutorReport, setTutorReport] = useState<TutorReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [activeReqId, setActiveReqId] = useState<string | null>(null);
  const [liveStatus, setLiveStatus] = useState("Ready");

  useEffect(() => {
    void fetchPresets()
      .then((list) => {
        if (list.length > 0) {
          setPresets(list);
          setHistory(createInitialHistory(list[0].spec, list[0].title));
          setLiveStatus(`Loaded preset: ${list[0].title}`);
        }
      })
      .catch(() => {
        setPresets(OFFLINE_BUILTIN_PRESETS);
        setHistory(
          createInitialHistory(OFFLINE_BUILTIN_PRESETS[0].spec, OFFLINE_BUILTIN_PRESETS[0].title)
        );
        setLiveStatus("Loaded offline preset library (backend unreachable)");
      });

    void listSessionsApi()
      .then(setSavedSessions)
      .catch(() => {
        const raw = localStorage.getItem("grid_logic_sessions");
        if (raw) {
          try {
            setSavedSessions(JSON.parse(raw) as SavedSession[]);
          } catch {
            // ignore corrupt localStorage
          }
        }
      });
  }, []);

  useEffect(() => {
    let active = true;
    void validateSpecApi(spec)
      .then((res) => {
        if (active) setValidation(res.validation);
      })
      .catch(() => {
        if (active) setValidation(validateClientSpec(spec));
      });
    return () => {
      active = false;
    };
  }, [spec]);

  const commitState = useCallback(
    (
      label: string,
      nextSpec: PuzzleSpec,
      nextGrid: number[],
      nextNotes: number[][],
      nextElims: [number, number][]
    ) => {
      setHistory((prev) =>
        pushHistoryBranch(prev, label, nextSpec, nextGrid, nextNotes, nextElims)
      );
    },
    []
  );

  const handleLoadSpec = useCallback((nextSpec: PuzzleSpec, label: string) => {
    setHistory(createInitialHistory(nextSpec, label));
    setSelectedCell(0);
    setDraftCells([]);
    setSolveResp(null);
    setHeuristics([]);
    setActiveDeduction(null);
    setDeductionHistory([]);
    setBifurcation(null);
    setTutorReport(null);
    setLiveStatus(`Loaded: ${label}`);
  }, []);

  const enterSymbol = useCallback(
    (cellIdx: number, sym: number) => {
      const size = spec.dims.size;
      if (cellIdx < 0 || cellIdx >= size * size) return;

      if (toolMode === "givens") {
        const nextSpec = structuredClone(spec);
        nextSpec.givens[cellIdx] = sym;
        const nextGrid = [...playGrid];
        nextGrid[cellIdx] = sym;
        commitState(
          `Given R${Math.floor(cellIdx / size) + 1}C${(cellIdx % size) + 1}=${sym}`,
          nextSpec,
          nextGrid,
          notes,
          eliminations
        );
        setLiveStatus(`Set given ${sym === 0 ? "empty" : symbolToLabel(sym, size)}`);
        return;
      }

      if (toolMode !== "play") return;
      if (spec.givens[cellIdx] > 0) {
        setLiveStatus("Cannot overwrite a puzzle given in Play mode; switch to Edit Givens.");
        return;
      }

      if (notesMode && sym > 0) {
        const nextNotes = notes.map((n) => [...n]);
        const curr = nextNotes[cellIdx] ?? [];
        const nextCell = curr.includes(sym)
          ? curr.filter((x) => x !== sym)
          : [...curr, sym].sort((a, b) => a - b);
        nextNotes[cellIdx] = nextCell;
        commitState(
          `Note ${symbolToLabel(sym, size)} @ R${Math.floor(cellIdx / size) + 1}C${(cellIdx % size) + 1}`,
          spec,
          playGrid,
          nextNotes,
          eliminations
        );
        return;
      }

      const nextGrid = [...playGrid];
      nextGrid[cellIdx] = sym;
      const nextNotes = notes.map((n, i) => (i === cellIdx && sym > 0 ? [] : [...n]));
      commitState(
        `Set R${Math.floor(cellIdx / size) + 1}C${(cellIdx % size) + 1}=${sym === 0 ? "." : symbolToLabel(sym, size)}`,
        spec,
        nextGrid,
        nextNotes,
        eliminations
      );
    },
    [spec, playGrid, notes, eliminations, toolMode, notesMode, commitState]
  );

  const handleSelectCell = useCallback(
    (cellIdx: number) => {
      setSelectedCell(cellIdx);
      if (toolMode === "jigsaw" && spec.dims.layout.kind === "jigsaw") {
        const nextSpec = structuredClone(spec);
        if (nextSpec.dims.layout.kind === "jigsaw") {
          nextSpec.dims.layout.regions[cellIdx] = jigsawBrush;
        }
        commitState(`Paint Jigsaw R${jigsawBrush + 1}`, nextSpec, playGrid, notes, eliminations);
      } else if (
        toolMode === "killer" ||
        toolMode === "thermo" ||
        toolMode === "arrow_bulb" ||
        toolMode === "arrow_shaft"
      ) {
        setDraftCells((prev) =>
          prev.includes(cellIdx) ? prev.filter((c) => c !== cellIdx) : [...prev, cellIdx]
        );
      }
    },
    [toolMode, spec, jigsawBrush, playGrid, notes, eliminations, commitState]
  );

  const handleDragAddCell = useCallback(
    (cellIdx: number) => {
      setSelectedCell(cellIdx);
      if (toolMode === "jigsaw" && spec.dims.layout.kind === "jigsaw") {
        const nextSpec = structuredClone(spec);
        if (nextSpec.dims.layout.kind === "jigsaw") {
          nextSpec.dims.layout.regions[cellIdx] = jigsawBrush;
        }
        commitState(`Paint Jigsaw R${jigsawBrush + 1}`, nextSpec, playGrid, notes, eliminations);
      } else if (
        toolMode === "killer" ||
        toolMode === "thermo" ||
        toolMode === "arrow_bulb" ||
        toolMode === "arrow_shaft"
      ) {
        setDraftCells((prev) => (prev.includes(cellIdx) ? prev : [...prev, cellIdx]));
      }
    },
    [toolMode, spec, jigsawBrush, playGrid, notes, eliminations, commitState]
  );

  const handleRequestStep = useCallback(async () => {
    setBusy(true);
    setBifurcation(null);
    try {
      const res = await tutorStepApi({
        spec,
        currentGrid: playGrid,
        userEliminations: eliminations,
        stepIndex: deductionHistory.length + 1,
      });
      if (!res.valid) {
        setLiveStatus(`Tutor error: ${res.error}`);
      } else if (res.solved) {
        setActiveDeduction(null);
        setLiveStatus("Puzzle is already solved.");
      } else if (res.step) {
        setActiveDeduction(res.step);
        setLiveStatus(`Found ${res.step.technique}: ${res.step.explanation}`);
      } else if (res.bifurcation) {
        setActiveDeduction(null);
        setBifurcation(res.bifurcation);
        setLiveStatus(`Bifurcation required at ${res.bifurcation.cell_label}`);
      }
    } catch {
      const offline = nextClientTutorStep({
        spec,
        currentGrid: playGrid,
        userEliminations: eliminations,
        stepIndex: deductionHistory.length + 1,
      });
      if (!offline.valid) {
        setLiveStatus(`Offline tutor error: ${offline.error}`);
      } else if (offline.solved) {
        setActiveDeduction(null);
        setLiveStatus("Puzzle is already solved (offline tutor).");
      } else if (offline.step) {
        setActiveDeduction(offline.step);
        setLiveStatus(`Offline tutor found ${offline.step.technique}: ${offline.step.explanation}`);
      } else if (offline.bifurcation) {
        setActiveDeduction(null);
        setBifurcation(offline.bifurcation);
        setLiveStatus(`Offline bifurcation required at ${offline.bifurcation.cell_label}`);
      }
    } finally {
      setBusy(false);
    }
  }, [spec, playGrid, eliminations, deductionHistory.length]);

  const handleApplyStep = useCallback(
    (step: DeductionStep) => {
      const nextGrid = [...playGrid];
      const nextNotes = notes.map((n) => [...n]);
      const nextElims = [...eliminations];

      for (const p of step.placements) {
        nextGrid[p.cell] = p.symbol;
        nextNotes[p.cell] = [];
      }
      for (const e of step.eliminations) {
        nextNotes[e.cell] = nextNotes[e.cell].filter((s) => s !== e.symbol);
        if (!nextElims.some(([c, s]) => c === e.cell && s === e.symbol)) {
          nextElims.push([e.cell, e.symbol]);
        }
      }

      commitState(`Apply ${step.technique}`, spec, nextGrid, nextNotes, nextElims);
      setDeductionHistory((prev) => [...prev, step]);
      setActiveDeduction(null);
      setLiveStatus(`Applied ${step.technique}`);
    },
    [playGrid, notes, eliminations, spec, commitState]
  );

  const handleCellKeyDown = useCallback(
    (e: React.KeyboardEvent, cellIdx: number) => {
      const size = spec.dims.size;
      const r = Math.floor(cellIdx / size);
      const c = cellIdx % size;

      let nextIdx: number | null = null;
      if (e.key === "ArrowUp") nextIdx = ((r + size - 1) % size) * size + c;
      else if (e.key === "ArrowDown") nextIdx = ((r + 1) % size) * size + c;
      else if (e.key === "ArrowLeft") nextIdx = r * size + ((c + size - 1) % size);
      else if (e.key === "ArrowRight") nextIdx = r * size + ((c + 1) % size);

      if (nextIdx !== null) {
        e.preventDefault();
        setSelectedCell(nextIdx);
        const el = document.querySelector<HTMLElement>(`[data-cell-index="${nextIdx}"]`);
        el?.focus();
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        setHistory((h) => stepUndo(h));
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        setHistory((h) => stepRedo(h));
        return;
      }

      // Alt+N/H are explicit shortcuts at every size. Bare N/H remain
      // shortcuts only on profiles where they are not legal symbols.
      const lowerKey = e.key.toLowerCase();
      const sym = labelToSymbol(e.key, size);
      if (!e.ctrlKey && !e.metaKey && (e.altKey || sym === null)) {
        if (lowerKey === "n") {
          e.preventDefault();
          setNotesMode((m) => !m);
          return;
        }
        if (lowerKey === "h") {
          e.preventDefault();
          void handleRequestStep();
          return;
        }
      }
      // Never turn browser/OS modifier chords into cell entries.
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "Backspace" || e.key === "Delete" || e.key === "0") {
        e.preventDefault();
        enterSymbol(cellIdx, 0);
        return;
      }
      if (sym !== null && sym > 0) {
        e.preventDefault();
        enterSymbol(cellIdx, sym);
      }
    },
    [spec.dims.size, enterSymbol, handleRequestStep]
  );

  const handleSolve = async (
    strategy: SolverStrategy,
    limit: number,
    maxTimeMs: number
  ) => {
    const reqId = `req-${Date.now()}`;
    setBusy(true);
    setActiveReqId(reqId);
    setLiveStatus("Solving and verifying certificates...");
    try {
      const res = await solvePuzzleApi({
        spec,
        strategy,
        limit,
        requestId: reqId,
        maxTimeMs,
      });
      setSolveResp(res);
      setLiveStatus(`Solver status: ${res.status} (${res.elapsed_ms} ms)`);
    } catch {
      const offlineRes = solveClientPuzzle(spec, { limit, maxTimeMs });
      setSolveResp(offlineRes);
      setLiveStatus(
        `Offline solver status: ${offlineRes.status} (${offlineRes.elapsed_ms} ms)`
      );
    } finally {
      setBusy(false);
      setActiveReqId(null);
    }
  };

  const handleCancel = async () => {
    if (!activeReqId) return;
    await cancelSolveApi(activeReqId);
    setLiveStatus("Cancellation requested");
  };

  const handleSaveSession = async (title: string) => {
    const sess: SavedSession = {
      session_id: `sess_${Date.now()}`,
      title: title || "Grid Logic Session",
      updated_at_epoch_ms: Date.now(),
      spec,
      history_nodes: history,
      active_node_id: history.activeId,
    };
    const nextList = [sess, ...savedSessions];
    setSavedSessions(nextList);
    localStorage.setItem("grid_logic_sessions", JSON.stringify(nextList));
    try {
      await saveSessionApi(sess);
      setLiveStatus(`Saved session "${sess.title}" atomically`);
    } catch {
      setLiveStatus(`Saved session "${sess.title}" to browser storage`);
    }
  };

  const statusBanner = (() => {
    if (validation && !validation.valid) {
      return {
        cls: "banner-invalid",
        text: `Invalid Specification (${validation.diagnostics.length} diagnostic error(s))`,
      };
    }
    if (solveResp) {
      switch (solveResp.status) {
        case "unique":
          return { cls: "banner-unique", text: "Verified Unique Solution" };
        case "multiple":
          return { cls: "banner-ambiguous", text: "Ambiguous: Multiple Solutions Found" };
        case "unsat":
          return { cls: "banner-unsat", text: "Unsatisfiable (UNSAT Proof Verified)" };
        case "budget_exceeded":
          return { cls: "banner-budget", text: "Budget Exceeded (Unresolved Work Reported)" };
        case "cancelled":
          return { cls: "banner-cancelled", text: "Solve Cancelled by User" };
        case "invalid_spec":
          return { cls: "banner-invalid", text: "Invalid Specification" };
      }
    }
    return { cls: "banner-valid", text: `Valid ${spec.dims.size}x${spec.dims.size} Specification` };
  })();

  const size = spec.dims.size;
  const keypadSymbols = Array.from({ length: size }, (_, i) => i + 1);
  const playConflicts = showConflicts ? findGridConflicts(spec, playGrid) : [];
  const combinedDiagnostics = [
    ...(validation?.diagnostics ?? []),
    ...playConflicts,
  ];
  const filledCount = playGrid.filter((v) => v > 0).length;
  const notesCount = notes.filter((n) => n.length > 0).length;

  return (
    <div className={`app-shell ${highContrast ? "hc-mode" : ""}`}>
      <header className="top-bar">
        <div className="brand-group">
          <h1>Grid Logic</h1>
          <span className="subtitle">Constraint Engine &amp; Interactive Puzzle Lab</span>
        </div>

        <div className="top-actions">
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowHoldouts(true)}
          >
            Holdout Library
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowVariantGuide(true)}
          >
            Variant Guide
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowDifficulty(true)}
          >
            Difficulty
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowCorpusExplorer(true)}
          >
            Corpus Explorer
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowBooklet(true)}
          >
            Booklet
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowProofInspector(true)}
          >
            Proof Trace
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => setShowOcr(true)}
          >
            OCR Image Import
          </button>
          <button
            type="button"
            className={notesMode ? "btn-primary btn-sm" : "btn-secondary btn-sm"}
            aria-pressed={notesMode}
            onClick={() => setNotesMode((m) => !m)}
          >
            Notes ({size >= 23 ? "Alt+N" : "N / Alt+N"}): {notesMode ? "ON" : "OFF"}
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            aria-pressed={highContrast}
            onClick={() => setHighContrast((h) => !h)}
          >
            High Contrast
          </button>
          <label className="zoom-label">
            Zoom
            <input
              type="range"
              min={0.6}
              max={1.4}
              step={0.1}
              value={zoomScale}
              onChange={(e) => setZoomScale(Number(e.target.value))}
            />
          </label>
        </div>
      </header>

      <div className={`status-banner ${statusBanner.cls}`} role="status" aria-live="polite">
        <strong>{statusBanner.text}</strong>
        <span>{liveStatus}</span>
      </div>

      <main className="lab-layout">
        <section className="board-column" aria-label="Interactive Sudoku Board">
          <BoardToolbar
            size={size}
            filledCount={filledCount}
            notesCount={notesCount}
            showConflicts={showConflicts}
            conflictCount={playConflicts.length}
            onAutoFillNotes={() => {
              const autoNotes = computePencilMarks(spec, playGrid);
              commitState("Auto-fill pencil marks", spec, playGrid, autoNotes, eliminations);
              setLiveStatus("Auto-filled peer-filtered candidate notes");
            }}
            onClearNotes={() => {
              const emptyNotes = Array.from({ length: size * size }, () => []);
              commitState("Clear all notes", spec, playGrid, emptyNotes, eliminations);
              setLiveStatus("Cleared candidate notes");
            }}
            onResetPlayEntries={() => {
              const emptyNotes = Array.from({ length: size * size }, () => []);
              commitState("Reset to givens", spec, [...spec.givens], emptyNotes, []);
              setLiveStatus("Reset player entries to puzzle givens");
            }}
            onToggleConflicts={() => setShowConflicts((v) => !v)}
            onOpenRuleGraph={() => setShowRuleGraph(true)}
            onOpenSvgExport={() => setShowSvgExport(true)}
            onOpenSukakuModal={() => setShowSukakuModal(true)}
            onOpenKeyboardHelp={() => setShowKeyboardHelp(true)}
          />

          <GridBoard
            spec={spec}
            playGrid={playGrid}
            notes={notes}
            selectedCell={selectedCell}
            notesMode={notesMode}
            toolMode={toolMode}
            activeDeduction={activeDeduction}
            diagnostics={combinedDiagnostics}
            draftCells={draftCells}
            highContrast={highContrast}
            zoomScale={zoomScale}
            onSelectCell={handleSelectCell}
            onDragAddCell={handleDragAddCell}
            onCellKeyDown={handleCellKeyDown}
          />

          <div className="keypad-wrap" aria-label="Symbol Entry Keypad">
            {keypadSymbols.map((sym) => (
              <button
                key={sym}
                type="button"
                className="keypad-btn"
                aria-label={`Enter ${symbolToLabel(sym, size)}`}
                onClick={() => enterSymbol(selectedCell, sym)}
                onKeyDown={e => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    if (!e.repeat) enterSymbol(selectedCell, sym);
                  }
                }}
              >
                {symbolToLabel(sym, size)}
              </button>
            ))}
            <button
              type="button"
              className="keypad-btn keypad-clear"
              onClick={() => enterSymbol(selectedCell, 0)}
            >
              Clear
            </button>
          </div>
        </section>

        <aside className="inspector-column" aria-label="Tools and Reasoning Inspector">
          <nav className="tab-bar" role="tablist">
            {(
              [
                ["tutor", "Tutor"],
                ["solver", "Solver & Verifier"],
                ["rules", "Rules & Variants"],
                ["generator", "Presets & Gen"],
                ["history", "History & Save"],
              ] as [TabId, string][]
            ).map(([tid, label]) => (
              <button
                key={tid}
                type="button"
                role="tab"
                aria-selected={activeTab === tid}
                className={`tab-btn ${activeTab === tid ? "active" : ""}`}
                onClick={() => setActiveTab(tid)}
              >
                {label}
              </button>
            ))}
          </nav>

          <div className="tab-body">
            {activeTab === "tutor" && (
              <TutorPanel
                activeDeduction={activeDeduction}
                deductionHistory={deductionHistory}
                bifurcation={bifurcation}
                fullReport={tutorReport}
                busy={busy}
                onRequestStep={() => void handleRequestStep()}
                onApplyStep={handleApplyStep}
                onRunHumanSolve={() => {
                  setBusy(true);
                  void tutorSolveApi(spec)
                    .then((rep) => {
                      setTutorReport(rep);
                      setBifurcation(rep.bifurcation ?? null);
                      setLiveStatus(`Human tutor status: ${rep.status}`);
                    })
                    .catch(() => {
                      const offlineRep = solveClientTutor(spec);
                      setTutorReport(offlineRep);
                      setBifurcation(offlineRep.bifurcation ?? null);
                      setLiveStatus(`Offline human tutor status: ${offlineRep.status}`);
                    })
                    .finally(() => setBusy(false));
                }}
                onSelectStepForHighlight={setActiveDeduction}
              />
            )}

            <ConstraintInspector spec={spec} selectedCell={selectedCell} />

            <DiagnosticAuditPanel
              spec={spec}
              playGrid={playGrid}
              selectedCell={selectedCell}
              onSelectCell={setSelectedCell}
            />

            {toolMode === "killer" && (
              <div style={{ marginBottom: 8 }}>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => setShowKillerWizard(true)}
                >
                  Open Symmetric Killer Cage Wizard
                </button>
              </div>
            )}

            {activeTab === "solver" && (
              <SolverPanel
                spec={spec}
                solveResp={solveResp}
                heuristics={heuristics}
                busy={busy}
                onSolve={(st, lim, ms) => void handleSolve(st, lim, ms)}
                onCancel={() => void handleCancel()}
                onApplySolution={(sol) => {
                  commitState("Reveal Solution Witness", spec, sol, notes, eliminations);
                  setLiveStatus("Applied witness solution onto board");
                }}
                onCompareHeuristics={() => {
                  setBusy(true);
                  void compareHeuristicsApi(spec)
                    .then(setHeuristics)
                    .finally(() => setBusy(false));
                }}
                onVerifyExternal={(cert) => verifyCertificateApi(spec, cert)}
              />
            )}

            {activeTab === "rules" && (
              <RuleEditor
                spec={spec}
                toolMode={toolMode}
                draftCells={draftCells}
                jigsawBrush={jigsawBrush}
                validation={validation}
                onChangeToolMode={(m) => {
                  setToolMode(m);
                  setDraftCells([]);
                }}
                onChangeJigsawBrush={setJigsawBrush}
                onUpdateSpec={(next, label) => {
                  const total = next.dims.size * next.dims.size;
                  const nextGrid =
                    next.givens.length === total ? [...next.givens] : Array(total).fill(0);
                  const nextNotes = Array.from({ length: total }, () => []);
                  commitState(label, next, nextGrid, nextNotes, []);
                  setSolveResp(null);
                }}
                onClearDraft={() => setDraftCells([])}
                onCommitKiller={(target, distinct) => {
                  const next = structuredClone(spec);
                  next.variants.killer = true;
                  next.killer_cages.push({
                    id: `K${next.killer_cages.length + 1}`,
                    cells: [...draftCells].sort((a, b) => a - b),
                    target,
                    distinct,
                  });
                  setDraftCells([]);
                  commitState(`Add Killer Cage (${target})`, next, playGrid, notes, eliminations);
                }}
                onCommitThermo={() => {
                  const next = structuredClone(spec);
                  next.variants.thermometer = true;
                  next.thermometers.push({
                    id: `T${next.thermometers.length + 1}`,
                    cells: [...draftCells],
                  });
                  setDraftCells([]);
                  commitState("Add Thermometer", next, playGrid, notes, eliminations);
                }}
                onCommitArrow={(bulbCells, shaftCells) => {
                  const next = structuredClone(spec);
                  next.variants.arrow = true;
                  next.arrows.push({
                    id: `A${next.arrows.length + 1}`,
                    bulb_cells: bulbCells,
                    shaft_cells: shaftCells,
                    base_size_pill: false,
                  });
                  setDraftCells([]);
                  setToolMode("play");
                  commitState("Add Arrow", next, playGrid, notes, eliminations);
                }}
              />
            )}

            {activeTab === "generator" && (
              <GeneratorPanel
                presets={presets}
                busy={busy}
                onLoadPreset={(p) => handleLoadSpec(p.spec, p.title)}
                onGenerate={async (params) => {
                  setBusy(true);
                  try {
                    const gp = await generatePuzzleApi(params);
                    handleLoadSpec(
                      gp.spec,
                      `Generated ${gp.difficulty.band} (seed ${params.seed})`
                    );
                    return gp;
                  } finally {
                    setBusy(false);
                  }
                }}
              />
            )}

            {activeTab === "history" && (
              <HistoryPanel
                spec={spec}
                playGrid={playGrid}
                history={history}
                savedSessions={savedSessions}
                onUndo={() => setHistory((h) => stepUndo(h))}
                onRedo={() => setHistory((h) => stepRedo(h))}
                onJumpNode={(id) => setHistory((h) => jumpToHistoryNode(h, id))}
                onSaveSession={(t) => void handleSaveSession(t)}
                onLoadSession={(s) => {
                  if (s.history_nodes && typeof s.history_nodes === "object") {
                    setHistory(s.history_nodes as BranchingHistory);
                  } else {
                    handleLoadSpec(s.spec, s.title);
                  }
                  setLiveStatus(`Restored session: ${s.title}`);
                }}
                onImportSpec={handleLoadSpec}
              />
            )}
          </div>
        </aside>
      </main>

      {showOcr && (
        <OcrModal
          spec={spec}
          onImportGivens={(givens) => {
            const nextSpec = structuredClone(spec);
            nextSpec.givens = givens;
            handleLoadSpec(nextSpec, "Imported via OCR");
          }}
          onClose={() => setShowOcr(false)}
        />
      )}

      {showRuleGraph && (
        <RuleGraphModal spec={spec} onClose={() => setShowRuleGraph(false)} />
      )}

      {showSvgExport && (
        <SvgExportModal
          spec={spec}
          playGrid={playGrid}
          notes={notes}
          onClose={() => setShowSvgExport(false)}
        />
      )}

      {showSukakuModal && (
        <SukakuCodecModal
          spec={spec}
          playGrid={playGrid}
          onImportSpec={handleLoadSpec}
          onClose={() => setShowSukakuModal(false)}
        />
      )}

      {showKeyboardHelp && (
        <KeyboardGuideModal onClose={() => setShowKeyboardHelp(false)} />
      )}

      {showHoldouts && (
        <HoldoutBrowserModal
          onLoadHoldout={handleLoadSpec}
          onClose={() => setShowHoldouts(false)}
        />
      )}

      {showProofInspector && (
        <ProofInspectorModal
          solveResp={solveResp}
          onClose={() => setShowProofInspector(false)}
        />
      )}

      {showBooklet && (
        <BookletExportModal
          spec={spec}
          playGrid={playGrid}
          presets={presets}
          onClose={() => setShowBooklet(false)}
        />
      )}

      {showVariantGuide && (
        <VariantGuideModal
          activeVariants={spec.variants}
          onLoadMiniExample={(variantKey) => {
            const match = presets.find((p) => p.spec.variants[variantKey]);
            if (match) {
              handleLoadSpec(match.spec, match.title);
            } else {
              const demo = createEmptySpec(2, 2, variantKey === "jigsaw");
              demo.variants[variantKey] = true;
              handleLoadSpec(demo, `Sample ${variantKey}`);
            }
          }}
          onClose={() => setShowVariantGuide(false)}
        />
      )}

      {showDifficulty && (
        <DifficultyBreakdownModal
          spec={spec}
          tutorReport={tutorReport}
          onClose={() => setShowDifficulty(false)}
        />
      )}

      {showCorpusExplorer && (
        <CorpusExplorerModal
          onLoadSpec={handleLoadSpec}
          onClose={() => setShowCorpusExplorer(false)}
        />
      )}

      {showKillerWizard && (
        <KillerCageWizardModal
          spec={spec}
          draftCells={draftCells}
          onAddCages={(cages, label) => {
            const next = structuredClone(spec);
            next.variants.killer = true;
            next.killer_cages.push(...cages);
            setDraftCells([]);
            commitState(label, next, playGrid, notes, eliminations);
          }}
          onClose={() => setShowKillerWizard(false)}
        />
      )}
    </div>
  );
};
