import { createEmptySpec } from "./formats";
import type { PuzzlePreset, PuzzleSpec } from "./types";

function makeClassic4x4(): PuzzleSpec {
  const s = createEmptySpec(2, 2, false);
  s.givens = [
    1, 0, 0, 4,
    0, 4, 1, 0,
    2, 3, 0, 0,
    0, 0, 2, 3,
  ];
  return s;
}

function makeRect6x6(): PuzzleSpec {
  const s = createEmptySpec(2, 3, false);
  s.givens = [
    0, 2, 0, 4, 0, 6,
    4, 0, 6, 0, 2, 0,
    0, 3, 0, 6, 0, 1,
    6, 0, 1, 0, 3, 0,
    0, 4, 0, 1, 0, 5,
    1, 0, 5, 0, 4, 0,
  ];
  return s;
}

function makeJigsaw6x6(): PuzzleSpec {
  const s = createEmptySpec(2, 3, true);
  s.dims.layout = {
    kind: "jigsaw",
    regions: [
      0, 0, 0, 1, 1, 1,
      0, 0, 2, 1, 1, 3,
      0, 2, 2, 2, 1, 3,
      2, 2, 4, 3, 3, 3,
      4, 4, 4, 5, 5, 3,
      4, 4, 5, 5, 5, 5,
    ],
    connectivity: "orthogonal4",
  };
  s.givens = [
    1, 0, 0, 0, 5, 0,
    0, 4, 0, 0, 0, 2,
    0, 0, 6, 0, 0, 0,
    0, 0, 0, 5, 0, 0,
    5, 0, 0, 0, 1, 0,
    0, 3, 0, 0, 0, 6,
  ];
  return s;
}

function makeClassic9x9(): PuzzleSpec {
  const s = createEmptySpec(3, 3, false);
  s.givens = [
    5, 3, 0, 0, 7, 0, 0, 0, 0,
    6, 0, 0, 1, 9, 5, 0, 0, 0,
    0, 9, 8, 0, 0, 0, 0, 6, 0,
    8, 0, 0, 0, 6, 0, 0, 0, 3,
    4, 0, 0, 8, 0, 3, 0, 0, 1,
    7, 0, 0, 0, 2, 0, 0, 0, 6,
    0, 6, 0, 0, 0, 0, 2, 8, 0,
    0, 0, 0, 4, 1, 9, 0, 0, 5,
    0, 0, 0, 0, 8, 0, 0, 7, 9,
  ];
  return s;
}

function makeDiagonalKiller9x9(): PuzzleSpec {
  const s = createEmptySpec(3, 3, false);
  s.variants.diagonal = true;
  s.variants.killer = true;
  s.givens = [
    1, 0, 0, 0, 5, 0, 0, 0, 9,
    0, 5, 0, 0, 0, 0, 0, 3, 0,
    0, 0, 9, 0, 0, 0, 5, 0, 0,
    0, 0, 0, 4, 0, 6, 0, 0, 0,
    5, 0, 0, 0, 8, 0, 0, 0, 4,
    0, 0, 0, 7, 0, 9, 0, 0, 0,
    0, 0, 4, 0, 0, 0, 3, 0, 0,
    0, 8, 0, 0, 0, 0, 0, 6, 0,
    9, 0, 0, 0, 2, 0, 0, 0, 1,
  ];
  s.killer_cages = [
    { id: "K1", cells: [1, 2], target: 5, distinct: true },
    { id: "K2", cells: [18, 19], target: 11, distinct: true },
    { id: "K3", cells: [28, 29], target: 10, distinct: true },
    { id: "K4", cells: [51, 52], target: 9, distinct: true },
    { id: "K5", cells: [78, 79], target: 12, distinct: true },
  ];
  return s;
}

function makeThermoArrow4x4(): PuzzleSpec {
  const s = createEmptySpec(2, 2, false);
  s.variants.thermometer = true;
  s.variants.arrow = true;
  s.givens = [
    0, 0, 0, 4,
    0, 0, 0, 0,
    0, 0, 0, 0,
    4, 0, 0, 0,
  ];
  s.thermometers = [
    { id: "T1", cells: [0, 1, 2] },
    { id: "T2", cells: [13, 14, 15] },
  ];
  s.arrows = [
    { id: "A1", bulb_cells: [5], shaft_cells: [6, 9], base_size_pill: false },
  ];
  return s;
}

function makeAntiKnight6x6(): PuzzleSpec {
  const s = createEmptySpec(2, 3, false);
  s.variants.anti_knight = true;
  s.givens = [
    1, 0, 0, 4, 0, 0,
    0, 4, 0, 0, 1, 0,
    0, 0, 5, 0, 0, 3,
    3, 0, 0, 2, 0, 0,
    0, 6, 0, 0, 3, 0,
    0, 0, 2, 0, 0, 6,
  ];
  return s;
}

export const OFFLINE_BUILTIN_PRESETS: PuzzlePreset[] = [
  {
    key: "classic_9x9",
    title: "Classic 9x9 Standard",
    category: "Classic",
    description: "Standard 3x3 block 9x9 Sudoku suited for tier 1 and tier 2 logical deductions.",
    spec: makeClassic9x9(),
  },
  {
    key: "diagonal_killer_9x9",
    title: "Diagonal + Killer 9x9 Demo",
    category: "Combined Variants",
    description: "Joint main/anti-diagonal houses paired with distinct Killer sum cages.",
    spec: makeDiagonalKiller9x9(),
  },
  {
    key: "classic_4x4",
    title: "Quick 4x4 Warmup",
    category: "Small",
    description: "Compact 2x2 block puzzle ideal for fast tutor and certificate inspection.",
    spec: makeClassic4x4(),
  },
  {
    key: "rect_6x6",
    title: "Rectangular 6x6 (2x3)",
    category: "Rectangular",
    description: "Six-symbol rectangular 2x3 block layout validating non-square sub-blocks.",
    spec: makeRect6x6(),
  },
  {
    key: "jigsaw_6x6",
    title: "Jigsaw 6x6 Orthogonal",
    category: "Irregular Jigsaw",
    description: "Connected irregular 6x6 Jigsaw regions enforced under Orthogonal4 policy.",
    spec: makeJigsaw6x6(),
  },
  {
    key: "thermo_arrow_4x4",
    title: "Thermometer + Arrow 4x4",
    category: "Arithmetic & Inequality",
    description: "Strict monotonic thermometer chains alongside a 2-cell arrow sum.",
    spec: makeThermoArrow4x4(),
  },
  {
    key: "anti_knight_6x6",
    title: "Anti-Knight 6x6",
    category: "Distance Constraint",
    description: "Chess knight-move exclusion overlaid across 2x3 rectangular regions.",
    spec: makeAntiKnight6x6(),
  },
];
