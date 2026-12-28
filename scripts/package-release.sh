#!/usr/bin/env bash
# Build and verify one Linux release payload from already-built workspace outputs.
set -euo pipefail
if [ "$#" -ne 2 ]; then
  echo "usage: bash scripts/package-release.sh OUTPUT_DIR ARCHIVE_STEM" >&2
  exit 2
fi
mkdir -p "$1"
out=$(cd "$1" && pwd)
stem=$2
case "$stem" in
  ''|*[!a-zA-Z0-9._-]*) echo "invalid archive stem" >&2; exit 2 ;;
esac
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
git diff --quiet
git diff --cached --quiet
source_sha=$(git rev-parse HEAD)
source_tree=$(git rev-parse 'HEAD^{tree}')
epoch=$(git show -s --format=%ct HEAD)
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
case "$stem" in
  grid-logic-v*) test "$stem" = "grid-logic-v$version-linux-x86_64" ;;
esac
tmp=$(mktemp -d)
server_pid=
cleanup() {
  if [ -n "$server_pid" ]; then kill "$server_pid" 2>/dev/null || true; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
stage="$tmp/stage"
relocated="$tmp/relocated"
mkdir -p "$stage/web" "$stage/evidence" "$relocated"
install -m 0755 target/release/grid-logic target/release/gl-acceptance "$stage/"
cp -r web/dist "$stage/web/dist"
cp README.md LICENSE "$stage/"
printf '%s\n' "$source_sha" > "$stage/SOURCE_COMMIT"
printf '%s\n' "$source_tree" > "$stage/SOURCE_TREE"

check_full() {
  python3 - "$1" "$2" <<'PY'
import json, sys
from pathlib import Path
run = json.loads(Path(sys.argv[1]).read_text())
verified = json.loads(Path(sys.argv[2]).read_text())
gates = {g["gate_id"]: g for g in run["gates"]}
corpus = gates["seeded_verified_corpus"]
assert (corpus["attempted"], corpus["completed"], corpus["passed"], corpus["failed"]) == (5415, 5415, 5415, 0), corpus
assert all(g["status"] == "passed" for g in run["gates"])
assert verified["accepted"], verified["errors"]
assert verified["corpus_records_replayed"] == verified["corpus_certificates_verified"] == verified["corpus_oracle_replayed"] == 5415
assert verified["corpus_structural_only"] == 0
assert verified["corpus_profile"] == "diverse-full"
assert verified["corpus_diversity"]["total"]["distinct_d4_symbols"] >= 5000
coverage = verified["corpus_replay_by_slice"]
assert sum(c["oracle_replayed"] for c in coverage.values()) == 5415
assert all(c["structural_only"] == 0 for c in coverage.values())
assert len(verified["negative_controls"]) == 5
assert all(c["rejected_as_expected"] for c in verified["negative_controls"])
print("PACKAGED FULL CORPUS: 5415 independent replays, zero structural-only")
PY
}
(
  cd "$stage"
  ./grid-logic demo --out evidence/demo
  ./grid-logic bench --out evidence/bench
  ./gl-acceptance run --out evidence/acceptance --seed 20261212 > evidence/release-acceptance-manifest.json
  ./gl-acceptance verify --bundle evidence/acceptance > evidence/release-acceptance-verify.json
)
check_full "$stage/evidence/release-acceptance-manifest.json" "$stage/evidence/release-acceptance-verify.json"

# Identical repacks of one captured payload; measured timings are not claimed
# deterministic across executions or different toolchains.
repack() {
  tar --sort=name --mtime="@$epoch" --owner=0 --group=0 --numeric-owner -cf - -C "$stage" . | gzip -n
}
archive="$out/$stem.tar.gz"
repack > "$archive"
repack > "$tmp/second.tar.gz"
cmp "$archive" "$tmp/second.tar.gz"
git archive --format=tar HEAD | gzip -n > "$out/$stem-source.tar.gz"
git archive --format=tar HEAD | gzip -n > "$tmp/source-second.tar.gz"
cmp "$out/$stem-source.tar.gz" "$tmp/source-second.tar.gz"
mkdir "$tmp/source-extracted"
tar -xzf "$out/$stem-source.tar.gz" -C "$tmp/source-extracted"
python3 - "$tmp/source-extracted" "$source_sha" <<'PY'
import hashlib, os, pathlib, stat, subprocess, sys
root = pathlib.Path(sys.argv[1])
entries = subprocess.check_output(["git", "ls-tree", "-rz", sys.argv[2]]).split(b"\0")
expected = set()
for entry in entries:
    if not entry:
        continue
    metadata, name = entry.split(b"\t", 1)
    mode, kind, oid = metadata.decode("ascii").split()
    assert kind == "blob" and mode in ("100644", "100755"), metadata
    path = os.fsdecode(name)
    expected.add(path)
    item = root / path
    assert item.is_file() and not item.is_symlink(), path
    blob = item.read_bytes()
    actual = hashlib.sha1(b"blob " + str(len(blob)).encode() + b"\0" + blob).hexdigest()
    assert actual == oid, path
    assert bool(item.stat().st_mode & stat.S_IXUSR) == (mode == "100755"), path
actual_paths = {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()}
assert actual_paths == expected, (actual_paths - expected, expected - actual_paths)
print(f"EXACT SOURCE ARCHIVE: {len(expected)} Git blobs and modes match")
PY
(
  cd "$out"
  sha256sum "$stem.tar.gz" > "$stem.tar.gz.sha256"
  sha256sum "$stem-source.tar.gz" > "$stem-source.tar.gz.sha256"
  sha256sum -c "$stem.tar.gz.sha256" "$stem-source.tar.gz.sha256"
)
tar -xzf "$archive" -C "$relocated"
test "$(cat "$relocated/SOURCE_COMMIT")" = "$source_sha"
test "$(cat "$relocated/SOURCE_TREE")" = "$source_tree"
test -x "$relocated/grid-logic"
test -x "$relocated/gl-acceptance"
(
  cd "$relocated"
  ./grid-logic doctor > "$tmp/doctor.json"
  ./grid-logic solve --input .234341221434321 --block-rows 2 --block-cols 2 --out-cert "$tmp/cert.json" > "$tmp/solve.json"
  ./grid-logic verify-proof --input .234341221434321 --block-rows 2 --block-cols 2 --cert "$tmp/cert.json" > "$tmp/proof.json"
  ./grid-logic count --input .234341221434321 --block-rows 2 --block-cols 2 --limit 2 > "$tmp/count.json"
  ./gl-acceptance verify --bundle evidence/acceptance > "$tmp/relocated-verify.json"
)
check_full "$relocated/evidence/release-acceptance-manifest.json" "$tmp/relocated-verify.json"
python3 - "$tmp" "$relocated" "$version" <<'PY'
import json, sys
from pathlib import Path
root, installed = map(Path, sys.argv[1:3])
def load(name):
    return json.loads((root / name).read_text())
assert load("doctor.json")["binary"] == "grid-logic"
assert load("doctor.json")["version"] == sys.argv[3]
assert load("solve.json")["status"] == "unique"
assert load("proof.json")["accepted"]
assert load("count.json")["status"] == "unique"
def payload(name):
    envelope = json.loads((installed / "evidence/demo" / name).read_text())
    assert envelope["schema_version"] == "grid-logic/v1"
    assert len(envelope["sha256"]) == 64
    return envelope["payload"]
demo = payload("demo_summary.json")
assert demo["solve_status"] == "unique" and demo["all_verdicts_accepted"]
assert demo["checked_deductions_count"] >= 2
spec = payload("input_puzzle.json")
(root / "request.json").write_text(json.dumps({"spec": spec, "strategy": "auto", "limit": 2}))
PY
(
  cd "$relocated"
  exec ./grid-logic serve --bind 127.0.0.1:4187 --static-dir web/dist --session-dir "$tmp/sessions"
) > "$tmp/server.log" 2>&1 &
server_pid=$!
curl --fail --silent --show-error --retry 15 --retry-connrefused --retry-delay 1 http://127.0.0.1:4187/api/v1/health > "$tmp/health.json"
curl --fail --silent --show-error http://127.0.0.1:4187/api/v1/presets > "$tmp/presets.json"
curl --fail --silent --show-error --header 'Content-Type: application/json' --data-binary @"$tmp/request.json" http://127.0.0.1:4187/api/v1/solve > "$tmp/api-solve.json"
python3 - "$tmp" <<'PY'
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
def load(name):
    return json.loads((root / name).read_text())
assert load("health.json")["service"] == "grid-logic-server"
assert load("health.json")["version"] == load("doctor.json")["version"]
assert len(load("presets.json")["presets"]) >= 6
r = load("api-solve.json")
assert r["status"] == "unique" and r["verifier_verdicts"]
assert all(v["accepted"] for v in r["verifier_verdicts"])
print("Installed CLI, independent proof, demo, health, preset and solve API checks passed")
PY
(
  cd "$relocated"
  GRID_LOGIC_EXPECT_ONLINE=1 node "$root/web/browser/paste-import.browser.mjs" http://127.0.0.1:4187
)
echo "RELEASE PACKAGE VERIFIED: $source_sha $source_tree"
