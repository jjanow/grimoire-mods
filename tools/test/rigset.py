"""rigset.py mod.key=value ... < settings.toml > settings.toml: set keys inside each mod's table (s56).

The manager's default-config, with selected values replaced in their [mod] table; a key that table lacks is
added at its end. Values are written as given (TOML: true, 4, "Pause").
"""
import sys

sets = {}
for a in sys.argv[1:]:
    k, _, v = a.partition("=")
    mod, _, key = k.partition(".")
    if not key or not v:
        sys.exit(f"rigset: expected mod.key=value, got {a!r}")
    sets.setdefault(mod, {})[key] = v
out, table, seen = [], None, set()


def close():
    for key, v in sets.get(table, {}).items():
        if (table, key) not in seen:
            out.append(f"{key} = {v}")
            seen.add((table, key))


for line in sys.stdin.read().splitlines():
    s = line.strip()
    if s.startswith("[") and s.endswith("]"):
        close()
        table = s[1:-1]
    elif table in sets and "=" in s and not s.startswith("#"):
        key = s.split("=", 1)[0].strip()
        if key in sets[table]:
            line = f"{key} = {sets[table][key]}"
            seen.add((table, key))
    out.append(line)
close()
missing = [f"{m}.{k}" for m in sets for k in sets[m] if (m, k) not in seen]
if missing:
    sys.exit(f"rigset: no table for {missing}")
print("\n".join(out))
