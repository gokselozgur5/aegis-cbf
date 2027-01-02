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
import json, os, signal, socket, subprocess, sys, tempfile, time, urllib.request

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

with tempfile.TemporaryDirectory() as tmp:
    stt, model, pidf, outf = f"{tmp}/stt.sh", f"{tmp}/m.bin", f"{tmp}/stt.pid", f"{tmp}/out.log"
    open(model, "wb").close()
    with open(stt, "w", encoding="utf-8") as f:
        f.write(f"#!/bin/sh\necho $$ > '{pidf}'\nprintf '[BLANK_AUDIO]\\nStop!\\n'\nexec sleep 30\n")
    os.chmod(stt, 0o755)
    env = {**os.environ, "WHISPER_STREAM": stt, "WHISPER_MODEL": model}
    p2 = free_port()
    with open(outf, "a", encoding="utf-8") as log:
        proc2 = subprocess.Popen([launcher, "--port", str(p2), "--with-voice"], stdout=log, stderr=log, env=env)
        assert wait_reset(p2)["status"] == "reset"
        for _ in range(100):
            if '"reason":"voice_stop"' in open(outf, encoding="utf-8").read():
                break
            time.sleep(0.05)
        body = open(outf, encoding="utf-8").read()
        assert '"reason":"voice_stop"' in body, body
        stt_pid = int(open(pidf, encoding="utf-8").read().strip())
        proc2.send_signal(signal.SIGTERM)
        assert proc2.wait(timeout=5) == 0
    try:
        os.kill(stt_pid, 0)
        raise AssertionError(f"orphan stt process still alive: {stt_pid}")
    except ProcessLookupError:
        pass
print("PASS: virtual launcher dry-run, live sandbox, voice-stop pipeline, and clean shutdown verified")
PY
