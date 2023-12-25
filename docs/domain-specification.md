# Domain Specification

## Coordinate and Value Model
- Square grid of side `N = block_rows * block_cols` for rectangular partitions, or arbitrary `N` regions for Jigsaw layouts.
- Row-major cell index `idx = row * N + col` (`0 <= row, col < N`).
- Symbols occupy `1..=N`, with `0` marking unassigned cells.
- Supported execution profiles in [coords.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/coords.rs):
  - `Standard25`: general rectangular, diagonal, jigsaw, anti-knight, and full arithmetic/inequality rules up to `25x25`.
  - `Extended64`: high-size profile up to `64x64` with explicit bounds checks.

![Rule Graph Compilation](diagrams/02-rule-graph-schema.png)

## Supported Constraint Plugins
- `classic`: row, column, and `block_rows x block_cols` rectangular `AllDifferent` houses.
- `diagonal`: main diagonal (`row == col`) and anti-diagonal (`row + col == N - 1`) `AllDifferent` houses.
- `jigsaw`: `N` partition regions of `N` cells each, validated under `ConnectivityPolicy` (`Orthogonal4`, `Diagonal8`, or `Unconstrained`).
- `anti_knight`: chess knight distance pairs `(±1, ±2)` / `(±2, ±1)` enforced via `InequalityEdge::AntiKnight`.
- `killer`: subset cages summing to `target` with configurable `distinct` flag and overlap toggle (`allow_overlapping_cages`).
- `thermometer`: strict monotonic chain `val(c_0) < val(c_1) < ... < val(c_{k-1})` compiled into `InequalityEdge::StrictLess`.
- `arrow`: sum of `shaft_cells` equals `1`-cell bulb digit or `2`-cell pill (`base * d_0 + d_1`).

## Typed Certificates
- `ExistenceCertificate`: valid witness grid satisfying all active constraints.
- `CountCertificate`: witness set plus `count`, declared `limit`, and `exhaustive` flag.
- `UniquenessCertificate`: unique witness plus `blocked_search_trace` proving alternative solutions do not exist.
- `UnsatisfiabilityCertificate`: `unsat_trace` confirming zero valid solutions.
- `UnresolvedReport`: explicit budget or cancellation stop report (`TerminationReason`).
