import concurrent.futures as cf, json, pathlib, sys, urllib.error, urllib.request
import numpy as np
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data/raw/climate"
UA = {"User-Agent": "climate-data-fetch/1.0"}
S3 = "https://nasa-power.s3.us-west-2.amazonaws.com"
ZARR = {"merra2": ("merra2/temporal/power_merra2_monthly_temporal_utc.zarr", ("T2M", "PRECTOTCORR", "WS50M")), "srb": ("srb/temporal/power_srb_monthly_temporal_utc.zarr", ("ALLSKY_SFC_SW_DWN",))}
USGS = "https://earthquake.usgs.gov/fdsnws/event/1/query?format=csv&eventtype=earthquake&orderby=time-asc"


def fetch(url, tries=4):
    for k in range(tries):
        try: return urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=180).read()
        except urllib.error.HTTPError as e:
            if e.code in (403, 404): return None
        except OSError: pass
    raise RuntimeError(f"nie udało się pobrać {url}")


def get(job):
    path, url = RAW / job[0], job[1]
    if path.exists(): return 0
    path.parent.mkdir(parents=True, exist_ok=True)
    body = fetch(url)
    part = path.with_suffix(path.suffix + ".part")
    part.write_bytes(body or b"")
    part.rename(path)
    return len(body or b"")


def land():
    m = json.load(open(ROOT / "client/map/map.json"))["world"]
    y, x = np.nonzero(np.asarray(Image.open(ROOT / "client/map/regions.png"))[2::4, 2::4].any(2))
    lon = np.degrees((x * 4 + 2.5) / m["width"] * (m["x1"] - m["x0"]) + m["x0"])
    lat = np.degrees(2.5 * (np.arctan(np.exp(.8 * (m["y1"] - (y * 4 + 2.5) / m["height"] * (m["y1"] - m["y0"])))) - np.pi / 4))
    towns = json.load(open(ROOT / "data/world/regions.json"))
    extra = [(r[a], r[b]) for r in towns for a, b in (("lat", "lon"), ("city_lat", "city_lon"))]
    return np.append(lat, [e[0] for e in extra]), np.append(np.where(lon > 180, lon - 360, lon), [e[1] for e in extra])


def jobs():
    lat, lon = land()
    out = []
    for name, (root, fields) in ZARR.items():
        meta = RAW / name / "zmetadata.json"
        get((f"{name}/zmetadata.json", f"{S3}/{root}/.zmetadata"))
        arrays = json.loads(meta.read_text())["metadata"]
        out += [(f"{name}/{k}.0", f"{S3}/{root}/{k}/0") for k in ("lat", "lon", "time")]
        for f in fields:
            _, ny, nx = arrays[f + "/.zarray"]["shape"]
            _, cy, cx = arrays[f + "/.zarray"]["chunks"]
            step_y, step_x = 180 / (ny - 1) if ny % 2 else 180 / ny, 360 / nx
            y = np.clip(((lat + 90) / step_y)[:, None] + np.arange(-1, 2), 0, ny - 1).astype(int) // cy
            x = (((lon + 180) / step_x)[:, None] + np.arange(-1, 2)).astype(int) % nx // cx
            need = {(int(p), int(q)) for i in range(3) for j in range(3) for p, q in np.unique(np.stack([y[:, i], x[:, j]]), axis=1).T}
            out += [(f"{name}/{f}/{y}.{x}", f"{S3}/{root}/{f}/0.{y}.{x}") for y, x in sorted(need)]
    out += [(f"usgs/{y}.csv", f"{USGS}&minmagnitude=5.5&starttime={y}-01-01&endtime={y + 5}-01-01") for y in range(1965, 2025, 5)]
    out += [(f"hazel/{p}.json", f"https://www.ngdc.noaa.gov/hazel/hazard-service/api/v1/earthquakes?minYear=1965&minDeaths=10&itemsPerPage=200&page={p}") for p in range(1, 5)]
    base = "https://www.nhc.noaa.gov/data/hurdat/"
    names = [s.split('"')[0] for s in fetch(base).decode().split('href="')[1:]]
    for tag, start in (("atlantic", "hurdat2-1851-2025"), ("nepac", "hurdat2-nepac-1949-2025")):
        out.append((f"hurdat/{tag}.txt", base + sorted(n for n in names if n.startswith(start))[-1]))
    return out + [("jma/bst_all.zip", "https://www.jma.go.jp/jma/jma-eng/jma-center/rsmc-hp-pub-eg/Besttracks/bst_all.zip")]


todo = jobs()
slow = [j for j in todo if j[0].startswith(("usgs", "hazel"))]
fast = [j for j in todo if j not in slow]
print(len(todo), "plików", flush=True)
size = sum(map(get, slow))
with cf.ThreadPoolExecutor(6) as ex: size += sum(ex.map(get, fast))
print("pobrano", size // 1_000_000, "MB")
sys.exit(0)
