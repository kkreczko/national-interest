import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "portraits"))
import style

LOOK = json.load(open(os.path.join(HERE, "rooms.json")))


def finished(x, level):
    c = LOOK["finish"]
    x = x / np.median(x @ style.LUMA) * level
    x = x + (style.blur(x, x.shape[1] / 70) - x) * c["bloom"]
    light = (x @ style.LUMA)[..., None]
    y = style.filmic(x)
    y = y * (1 - c["soft"]) + np.clip(x / np.maximum(light, 1e-5) * style.filmic(light), 0, 1) * c["soft"]
    grey = (y @ style.LUMA)[..., None]
    y = style.srgb(style.shrink((grey + (y - grey) * c["colour"]).astype(np.float32), tuple(c["size"])))
    return np.clip(y + c["sharpen"] * (y - style.blur(y, 0.8)), 0, 1)


if __name__ == "__main__":
    renders, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for name, room in LOOK["rooms"].items():
        path = os.path.join(renders, name + ".npy")
        if os.path.exists(path):
            y = finished(np.load(path).astype(np.float32), room["level"])
            Image.fromarray((y * 255 + 0.5).astype(np.uint8)).save(os.path.join(out, name + ".webp"), "WEBP", quality=LOOK["finish"]["quality"], method=6)
