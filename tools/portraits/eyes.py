import os

from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "data/raw/human/eyes")
IRIS = {"brown": (104, 62, 34), "brownlight": (142, 94, 52), "blue": (74, 122, 168), "grey": (112, 126, 134), "green": (92, 134, 84), "bluegreen": (70, 134, 140)}


def main():
    os.makedirs(OUT, exist_ok=True)
    n = 1024
    for name, c in IRIS.items():
        im = Image.new("RGB", (n, n), (238, 236, 228))
        d = ImageDraw.Draw(im)
        for x, y in ((0.707, 0.293), (0.29, 0.707)):
            def dot(r, color, dx=0.0, dy=0.0):
                d.ellipse([(x + dx - r) * n, (y + dy - r) * n, (x + dx + r) * n, (y + dy + r) * n], fill=color)
            dot(0.150, tuple(k // 3 for k in c))
            dot(0.130, c)
            dot(0.072, (22, 20, 24))
            dot(0.028, (255, 255, 255), -0.045, -0.050)
        im.putalpha(Image.open(os.path.join(os.path.dirname(OUT), "packs/eyes/materials", name + "_eye.png")).convert("RGBA").getchannel("A").resize((n, n)))
        im.save(os.path.join(OUT, name + ".png"))


main()
