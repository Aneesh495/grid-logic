#!/usr/bin/env python3
"""Create a deterministic standalone source archive for the finite Latin study."""
import argparse
import hashlib
import io
from pathlib import Path
import tarfile

ROOT = Path(__file__).resolve().parents[1]
FILES = (
    "crates/gl-core/src/latin_trade_study.rs",
    "study/latin/main.rs",
    "docs/latin-trade-study.md",
    "scripts/package-latin-study.py",
)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def package(output):
    entries = {name: (ROOT / name).read_bytes() for name in FILES}
    entries["MANIFEST.sha256"] = "".join(
        f"{digest(data)}  {name}\n" for name, data in sorted(entries.items())
    ).encode("ascii")
    with tarfile.open(output, "w", format=tarfile.USTAR_FORMAT) as archive:
        for name, data in sorted(entries.items()):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mode = 0o644
            info.mtime = info.uid = info.gid = 0
            archive.addfile(info, io.BytesIO(data))
    print(f"{digest(output.read_bytes())}  {output}")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    package(parser.parse_args().output)
