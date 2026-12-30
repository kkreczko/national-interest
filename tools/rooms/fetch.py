import json
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
RAW = os.path.join(os.path.dirname(os.path.dirname(HERE)), "data/raw/rooms")


def fetch(url, path):
    if os.path.exists(path) and os.path.getsize(path):
        return
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(["curl", "-A", "curl", "-fsSL", "--retry", "3", "-o", path + ".part", url], check=True)
    os.rename(path + ".part", path)


def main():
    for name in json.load(open(os.path.join(HERE, "rooms.json")))["parts"]:
        about = os.path.join(RAW, "api", name + ".json")
        fetch("https://api.polyhaven.com/files/" + name, about)
        blend = json.load(open(about))["blend"]["1k"]["blend"]
        fetch(blend["url"], os.path.join(RAW, name, name + ".blend"))
        for path, file in blend.get("include", {}).items():
            if path.startswith("/") or ".." in path.split("/"):
                raise SystemExit(f"{name} names a file outside its folder: {path}")
            fetch(file["url"], os.path.join(RAW, name, path))


if __name__ == "__main__":
    main()
