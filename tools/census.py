import json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TRIVIAL = {0.0, 0.5, 1.0, 2.0, 3.0, 4.0, 10.0, 12.0, 52.0, 100.0}
KINDS = ["read", "second_hand", "fitted", "physical", "estimate"]
STRING = re.compile(r'r(#+)".*?"\1|r"[^"]*"|b?"(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)\'', re.S)
NUMBER = re.compile(r"(?<![\w.])\d[\d_]*\.\d[\d_]*(?:[eE][+-]?\d+)?(?:_?f(?:32|64))?(?![\w.])")


def literals(text):
    for m in NUMBER.finditer(STRING.sub('""', text)):
        yield float(re.sub(r"_?f(32|64)$", "", m[0]).replace("_", ""))


def crates(root):
    for c in sorted((root / "crates").iterdir()):
        files = sorted((c / "src").rglob("*.rs"))
        texts = [f.read_text(encoding="utf-8") for f in files]
        numbers = [x for t in texts for x in literals(t) if x not in TRIVIAL]
        if files: yield c.name, sum(t.count("\n") for t in texts), len(numbers)


def leaves(value, path=()):
    if isinstance(value, dict):
        for k, v in value.items(): yield from leaves(v, (*path, *k.split(".")))
    elif isinstance(value, list):
        for i, v in enumerate(value): yield from leaves(v, (*path, str(i)))
    elif isinstance(value, (int, float)) and not isinstance(value, bool): yield path


def marks(sources):
    out = {}
    for kind in KINDS:
        for key in sources.get(kind, {}):
            for path in key.split(","): out.setdefault(tuple(path.strip().split(".")), set()).add(kind)
    return out


def marked(root):
    for f in sorted((root / "data").rglob("*.json")):
        name = f.relative_to(root).as_posix()
        if name.startswith(("data/i18n/", "data/raw/")): continue
        value = json.loads(f.read_text(encoding="utf-8"))
        sources = value.get("sources") if isinstance(value, dict) else None
        if not isinstance(sources, dict) or not set(sources) & set(KINDS): continue
        given, count, used = marks(sources), dict.fromkeys([*KINDS, "unmarked"], 0), set()
        for path in leaves({k: v for k, v in value.items() if k != "sources"}):
            hit = next((path[:n] for n in range(len(path), 0, -1) if path[:n] in given), None)
            count[max(given[hit], key=KINDS.index) if hit else "unmarked"] += 1
            if hit: used.add(hit)
        faults = [f"{'.'.join(p)}: marks no number" for p in given if p not in used] + [f"{'.'.join(p)}: marked {' and '.join(sorted(k))}" for p, k in given.items() if len(k) > 1]
        yield name, count, faults + [f"{k}: not a kind of mark" for k in sources if k not in KINDS]


def table(head, rows):
    print("| " + " | ".join(head) + " |"); print("|---|" + "---:|" * (len(head) - 1))
    for r in rows: print("| " + " | ".join(f"{x:,}" if isinstance(x, int) else x for x in r) + " |")


if __name__ == "__main__":
    root = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT
    code = list(crates(root))
    table(["Crate", "Lines in `src`", "Decimal literals that are not trivial"], [*code, ("together", sum(r[1] for r in code), sum(r[2] for r in code))])
    data = list(marked(root))
    print()
    if not data: print("No data file carries marks."); sys.exit()
    head = [*KINDS, "unmarked"]
    table(["Data file", *(h.replace("_", " ") for h in head)], [*((f"`{n}`", *(c[k] for k in head)) for n, c, _ in data), ("together", *(sum(c[k] for _, c, _ in data) for k in head))])
    faults = [f"{n}: {x}" for n, _, l in data for x in l]
    if faults: print("\n" + "\n".join(faults))
