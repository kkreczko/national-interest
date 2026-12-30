import numpy as np
from scipy import ndimage as nd
from map_common import *


def fbm(n, rng, base, octaves, fall=.55):
    f = np.fft.fftfreq(n) * n
    k = np.hypot(*np.meshgrid(f, f))
    out = np.zeros((n, n))
    for o in range(octaves):
        c = base * 2 ** o
        x = np.fft.ifft2(np.fft.fft2(rng.normal(size=(n, n))) * np.exp(-((k - c) / (c * .45)) ** 2)).real
        out += x / x.std() * fall ** o
    return out / out.std()


def noise():
    rng = np.random.default_rng(7)
    n = 512
    pack = lambda x: np.clip(127.5 + x * 42, 0, 255)
    fibre = nd.gaussian_filter(rng.normal(size=(n, n)), (.6, 3), mode="wrap") + nd.gaussian_filter(rng.normal(size=(n, n)), (3, .6), mode="wrap")
    return np.dstack([pack(fbm(n, rng, 3, 6)), pack(fibre / fibre.std() * .7 + fbm(n, rng, 60, 2) * .5), pack(fbm(n, rng, 9, 4, .7))]).astype(np.uint8)


if __name__ == "__main__":
    save_bin("noise.bin", noise())
