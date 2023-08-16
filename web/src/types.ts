export type ConnectivityPolicy = "orthogonal4" | "diagonal8" | "unconstrained";

export type RegionLayout =
  | {
      kind: "rectangular";
      block_rows: number;
      block_cols: number;
    }
  | {
      kind: "jigsaw";
      regions: number[];
      connectivity: ConnectivityPolicy;
    };

export interface GridDims {
  size: number;
  layout: RegionLayout;
}

export interface VariantSet {
  classic: boolean;
  diagonal: boolean;
  jigsaw: boolean;
  anti_knight: boolean;
  killer: boolean;
  thermometer: boolean;
  arrow: boolean;
}

export interface KillerCage {
  id: string;
  cells: number[];
  target: number;
  distinct: boolean;
}

export interface Thermometer {
  id: string;
  cells: number[];
}

export interface ArrowConstraint {
  id: string;
  bulb_cells: number[];
  shaft_cells: number[];
  base_size_pill: boolean;
}

export type ProfileTier = "standard25" | "extended64" | "custom";

export interface ProfileConfig {
  name: ProfileTier;
  max_size: number;
  allow_arbitrary_rectangular: boolean;
  allow_higher_size_arithmetic_bounds_only: boolean;
}

export interface PuzzleOrigin {
  source: string;
  license?: string | null;
  seed?: number | null;
  symmetry?: string | null;
  author?: string | null;
}

export interface PuzzleSpec {
  schema_version: string;
  id?: string | null;
  dims: GridDims;
  variants: VariantSet;
  givens: number[];
  killer_cages: KillerCage[];
  thermometers: Thermometer[];
  arrows: ArrowConstraint[];
  allow_overlapping_cages: boolean;
  profile: ProfileConfig;
  origin?: PuzzleOrigin | null;
}

export type SolveStatus =
  | "unique"
  | "multiple"
  | "unsat"
  | "budget_exceeded"
  | "cancelled"
  | "invalid_spec";

export type SolverStrategy = "auto" | "dlx" | "sat" | "cp_trail";

export interface ValidationDiagnostic {
  code: string;
  message: string;
  cell_indices: number[];
  constraint_id?: string | null;
}

export interface ValidationReport {
  valid: boolean;
  diagnostics: ValidationDiagnostic[];
  warnings: string[];
}

export interface VerificationVerdict {
  accepted: boolean;
  reason: string;
  checked_oracle_replay: boolean;
  errors: string[];
}

export interface TypedCertificate {
  certificate_kind: "existence" | "count" | "uniqueness" | "unsat" | "unresolved";
  puzzle_hash: string;
  backend?: string;
  solution?: number[];
  count?: number;
  limit?: number;
  exhaustive?: boolean;
  witnesses?: number[][];
  partial_witnesses?: number[][];
  reason?: string;
  message?: string;
  cert_hash?: string;
  [key: string]: unknown;
}

export interface SolveApiResponse {
  status: SolveStatus;
  validation: ValidationReport;
  certificates: TypedCertificate[];
  verifier_verdicts: VerificationVerdict[];
  elapsed_ms: number;
  nodes: number;
  conflicts: number;
}

export interface InferenceLink {
  from_cell: number;
  to_cell: number;
  symbol: number;
  strong: boolean;
}

export interface CandidateElimination {
  cell: number;
  symbol: number;
}

export interface CellPlacement {
  cell: number;
  symbol: number;
}

export interface DeductionStep {
  step_index: number;
  technique: string;
  tier: string;
  weight: number;
  placements: CellPlacement[];
  eliminations: CandidateElimination[];
  highlight_cells: number[];
  highlight_houses: string[];
  links: InferenceLink[];
  explanation: string;
}

export interface BifurcationAdvice {
  recommended_cell: number;
  cell_label: string;
  candidates: number[];
  reason: string;
}

export interface TutorStepResponse {
  valid: boolean;
  solved: boolean;
  step?: DeductionStep | null;
  bifurcation?: BifurcationAdvice | null;
  error?: string | null;
}

export interface TutorReport {
  status: "solved" | "progress_made" | "bifurcation_required" | "contradiction";
  steps: DeductionStep[];
  max_tier: string;
  max_technique?: string | null;
  total_weight: number;
  technique_counts: Record<string, number>;
  final_grid: number[];
  remaining_unassigned: number;
  bifurcation?: BifurcationAdvice | null;
}

export interface PuzzlePreset {
  key: string;
  title: string;
  category: string;
  description: string;
  spec: PuzzleSpec;
}

export interface HeuristicComparisonRow {
  label: string;
  backend: string;
  status: SolveStatus;
  elapsed_ms: number;
  nodes: number;
  conflicts: number;
  propagations: number;
}

export interface OcrCellPrediction {
  cell_index: number;
  row: number;
  col: number;
  predicted_symbol: number;
  confidence: number;
  requires_review: boolean;
  alternatives: { symbol: number; confidence: number }[];
  user_override?: number | null;
  user_confidence?: number | null;
}

export interface OcrImportResult {
  size: number;
  image_width: number;
  image_height: number;
  detected_bbox: [number, number, number, number];
  auto_accept_threshold: number;
  cells: OcrCellPrediction[];
  low_confidence_indices: number[];
}

export interface DifficultyAssessment {
  band: string;
  score: number;
  max_tier: string;
  max_technique?: string | null;
  tutor_steps: number;
  tutor_weight: number;
  requires_branching: boolean;
  branch_width: number;
  solver_nodes: number;
  solver_conflicts: number;
  given_count: number;
  given_percent: number;
}

export interface GeneratedPuzzle {
  spec: PuzzleSpec;
  solution: number[];
  uniqueness: Record<string, unknown>;
  difficulty: DifficultyAssessment;
}

export interface SavedSession {
  session_id: string;
  title: string;
  updated_at_epoch_ms: number;
  spec: PuzzleSpec;
  history_nodes: unknown;
  active_node_id: string;
}

export type EditorToolMode =
  | "play"
  | "givens"
  | "jigsaw"
  | "killer"
  | "thermo"
  | "arrow_bulb"
  | "arrow_shaft";
