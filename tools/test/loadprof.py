#!/usr/bin/env python3
"""usage: loadprof.py ALL.S PERF.TXT [N]  -- buckets perf samples (loadprof.sh's perf.txt) by exe function.

ALL.S is `objdump -d -M intel --start-address=0x401000 --stop-address=0x640000 Grimoire.exe` output; function
starts are taken as every direct call/jmp target in it (thunks included), so a sample counts towards the nearest
target at or below its address. Exe samples are those in the perf map (`/tmp/perf-PID.map`, shown as [JIT])."""
import bisect
import collections
import re
import sys

starts = set()
for line in open(sys.argv[1]):
    m = re.search(r"\t(?:call|jmp)\s+0x([0-9a-f]+)$", line.rstrip())
    if m:
        starts.add(int(m.group(1), 16))
starts = sorted(starts)
exe, other, n = collections.Counter(), collections.Counter(), 0
for line in open(sys.argv[2]):
    ip, dso = line.split(None, 1)
    n += 1
    v = int(ip, 16)
    if "perf-" in dso and 0x401000 <= v < 0x640000:
        exe[starts[bisect.bisect_right(starts, v) - 1]] += 1
    else:
        other[dso.strip()[-50:]] += 1
print("samples", n, "exe", sum(exe.values()))
for a, k in exe.most_common(int(sys.argv[3]) if len(sys.argv) > 3 else 20):
    print(f"{a:#x} {k} {100 * k / n:.1f}%")
for a, k in other.most_common(5):
    print(a, k, f"{100 * k / n:.1f}%")
