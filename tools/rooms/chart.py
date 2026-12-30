import os
import sys

import cv2
import numpy as np

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SEA, LOW, HIGH, INK = (np.array(c, np.float32) for c in ((196, 192, 178), (190, 203, 200), (142, 160, 172), (70, 62, 58)))


def main(out):
    a = cv2.imread(os.path.join(HERE, "client/map/height.png")).astype(np.float32)
    h = cv2.resize(a[..., 2] * 256 + a[..., 1] - 12000, (3072, 1526), interpolation=cv2.INTER_AREA)
    land = np.clip(h / 3 + 0.5, 0, 1)[..., None]
    t = np.clip(h / 3000, 0, 1)[..., None] ** 0.6
    page = SEA + (LOW + (HIGH - LOW) * t - SEA) * land
    lines = np.zeros(h.shape, np.float32)
    soft = cv2.GaussianBlur(h, (0, 0), 2.0)
    for level, force in ((0, 1.0), (200, 0.3), (500, 0.35), (1000, 0.4), (2000, 0.45), (3500, 0.5)):
        side = ((h if level == 0 else soft) > level).astype(np.uint8)
        rim = cv2.morphologyEx(side, cv2.MORPH_GRADIENT, np.ones((3, 3), np.uint8)).astype(np.float32)
        lines = np.maximum(lines, rim * force)
    tall, wide = h.shape
    for k in range(1, 24):
        lines[:, k * wide // 24] = np.maximum(lines[:, k * wide // 24], 0.45)
    for k in range(1, 12):
        lines[k * tall // 12] = np.maximum(lines[k * tall // 12], 0.45)
    page = page + (INK - page) * lines[..., None]
    page = cv2.copyMakeBorder(page, 6, 6, 6, 6, cv2.BORDER_CONSTANT, value=INK.tolist())
    page = cv2.copyMakeBorder(page, 60, 60, 60, 60, cv2.BORDER_CONSTANT, value=(214, 214, 206))
    cv2.imwrite(out, np.clip(page, 0, 255).astype(np.uint8))


if __name__ == "__main__":
    main(sys.argv[1])
