import type { PuzzleSpec } from "./types";

export function symbolToLabel(sym: number, size: number): string {
  if (sym <= 0) return "";
  if (size <= 9 || sym <= 9) return String(sym);
  if (sym <= 35) return String.fromCharCode(55 + sym); // 10 -> A
  return String(sym);
}

export function labelToSymbol(raw: string, size: number): number | null {
  const t = raw.trim().toUpperCase();
  if (!t || t === "." || t === "0") return 0;
  if (/^\d+$/.test(t)) {
    const n = Number(t);
    return n >= 1 && n <= size ? n : null;
  }
  if (t.length === 1 && t >= "A" && t <= "Z") {
    const n = t.charCodeAt(0) - 55;
    return n >= 10 && n <= size ? n : null;
  }
  return null;
}

export function formatCompactGrid(grid: number[], size: number): string {
  if (size <= 35) {
    return grid.map((v) => (v === 0 ? "." : symbolToLabel(v, size))).join("");
  }
  return grid.join(",");
}

export function parseCompactIntoSpec(text: string, base: PuzzleSpec): PuzzleSpec {
  const trimmed = text.trim();
  if (trimmed.startsWith("{")) {
    const parsed = JSON.parse(trimmed) as Partial<PuzzleSpec>;
    const dims = parsed.dims;
    const layout = dims?.layout;
    const size = dims?.size;
    if (
      typeof size !== "number" || !Number.isInteger(size) || size < 2 || size > 64 ||
      !layout || (layout.kind !== "rectangular" && layout.kind !== "jigsaw") ||
      !Array.isArray(parsed.givens) || parsed.givens.length !== size * size ||
      parsed.givens.some((value) => !Number.isInteger(value) || value < 0 || value > size) ||
      !parsed.variants || typeof parsed.variants !== "object" || Array.isArray(parsed.variants) ||
      !parsed.profile || typeof parsed.profile !== "object" || Array.isArray(parsed.profile) ||
      !Array.isArray(parsed.killer_cages) || !Array.isArray(parsed.thermometers) ||
      !Array.isArray(parsed.arrows)
    ) {
      throw new Error("Invalid JSON puzzle specification");
    }
    return parsed as PuzzleSpec;
  }

  const size = base.dims.size;
  const expected = size * size;
  let values: number[] = [];

  if (trimmed.includes(",")) {
    values = trimmed.split(",").map((tok) => {
      const parsed = labelToSymbol(tok, size);
      if (parsed === null) throw new Error(`Invalid symbol token "${tok}"`);
      return parsed;
    });
  } else {
    const chars = trimmed.replace(/\s+/g, "").split("");
    if (chars.length !== expected) {
      throw new Error(`Expected ${expected} cells for ${size}x${size}, got ${chars.length}`);
    }
    values = chars.map((ch) => {
      const parsed = labelToSymbol(ch, size);
      if (parsed === null) throw new Error(`Unsupported symbol "${ch}"`);
      return parsed;
    });
  }

  if (values.length !== expected) {
    throw new Error(`Expected ${expected} cells, got ${values.length}`);
  }
  return {
    ...base,
    id: null,
    givens: values,
  };
}

export function createEmptySpec(
  blockRows: number,
  blockCols: number,
  jigsaw = false
): PuzzleSpec {
  if (!Number.isSafeInteger(blockRows) || !Number.isSafeInteger(blockCols) ||
      blockRows < 1 || blockCols < 1 || blockRows > 64 || blockCols > 64 ||
      blockRows * blockCols < 2 || blockRows * blockCols > 64) {
    throw new Error("Invalid block dimensions: expected integral positive sides and size 2..64");
  }
  const size = blockRows * blockCols;
  const total = size * size;
  const regions: number[] = [];
  if (jigsaw) {
    const bpr = size / blockCols;
    for (let r = 0; r < size; r++) {
      for (let c = 0; c < size; c++) {
        regions.push(Math.floor(r / blockRows) * bpr + Math.floor(c / blockCols));
      }
    }
  }
  return {
    schema_version: "grid-logic/v1",
    id: null,
    dims: {
      size,
      layout: jigsaw
        ? { kind: "jigsaw", regions, connectivity: "orthogonal4" }
        : { kind: "rectangular", block_rows: blockRows, block_cols: blockCols },
    },
    variants: {
      classic: !jigsaw,
      diagonal: false,
      jigsaw,
      anti_knight: false,
      killer: false,
      thermometer: false,
      arrow: false,
    },
    givens: Array(total).fill(0),
    killer_cages: [],
    thermometers: [],
    arrows: [],
    allow_overlapping_cages: false,
    profile:
      size > 25
        ? {
            name: "extended64",
            max_size: 64,
            allow_arbitrary_rectangular: true,
            allow_higher_size_arithmetic_bounds_only: true,
          }
        : {
            name: "standard25",
            max_size: 25,
            allow_arbitrary_rectangular: true,
            allow_higher_size_arithmetic_bounds_only: false,
          },
    origin: null,
  };
}

export function getRegionOfCell(spec: PuzzleSpec, idx: number): number {
  const size = spec.dims.size;
  const r = Math.floor(idx / size);
  const c = idx % size;
  if (spec.dims.layout.kind === "rectangular") {
    const { block_rows, block_cols } = spec.dims.layout;
    const bpr = Math.max(1, Math.floor(size / block_cols));
    return Math.floor(r / block_rows) * bpr + Math.floor(c / block_cols);
  }
  return spec.dims.layout.regions[idx] ?? 0;
}

export function getKnightPeers(size: number, idx: number): Set<number> {
  const r = Math.floor(idx / size);
  const c = idx % size;
  const out = new Set<number>();
  const deltas = [
    [-2, -1],
    [-2, 1],
    [-1, -2],
    [-1, 2],
    [1, -2],
    [1, 2],
    [2, -1],
    [2, 1],
  ];
  for (const [dr, dc] of deltas) {
    const nr = r + dr;
    const nc = c + dc;
    if (nr >= 0 && nr < size && nc >= 0 && nc < size) {
      out.add(nr * size + nc);
    }
  }
  return out;
}
