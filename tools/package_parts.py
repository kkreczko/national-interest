import hashlib
import json
import os
import sys
import zipfile

ENGINE = {"NationalInterest.x86_64", "NationalInterest.exe"}
SERVER = {"ni-server", "ni-server.exe", "national-interest", "national-interest.exe"}
ORDER = ["engine", "client", "map", "server", "data"]


def part_of(path):
    if path in ENGINE:
        return "engine"
    if path == "NationalInterest.pck":
        return "client"
    if path.startswith("map/data/"):
        return "map"
    if path in SERVER:
        return "server"
    return "data"


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def pack(stage, paths, target):
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for p in paths:
            z.write(os.path.join(stage, p), p)
    return {"name": os.path.basename(target), "sha256": digest(target), "size": os.path.getsize(target)}


def main():
    stage, out, platform = sys.argv[1:4]
    files = sorted(os.path.relpath(os.path.join(d, f), stage).replace(os.sep, "/") for d, _, fs in os.walk(stage) for f in fs)
    files = [f for f in files if f != "parts.json"]
    groups = {k: [f for f in files if part_of(f) == k] for k in ORDER}
    parts = {}
    for k in ORDER:
        lines = "".join("%s:%s\n" % (f, digest(os.path.join(stage, f))) for f in groups[k])
        parts[k] = {"id": hashlib.sha256(lines.encode()).hexdigest(), "files": groups[k]}
    with open(os.path.join(stage, "parts.json"), "w") as f:
        json.dump(parts, f)
    result = pack(stage, files + ["parts.json"], os.path.join(out, "NationalInterest-%s-x86_64.zip" % platform))
    result["parts"] = []
    for k in ORDER:
        entry = pack(stage, groups[k], os.path.join(out, "NationalInterest-%s-%s.zip" % (platform, k)))
        entry.update({"part": k, "id": parts[k]["id"]})
        result["parts"].append(entry)
    print(json.dumps(result))


main()
