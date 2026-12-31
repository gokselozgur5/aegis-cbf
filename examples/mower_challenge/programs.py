"""What the prebuilt guard programs in bin belong to.

The build writes a record next to each program: its SHA-256, a digest of the source it was built
from and the toolchain. `python3 programs.py manifest` checks the records and sums them up in
bin/manifest.json.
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


def write_record(program: Path, folder: Path, toolchain: str) -> None:
    """What the build knows about a program it just made: only the build may say this."""
    record = {
        "program": hashlib.sha256(program.read_bytes()).hexdigest(),
        "source": source_digest(ROOT),
        "toolchain": toolchain,
    }
    folder.mkdir(parents=True, exist_ok=True)
    text = json.dumps(record, indent=2, sort_keys=True) + "\n"
    (folder / f"{program.name}.json").write_text(text, encoding="utf-8", newline="\n")


def write_manifest() -> None:
    """Copy the records of the build. The source here may have changed since, so it is not read."""
    sums, builds = {}, set()
    for program in BIN.glob("aegis-guard-*"):
        path = BIN / "built" / f"{program.name}.json"
        if not path.exists():
            sys.exit(f"{program.name} has no record of its build")
        record = json.loads(path.read_text(encoding="utf-8"))
        sums[program.name] = hashlib.sha256(program.read_bytes()).hexdigest()
        if record["program"] != sums[program.name]:
            sys.exit(f"{program.name} is not the program of its record")
        builds.add((record["source"], record["toolchain"]))
    if len(builds) != 1:
        sys.exit(f"the programs come from {len(builds)} different builds")
    source, toolchain = builds.pop()
    manifest = {"source": source, "toolchain": toolchain, "programs": sums}
    text = json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    (BIN / "manifest.json").write_text(text, encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1:] == ["manifest"]:
        write_manifest()
    elif sys.argv[1:2] == ["record"] and len(sys.argv) == 5:
        write_record(Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4])
    else:
        sys.exit("usage: programs.py manifest | record PROGRAM FOLDER TOOLCHAIN")
