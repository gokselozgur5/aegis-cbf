"""What the prebuilt guard programs in bin belong to.

`python3 programs.py manifest` writes bin/manifest.json: the SHA-256 of every program there
and a digest of the source next to them.
"""

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = Path(__file__).resolve().parent / "bin"
# The guard and the crates it is built from.
CRATES = ("aegis-guard", "aegis-cbf", "aegis-qp", "aegis-linalg")


def source_digest(root: Path) -> str:
    """SHA-256 over the manifests and the sources of the crates under root."""
    files = []
    for name in CRATES:
        crate = root / "crates" / name
        files += [crate / "Cargo.toml", *crate.glob("src/**/*.rs")]
    digest = hashlib.sha256()
    for path in sorted(files, key=lambda file: file.relative_to(root).as_posix()):
        # Git may check the sources out with CRLF. The program is the same.
        data = path.read_bytes().replace(b"\r\n", b"\n")
        # The path and the length keep a line that moved between files from going unnoticed.
        digest.update(f"{path.relative_to(root).as_posix()}\0{len(data)}\0".encode())
        digest.update(data)
    return digest.hexdigest()


def write_manifest() -> None:
    sums = {
        program.name: hashlib.sha256(program.read_bytes()).hexdigest()
        for program in BIN.glob("aegis-guard-*")
    }
    manifest = {"source": source_digest(ROOT), "programs": sums}
    text = json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    (BIN / "manifest.json").write_text(text, encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1:] != ["manifest"]:
        sys.exit("usage: python3 programs.py manifest")
    write_manifest()
