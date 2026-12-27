import fnmatch, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SKIPPED = ("i18n/", "raw/")
KINDS = {"data", "mixed", "estimate", "writing"}


def rows(text):
    part = re.search(r"^## Every file under `data`$(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not part: raise SystemExit("SOURCES.md has no section \"Every file under `data`\"")
    table = re.search(r"^\| Files \| Kind \|.*?(?=\n\n|\Z)", part[1], re.M | re.S)
    if not table: raise SystemExit("the section has no table with the columns Files and Kind")
    for line in table[0].splitlines()[2:]:
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        yield cells, re.findall(r"`([^`]+)`", cells[0]), re.findall(r"`((?:tools|crates)/[^`]+\.py)`", line)


def fits(path, pattern):
    a, b = path.split("/"), pattern.split("/")
    return len(a) == len(b) and all(fnmatch.fnmatchcase(x, y) for x, y in zip(a, b))


def check(root):
    data = root / "data"
    files = sorted("data/" + p.relative_to(data).as_posix() for p in data.rglob("*") if p.is_file())
    files = [f for f in files if f != "data/SOURCES.md" and not f[5:].startswith(SKIPPED)]
    faults, seen, count = [], {}, dict.fromkeys(sorted(KINDS), 0)
    for cells, patterns, scripts in rows((data / "SOURCES.md").read_text(encoding="utf-8")):
        name = cells[0][:60]
        if len(cells) != 4 or not all(cells): faults.append(f"{name}: a line needs four filled columns")
        if not patterns: faults.append(f"{name}: no path in the first column")
        if len(cells) < 2 or cells[1] not in KINDS: faults.append(f"{name}: the kind must be one of {', '.join(sorted(KINDS))}"); continue
        for s in scripts:
            if not (root / s).is_file(): faults.append(f"{name}: the script {s} does not exist")
        for p in patterns:
            hits = [f for f in files if fits(f, p)]
            if not hits: faults.append(f"{p}: the line covers no file")
            for f in hits:
                if f in seen: faults.append(f"{f}: covered twice, by {seen[f]} and {p}")
                else: seen[f] = p; count[cells[1]] += 1
    faults += [f"{f}: no line in data/SOURCES.md" for f in files if f not in seen]
    return files, count, faults


if __name__ == "__main__":
    files, count, faults = check(pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT)
    for f in faults: print(f)
    print(f"{len(files)} files: " + ", ".join(f"{n} {k}" for k, n in count.items()) + f"; faults: {len(faults)}")
    sys.exit(bool(faults))
