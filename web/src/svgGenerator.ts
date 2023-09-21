import { getRegionOfCell, symbolToLabel } from "./formats";
import type { PuzzleSpec } from "./types";

export interface ClientSvgOptions {
  cellPx: number;
  marginPx: number;
  showCoords: boolean;
  includePlayValues: boolean;
  includeNotes: boolean;
  theme: "light" | "print";
}

const JIGSAW_TINTS = [
  "#eef5fb",
  "#fdf3e7",
  "#eef9f0",
  "#f6effb",
  "#fef0f3",
  "#f1f7ed",
  "#eaf6f6",
  "#fbf5e9",
  "#f2f2fa",
];

export function buildClientSvg(
  spec: PuzzleSpec,
  playGrid: number[],
  notes: number[][],
  opts: ClientSvgOptions
): string {
  const size = spec.dims.size;
  const cell = Math.max(24, opts.cellPx);
  const margin = opts.marginPx;
  const boardPx = size * cell;
  const w = boardPx + margin * 2;
  const h = boardPx + margin * 2;

  const lines: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" font-family="Helvetica, Arial, sans-serif">`,
    `  <rect x="0" y="0" width="${w}" height="${h}" fill="#ffffff"/>`,
  ];

  const center = (idx: number) => {
    const r = Math.floor(idx / size);
    const c = idx % size;
    return { x: margin + c * cell + cell / 2, y: margin + r * cell + cell / 2 };
  };

  for (let r = 0; r < size; r++) {
    for (let c = 0; c < size; c++) {
      const idx = r * size + c;
      const x = margin + c * cell;
      const y = margin + r * cell;
      const reg = getRegionOfCell(spec, idx);
      const isDiag = spec.variants.diagonal && (r === c || r + c === size - 1);
      const fill =
        opts.theme === "print"
          ? "#ffffff"
          : spec.dims.layout.kind === "jigsaw"
          ? JIGSAW_TINTS[reg % JIGSAW_TINTS.length]
          : isDiag
          ? "#f4f6fb"
          : "#ffffff";
      lines.push(
        `  <rect x="${x}" y="${y}" width="${cell}" height="${cell}" fill="${fill}" stroke="#cbd5e1" stroke-width="1"/>`
      );
    }
  }

  if (spec.variants.diagonal) {
    lines.push(
      `  <line x1="${margin}" y1="${margin}" x2="${margin + boardPx}" y2="${margin + boardPx}" stroke="#94a3b8" stroke-width="1.5" stroke-dasharray="6 4"/>`,
      `  <line x1="${margin + boardPx}" y1="${margin}" x2="${margin}" y2="${margin + boardPx}" stroke="#94a3b8" stroke-width="1.5" stroke-dasharray="6 4"/>`
    );
  }

  for (const t of spec.thermometers) {
    if (t.cells.length < 2) continue;
    const pts = t.cells.map(center);
    lines.push(
      `  <circle cx="${pts[0].x}" cy="${pts[0].y}" r="${(cell * 0.34).toFixed(1)}" fill="rgba(148,163,184,0.45)"/>`
    );
    const d = pts.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
    lines.push(
      `  <path d="${d}" fill="none" stroke="rgba(148,163,184,0.45)" stroke-width="${(cell * 0.22).toFixed(1)}" stroke-linecap="round" stroke-linejoin="round"/>`
    );
  }

  for (const a of spec.arrows) {
    if (a.bulb_cells.length === 0 || a.shaft_cells.length === 0) continue;
    for (const b of a.bulb_cells) {
      const p = center(b);
      lines.push(
        `  <circle cx="${p.x}" cy="${p.y}" r="${(cell * 0.36).toFixed(1)}" fill="rgba(59,130,246,0.12)" stroke="#3b82f6" stroke-width="2"/>`
      );
    }
    const pts = [center(a.bulb_cells[a.bulb_cells.length - 1]), ...a.shaft_cells.map(center)];
    const d = pts.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
    lines.push(
      `  <path d="${d}" fill="none" stroke="#3b82f6" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>`
    );
  }

  for (const cage of spec.killer_cages) {
    if (cage.cells.length === 0) continue;
    const set = new Set(cage.cells);
    const inset = 4;
    const segs: string[] = [];
    for (const idx of cage.cells) {
      const r = Math.floor(idx / size);
      const c = idx % size;
      const x = margin + c * cell;
      const y = margin + r * cell;
      if (r === 0 || !set.has((r - 1) * size + c)) {
        segs.push(`M ${x + inset} ${y + inset} L ${x + cell - inset} ${y + inset}`);
      }
      if (r + 1 === size || !set.has((r + 1) * size + c)) {
        segs.push(`M ${x + inset} ${y + cell - inset} L ${x + cell - inset} ${y + cell - inset}`);
      }
      if (c === 0 || !set.has(r * size + c - 1)) {
        segs.push(`M ${x + inset} ${y + inset} L ${x + inset} ${y + cell - inset}`);
      }
      if (c + 1 === size || !set.has(r * size + c + 1)) {
        segs.push(`M ${x + cell - inset} ${y + inset} L ${x + cell - inset} ${y + cell - inset}`);
      }
    }
    lines.push(
      `  <path d="${segs.join(" ")}" fill="none" stroke="#475569" stroke-width="1.3" stroke-dasharray="3 3"/>`
    );
    const anchor = Math.min(...cage.cells);
    const ar = Math.floor(anchor / size);
    const ac = anchor % size;
    lines.push(
      `  <text x="${margin + ac * cell + 6}" y="${margin + ar * cell + 13}" font-size="11" font-weight="700" fill="#334155">${cage.target}</text>`
    );
  }

  const borderSegs: string[] = [];
  for (let r = 0; r < size; r++) {
    for (let c = 0; c < size; c++) {
      const idx = r * size + c;
      const reg = getRegionOfCell(spec, idx);
      const x = margin + c * cell;
      const y = margin + r * cell;
      if (r === 0 || getRegionOfCell(spec, (r - 1) * size + c) !== reg) {
        borderSegs.push(`M ${x} ${y} L ${x + cell} ${y}`);
      }
      if (r + 1 === size || getRegionOfCell(spec, (r + 1) * size + c) !== reg) {
        borderSegs.push(`M ${x} ${y + cell} L ${x + cell} ${y + cell}`);
      }
      if (c === 0 || getRegionOfCell(spec, r * size + c - 1) !== reg) {
        borderSegs.push(`M ${x} ${y} L ${x} ${y + cell}`);
      }
      if (c + 1 === size || getRegionOfCell(spec, r * size + c + 1) !== reg) {
        borderSegs.push(`M ${x + cell} ${y} L ${x + cell} ${y + cell}`);
      }
    }
  }
  lines.push(
    `  <path d="${borderSegs.join(" ")}" fill="none" stroke="#0f172a" stroke-width="2.5" stroke-linecap="square"/>`
  );

  const fontSz = Math.round(cell * 0.48);
  for (let idx = 0; idx < size * size; idx++) {
    const g = spec.givens[idx] ?? 0;
    const p = opts.includePlayValues ? playGrid[idx] ?? 0 : 0;
    const val = g > 0 ? g : p;
    const pt = center(idx);
    if (val > 0) {
      const color = g > 0 ? "#0f172a" : "#1d4ed8";
      const weight = g > 0 ? "700" : "500";
      lines.push(
        `  <text x="${pt.x}" y="${(pt.y + fontSz * 0.35).toFixed(1)}" text-anchor="middle" font-size="${fontSz}" font-weight="${weight}" fill="${color}">${symbolToLabel(val, size)}</text>`
      );
    } else if (opts.includeNotes && (notes[idx]?.length ?? 0) > 0) {
      const ns = notes[idx].map((n) => symbolToLabel(n, size)).join(" ");
      lines.push(
        `  <text x="${pt.x}" y="${pt.y + 3}" text-anchor="middle" font-size="9" fill="#64748b">${ns}</text>`
      );
    }
  }

  if (opts.showCoords && size <= 25) {
    for (let i = 0; i < size; i++) {
      const p = margin + i * cell + cell / 2;
      lines.push(
        `  <text x="${p}" y="${Math.max(12, margin - 8)}" text-anchor="middle" font-size="11" fill="#64748b">C${i + 1}</text>`,
        `  <text x="${Math.max(12, margin / 2)}" y="${p + 4}" text-anchor="middle" font-size="11" fill="#64748b">R${i + 1}</text>`
      );
    }
  }

  lines.push("</svg>");
  return lines.join("\n");
}
