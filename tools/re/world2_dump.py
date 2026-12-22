"""Dump decoded data-pack entries to a scratch folder for reading (lane world2 helper; prints game data: don't publish it in bulk).

usage: world2_dump.py GAME_DIR OUT_DIR TYPE...   e.g. SKP NTX TXT MAP DBS
Sectioned text entries (flags bit 4) are written one string per line as `index<TAB>text` (newlines shown as \\n).
Run with `python3 -I`.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    p = Pack(Path(sys.argv[1]))
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    want = set(sys.argv[3:])
    tl = list(p.type_list())
    for k, (_i, n, first) in enumerate(tl):
        if n not in want:
            continue
        end = tl[k + 1][2] if k + 1 < len(tl) else len(p.ents)
        for i in range(first, end):
            name = p.name(i)
            if name.startswith("FILEPAD"):
                continue
            d = p.entry(i)
            if p.ents[i][0xD] & 0x10:
                strs, _g = p.texts(name)
                txt = "\n".join(f"{j}\t{s.replace(chr(13), '').replace(chr(10), chr(92) + 'n')}" for j, s in enumerate(strs))
                (out / (name + ".lines")).write_text(txt, encoding="latin1")
            else:
                (out / name).write_bytes(d)


if __name__ == "__main__":
    main()
