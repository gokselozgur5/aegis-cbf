#!/bin/sh
set -eu

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
LAUNCHER="$DIR/run_virtual.sh"

dry_out=$("$LAUNCHER" --dry-run)
check_out=$("$LAUNCHER" --check)
[ "$dry_out" = "$check_out" ] || { printf 'FAIL: --check != --dry-run\n' >&2; exit 1; }
printf '%s\n' "$dry_out" | grep -q '^sandbox=http://127.0.0.1:8080$'
printf '%s\n' "$dry_out" | grep -q '^voice=disabled$'

voice_dry=$("$LAUNCHER" --with-voice --dry-run)
printf '%s\n' "$voice_dry" | grep -q '^voice=enabled ('
printf '%s\n' "$voice_dry" | grep -q 'examples/voice_stop/filter.sh'

python3 -B - "$LAUNCHER" <<'PY'
import json, signal, socket, subprocess, sys, time, urllib.request

launcher = sys.argv[1]
def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]

def wait_reset(port):
    url = f"http://127.0.0.1:{port}/api/live/reset"
    for _ in range(50):
        try:
            req = urllib.request.Request(url, data=b"{}", headers={"Content-Type": "application/json"})
            with urllib.request.urlopen(req, timeout=0.5) as r:
                return json.loads(r.read().decode())
        except OSError:
            time.sleep(0.05)
    raise RuntimeError("sandbox did not become ready")

p1 = free_port()
proc1 = subprocess.Popen([launcher, "--port", str(p1)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
assert wait_reset(p1)["status"] == "reset"
proc1.send_signal(signal.SIGINT)
assert proc1.wait(timeout=5) == 0
print("PASS: virtual launcher dry-run, live sandbox, and clean shutdown verified")
PY
