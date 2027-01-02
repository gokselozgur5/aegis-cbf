#!/bin/sh
# Single POSIX launcher for the live mower sandbox and Rust aegis-guard binary.
set -eu

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
SERVE="$ROOT/examples/mower_challenge/serve.py"
HOST="${AEGIS_HOST:-127.0.0.1}"
PORT="${AEGIS_PORT:-8080}"
DRY_RUN=0
usage() { printf 'usage: %s [--host HOST] [--port PORT] [--dry-run|--check]\n' "$0"; }
die() { printf 'error: %s\n' "$1" >&2; exit 1; }

while [ "$#" -gt 0 ]; do
    case "$1" in
        --host) [ "$#" -ge 2 ] || die "missing --host value"; HOST="$2"; shift 2 ;;
        --port) [ "$#" -ge 2 ] || die "missing --port value"; PORT="$2"; shift 2 ;;
        --dry-run|--check) DRY_RUN=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; exit 2 ;;
    esac
done

os=$(uname -s | tr '[:upper:]' '[:lower:]')
arch=$(uname -m); [ "$arch" = "arm64" ] && arch="aarch64"; [ "$arch" = "amd64" ] && arch="x86_64"
GUARD="${AEGIS_GUARD:-$ROOT/examples/mower_challenge/bin/aegis-guard-$os-$arch}"
[ -x "$GUARD" ] || GUARD="$ROOT/target/release/aegis-guard"
[ -x "$GUARD" ] || die "aegis-guard binary not found: $GUARD"
[ -f "$SERVE" ] || die "sandbox server not found: $SERVE"
command -v python3 >/dev/null 2>&1 || die "python3 not found"

if [ "$DRY_RUN" -eq 1 ]; then
    printf 'mode=dry-run\nsandbox=http://%s:%s\nguard=%s\n' "$HOST" "$PORT" "$GUARD"
    exit 0
fi

PIDS=""; CLEANED=0
cleanup() {
    [ "$CLEANED" -eq 1 ] && return 0; CLEANED=1; trap - EXIT INT TERM
    for pid in $PIDS; do pkill -TERM -P "$pid" 2>/dev/null || true; kill -TERM "$pid" 2>/dev/null || true; done
    [ -n "$PIDS" ] && { wait $PIDS 2>/dev/null || true; }
    return 0
}
trap 'cleanup; exit 0' INT TERM
trap 'cleanup' EXIT
export AEGIS_GUARD="$GUARD"
python3 -B "$SERVE" --host "$HOST" --port "$PORT" &
PIDS="$!"
wait "$PIDS"
