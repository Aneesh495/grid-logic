import React, { useState } from "react";
import type { VariantSet } from "../types";

interface VariantGuideModalProps {
  activeVariants: VariantSet;
  onLoadMiniExample?: (variantKey: keyof VariantSet) => void;
  onClose: () => void;
}

interface VariantDocItem {
  key: keyof VariantSet;
  title: string;
  formalRule: string;
  interactionNote: string;
  miniCells: { label: string; shade?: string; highlight?: boolean }[];
}

const VARIANT_DOCS: VariantDocItem[] = [
  {
    key: "classic",
    title: "Classic / Rectangular Blocks",
    formalRule: "Every row, column, and rectangular br x bc block contains 1..N exactly once.",
    interactionNote:
      "Disjoint with Jigsaw unless explicitly overlaid; DLX encodes exact cover directly.",
    miniCells: [
      { label: "1", shade: "#e0f2fe" },
      { label: "2", shade: "#e0f2fe" },
      { label: "3" },
      { label: "4" },
    ],
  },
  {
    key: "diagonal",
    title: "Diagonal (X-Sudoku)",
    formalRule: "Main diagonal (r == c) and anti-diagonal (r + c == N - 1) form two extra AllDifferent houses.",
    interactionNote:
      "Adds strong center-cell intersection eliminations and diagonal claiming deductions.",
    miniCells: [
      { label: "X", shade: "#dbeafe", highlight: true },
      { label: "." },
      { label: "." },
      { label: "X", shade: "#dbeafe", highlight: true },
    ],
  },
  {
    key: "jigsaw",
    title: "Irregular Jigsaw Regions",
    formalRule:
      "Each arbitrary partition region contains N cells with connectivity checked under Orthogonal4, Diagonal8, or Unconstrained.",
    interactionNote:
      "Replaces standard rectangular blocks; Law-of-Leftovers and Law-of-Addition apply across borders.",
    miniCells: [
      { label: "A", shade: "#fef3c7" },
      { label: "A", shade: "#fef3c7" },
      { label: "A", shade: "#fef3c7" },
      { label: "B", shade: "#dcfce7" },
    ],
  },
  {
    key: "anti_knight",
    title: "Anti-Knight",
    formalRule: "Cells separated by chess knight move (|dr|, |dc|) in {(1,2), (2,1)} cannot share a digit.",
    interactionNote:
      "Compiled into explicit peer edges in the Rule Graph, Tutor elimination, and CNF clauses.",
    miniCells: [
      { label: "K", highlight: true, shade: "#fee2e2" },
      { label: "." },
      { label: "." },
      { label: "!=K", shade: "#fef2f2" },
    ],
  },
  {
    key: "killer",
    title: "Killer Cages",
    formalRule:
      "Cells inside cage C sum to target T, with optional per-cage distinctness (default true).",
    interactionNote:
      "Enforces cage DP / exact combination pruning alongside standard innies/outies summation rules.",
    miniCells: [
      { label: "7+", shade: "#f3e8ff", highlight: true },
      { label: ".", shade: "#f3e8ff" },
      { label: "4", shade: "#f3e8ff" },
      { label: "3", shade: "#f3e8ff" },
    ],
  },
  {
    key: "thermometer",
    title: "Thermometers",
    formalRule: "Digits strictly increase from bulb cell c_0 through tip cell c_{k-1}: val(c_i) < val(c_{i+1}).",
    interactionNote:
      "Compiled into strict inequality arcs validated for acyclicity and domain min/max propagation.",
    miniCells: [
      { label: "O (2)", shade: "#ffedd5", highlight: true },
      { label: "-> 4", shade: "#ffedd5" },
      { label: "-> 7", shade: "#ffedd5" },
      { label: "-> 9", shade: "#ffedd5" },
    ],
  },
  {
    key: "arrow",
    title: "Arrow & Two-Digit Pill",
    formalRule:
      "Sum of shaft cells equals either 1-cell bulb value or 2-cell pill number (base * d0 + d1).",
    interactionNote:
      "Propagates arithmetic bounds between bulb domains and shaft subsets during CP and SAT search.",
    miniCells: [
      { label: "(8)", shade: "#e0e7ff", highlight: true },
      { label: "-> 3", shade: "#eef2ff" },
      { label: "-> 5", shade: "#eef2ff" },
      { label: "3+5=8", shade: "#eef2ff" },
    ],
  },
];

export const VariantGuideModal: React.FC<VariantGuideModalProps> = ({
  activeVariants,
  onLoadMiniExample,
  onClose,
}) => {
  const [selectedKey, setSelectedKey] = useState<keyof VariantSet>("classic");
  const current = VARIANT_DOCS.find((d) => d.key === selectedKey) ?? VARIANT_DOCS[0];

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Variant Semantics Reference"
    >
      <div className="modal-panel modal-wide">
        <div className="modal-header">
          <h2>Variant Plugin Semantics &amp; Compatibility Guide</h2>
          <button type="button" className="btn-secondary btn-sm" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="variant-tabs" style={{ display: "flex", flexWrap: "wrap", gap: 6, marginBottom: 12 }}>
          {VARIANT_DOCS.map((doc) => {
            const isEnabled = activeVariants[doc.key];
            return (
              <button
                key={doc.key}
                type="button"
                className={selectedKey === doc.key ? "btn-primary btn-sm" : "btn-secondary btn-sm"}
                onClick={() => setSelectedKey(doc.key)}
              >
                {doc.title} {isEnabled ? "(Active)" : ""}
              </button>
            );
          })}
        </div>

        <div className="summary-box" style={{ marginBottom: 12 }}>
          <h3 style={{ marginTop: 0 }}>{current.title}</h3>
          <p>
            <strong>Formal Semantics:</strong> {current.formalRule}
          </p>
          <p>
            <strong>Engine Interaction:</strong> {current.interactionNote}
          </p>

          <div
            className="mini-variant-grid"
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(4, minmax(56px, 1fr))",
              gap: 6,
              marginTop: 10,
            }}
          >
            {current.miniCells.map((c, idx) => (
              <div
                key={idx}
                style={{
                  border: c.highlight ? "2px solid #1d4ed8" : "1px solid #94a3b8",
                  background: c.shade ?? "#ffffff",
                  borderRadius: 6,
                  padding: "10px 6px",
                  textAlign: "center",
                  fontWeight: 600,
                  fontSize: 13,
                }}
              >
                {c.label}
              </div>
            ))}
          </div>
        </div>

        {onLoadMiniExample && (
          <div className="action-row">
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={() => {
                onLoadMiniExample(current.key);
                onClose();
              }}
            >
              Load Sample {current.title} Board
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
