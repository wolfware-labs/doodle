import json
import os
from pathlib import Path
import subprocess
import sys

out = Path(os.environ["CARGO_TARGET_DIR"])
folder = out / "evidence"
cargo = ["cargo", "+1.99.1", "build", "--release", "--frozen", "--jobs", "1", "--message-format", "json"]


def rebuild(package, label, flags):
    loads = [os.getloadavg()[0]]
    timed = folder / (label + ".time")
    cmd = ["/usr/bin/time", "-o", str(timed), "-f", "%U %S"] + cargo + ["-p", package] + flags
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True)
    while True:
        try:
            output, _ = proc.communicate(timeout=0.2)
            break
        except subprocess.TimeoutExpired:
            loads.append(os.getloadavg()[0])
    loads.append(os.getloadavg()[0])
    assert proc.returncode == 0
    (folder / (label + ".jsonl")).write_text(output)
    artifacts = []
    for line in output.splitlines():
        msg = json.loads(line)
        if msg["reason"] == "compiler-message":
            print(msg["message"]["rendered"])
            raise ValueError("compiler diagnostic")
        if msg["reason"] == "compiler-artifact":
            artifacts.append((msg["target"]["name"], msg["fresh"]))
    print(label, artifacts, flush=True)
    assert [name for name, fresh in artifacts if not fresh] == [package.replace("-", "_")]
    if package == "build50":
        result = subprocess.check_output([out / "release/build50"], text=True).strip()
        print(result)
        assert result == "types=50 sum=1275 labels=50"
    user, system = map(float, timed.read_text().split())
    assert user > 0
    print(label, user, system, min(loads), max(loads), loads[-1], flush=True)


if sys.argv[1] == "macro":
    rebuild("record-derive", "macro", [])
else:
    methods = ["plain", "derived", "closures"]
    for i in range(3):
        for method in methods[i:] + methods[:i]:
            Path("build50/src/main.rs").touch()
            rebuild("build50", f"{method}{i}", ["--features", method])
