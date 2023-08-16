import type {
  GeneratedPuzzle,
  HeuristicComparisonRow,
  OcrImportResult,
  PuzzlePreset,
  PuzzleSpec,
  SavedSession,
  SolveApiResponse,
  SolverStrategy,
  TutorReport,
  TutorStepResponse,
  TypedCertificate,
  ValidationReport,
  VerificationVerdict,
} from "./types";

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  const data = await res.json();
  if (!res.ok) {
    throw new Error(data.error || `HTTP ${res.status}`);
  }
  return data as T;
}

export async function fetchPresets(): Promise<PuzzlePreset[]> {
  const data = await requestJson<{ presets: PuzzlePreset[] }>("/api/v1/presets");
  return data.presets;
}

export async function validateSpecApi(spec: PuzzleSpec): Promise<{
  validation: ValidationReport;
  rule_graph_summary: {
    houses: number;
    inequality_edges: number;
    arithmetic_constraints: number;
  } | null;
}> {
  return requestJson("/api/v1/validate", {
    method: "POST",
    body: JSON.stringify(spec),
  });
}

export async function solvePuzzleApi(params: {
  spec: PuzzleSpec;
  strategy: SolverStrategy;
  limit: number;
  requestId: string;
  maxTimeMs?: number;
  maxNodes?: number;
}): Promise<SolveApiResponse> {
  return requestJson("/api/v1/solve", {
    method: "POST",
    body: JSON.stringify({
      spec: params.spec,
      strategy: params.strategy,
      limit: params.limit,
      request_id: params.requestId,
      budget: {
        max_nodes: params.maxNodes ?? 2_000_000,
        max_conflicts: 500_000,
        max_time_ms: params.maxTimeMs ?? 5_000,
        max_solutions: params.limit,
        memory_cap_bytes: 256 * 1024 * 1024,
      },
    }),
  });
}

export async function cancelSolveApi(requestId: string): Promise<{ cancelled: boolean }> {
  return requestJson("/api/v1/cancel", {
    method: "POST",
    body: JSON.stringify({ request_id: requestId }),
  });
}

export async function tutorStepApi(params: {
  spec: PuzzleSpec;
  currentGrid: number[];
  userEliminations: [number, number][];
  stepIndex: number;
}): Promise<TutorStepResponse> {
  return requestJson("/api/v1/tutor/step", {
    method: "POST",
    body: JSON.stringify({
      spec: params.spec,
      current_grid: params.currentGrid,
      user_eliminations: params.userEliminations,
      step_index: params.stepIndex,
    }),
  });
}

export async function tutorSolveApi(spec: PuzzleSpec): Promise<TutorReport> {
  return requestJson("/api/v1/tutor/solve", {
    method: "POST",
    body: JSON.stringify(spec),
  });
}

export async function verifyCertificateApi(
  spec: PuzzleSpec,
  certificate: TypedCertificate
): Promise<VerificationVerdict> {
  return requestJson("/api/v1/verify", {
    method: "POST",
    body: JSON.stringify({ spec, certificate }),
  });
}

export async function compareHeuristicsApi(
  spec: PuzzleSpec
): Promise<HeuristicComparisonRow[]> {
  return requestJson("/api/v1/compare-heuristics", {
    method: "POST",
    body: JSON.stringify(spec),
  });
}

export async function generatePuzzleApi(params: {
  seed: number;
  block_rows: number;
  block_cols: number;
  variants: PuzzleSpec["variants"];
  symmetry: string;
  target_difficulty: string | null;
  target_given_ratio: number | null;
}): Promise<GeneratedPuzzle> {
  return requestJson("/api/v1/generate", {
    method: "POST",
    body: JSON.stringify({
      seed: params.seed,
      block_rows: params.block_rows,
      block_cols: params.block_cols,
      variants: params.variants,
      symmetry: params.symmetry,
      target_difficulty: params.target_difficulty,
      connectivity: "orthogonal4",
      target_given_ratio: params.target_given_ratio,
      max_attempts: 6,
    }),
  });
}

export async function ocrImportApi(params: {
  imageBase64: string;
  size: number;
  threshold: number;
}): Promise<OcrImportResult> {
  return requestJson("/api/v1/ocr", {
    method: "POST",
    body: JSON.stringify({
      image_base64: params.imageBase64,
      size: params.size,
      threshold: params.threshold,
    }),
  });
}

export async function ocrSamplePngApi(
  givens: number[],
  size: number
): Promise<{ png_base64: string; width: number; height: number }> {
  return requestJson("/api/v1/ocr/sample-png", {
    method: "POST",
    body: JSON.stringify({ givens, size }),
  });
}

export async function listSessionsApi(): Promise<SavedSession[]> {
  return requestJson("/api/v1/sessions");
}

export async function saveSessionApi(session: SavedSession): Promise<void> {
  await requestJson("/api/v1/sessions", {
    method: "POST",
    body: JSON.stringify(session),
  });
}
