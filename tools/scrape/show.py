#!/usr/bin/env python3
"""Print research/posts.jsonl compactly for reading.

usage: show.py FILE [--source S] [--thread ID-or-title-substring] [--titles] [--after YYYY-MM-DD]
               [--grep REGEX] [--from N --to M] [--max CHARS]
--titles lists threads as index|posts|first date|title|thread id."""
import json, sys, argparse, collections
ap = argparse.ArgumentParser()
ap.add_argument("file")
ap.add_argument("--source")
ap.add_argument("--thread")
ap.add_argument("--titles", action="store_true")
ap.add_argument("--from", dest="frm", type=int, default=0)
ap.add_argument("--to", type=int, default=10**9)
ap.add_argument("--max", type=int, default=400)
ap.add_argument("--after", default="")
ap.add_argument("--grep")
a = ap.parse_args()
rows = [json.loads(l) for l in open(a.file, encoding="utf-8")]
if a.source:
    rows = [r for r in rows if r["source"] == a.source]
if a.thread:
    rows = [r for r in rows if a.thread in r["thread"] or a.thread.lower() in r["thread_title"].lower()]
if a.after:
    rows = [r for r in rows if (r["date"] or "") >= a.after]
if a.grep:
    import re
    rx = re.compile(a.grep, re.I)
    rows = [r for r in rows if rx.search(r["text"])]
if a.titles:
    c = collections.OrderedDict()
    for r in rows:
        k = r["thread"]
        if k not in c:
            c[k] = [r["thread_title"], 0, r["date"] or "", r["thread"].rstrip("/").split("/")[-1]]
        c[k][1] += 1
    for i, (k, v) in enumerate(c.items()):
        print(f"{i}|{v[1]}|{v[2][:7]}|{v[0][:80]}|{v[3]}")
    sys.exit()
for i, r in enumerate(rows):
    if i < a.frm or i >= a.to:
        continue
    t = " ".join(r["text"].split())
    d = "*DEV*" if r.get("developer") else ""
    print(f"[{i}] {(r['date'] or '')[:10]} {r['author']}{d} {r['id'][-6:]}: {t[:a.max]}")
