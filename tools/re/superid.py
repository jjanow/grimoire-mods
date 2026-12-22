#!/usr/bin/env python3
"""The game's own item descriptions (SUPERID.TXT) by item id (guide, s69). Stdout only.

usage: superid.py GAME_DIR ID...     the description of each item id (`@ITEMS` index), with its name

SUPERID.TXT is a text file of the same layout as MASTER.TXT (rsf.Pack.texts): groups whose first string is
`@NNNNN` (the item id) followed by the description's strings; `[new]` / `[pag]` mark breaks. Run with
`python3 -I`; never commit its output in bulk (game data); the guide states facts from it in its own words.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    p = Pack(Path(sys.argv[1]))
    s, g = p.texts("SUPERID.TXT")
    desc = {int(s[a][1:]): " ".join(s[a + 1:a + c]) for a, c in g if s[a][:1] == "@" and s[a][1:].isdigit()}
    ms, mg = p.texts()
    a, c = next((a, c) for a, c in mg if ms[a] == "@ITEMS")
    names = ms[a:a + c]
    for i in map(int, sys.argv[2:]):
        print(f"{i} {names[i] if i < len(names) else '?'}: {desc.get(i, '-')}")


if __name__ == "__main__":
    main()
