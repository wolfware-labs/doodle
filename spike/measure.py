from pathlib import Path
import json
import os
import re
import subprocess

out = Path(os.environ["CARGO_TARGET_DIR"])
folder = out / "evidence"
forms = ["plain", "typed", "cell", "block", "text", "borrow"]
tables = ["derived", "closures"]


def sample(table, form, n):
    cmd = ["perf", "stat", "-x", ";", "-e", "instructions:u", "--",
           out / "release/measure", table, form, str(n)]
    loads = [os.getloadavg()[0]]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    while True:
        try:
            output, counters = proc.communicate(timeout=0.02)
            break
        except subprocess.TimeoutExpired:
            loads.append(os.getloadavg()[0])
    loads.append(os.getloadavg()[0])
    assert proc.returncode == 0, counters
    m = re.fullmatch(r"rows=100000 iterations=(\d+) cpu_ns=(\d+) ResultSet \{ count: 100000, sum: ([\d.]+), hash: (\d+) \}\n", output)
    assert m and int(m[1]) == n and (int(m[2]) > 0) == (n > 0), output
    assert (float(m[3]),int(m[4])) == ((0,4118276892020803772) if form in ["text","borrow"] else (1796604,0))
    counter = counters.strip().split(";")
    assert counter[2] == "instructions:u" and float(counter[4]) == 100, counters
    assert int(counter[0]) > 0
    return dict(n=n, cpu=int(m[2]), instructions=int(counter[0]), loads=loads, output=output, perf=counters)


def pair(group, i, table, form):
    zero = sample(table, form, 0)
    run = sample(table, form, 30)
    net = run["instructions"] - zero["instructions"]
    assert net > 0
    print(group, i, table, form, net, run["cpu"], run["loads"][-1], flush=True)
    log.write(json.dumps(dict(group=group, i=i, table=table, form=form, zero=zero, run=run, net=net))+"\n")
    log.flush()


with (folder / "measure.jsonl").open("x") as log:
    for i in range(4):
        for table in tables[::(-1)**i]:
            pair("control", i, table, "plain")
    for i in range(4):
        for j, form in enumerate(forms[::(-1)**i]):
            for table in tables[::(-1)**(i//2+j)]:
                pair("test", i, table, form)
