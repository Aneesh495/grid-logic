# ADR-0010: Atomic Envelope Persistence with Temp-Write, Rename, and SHA-256 Digest Verification

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Sudden process crashes or partial writes during corpus generation, evidence serialization, or UI workspace saves corrupt JSON state silently unless integrity checks wrap every stored payload.

## Decision
Wrap serialized workspace sessions, acceptance manifests, and exported certificates in `IntegrityEnvelope` via `write_atomic_json` and `read_verified_json` ([codec.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/codec.rs)):
- Serialize to a temporary sibling file, flush, and atomically rename into place.
- Compute and embed SHA-256 digest over payload bytes.
- Validate schema version and SHA-256 equality upon every `read_verified_json` load.

## Consequences
- Corrupted or truncated files are caught deterministically at load time instead of producing silent JSON deserialization drift.
- Interactive session persistence (`session_store.rs`) guarantees crash-safe saves in `gl-server`.
