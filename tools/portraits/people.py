import json
import os
import random
import sys

GROUPS = {
    "euro": ({"caucasian": 1.0}, "caucasian", 0.0, 44, 26),
    "mena": ({"caucasian": 0.78, "african": 0.14, "asian": 0.08}, "african", 0.24, 24, 14),
    "africa": ({"african": 1.0}, "african", 1.0, 26, 16),
    "sasia": ({"caucasian": 0.62, "african": 0.20, "asian": 0.18}, "african", 0.50, 22, 12),
    "easia": ({"asian": 1.0}, "asian", 0.0, 26, 16),
    "seasia": ({"asian": 0.78, "african": 0.22}, "african", 0.26, 20, 12),
    "latin": ({"caucasian": 0.66, "asian": 0.22, "african": 0.12}, "african", 0.22, 24, 14),
}
AGES = [("middleage", 38), ("middleage", 54), ("old", 71)]
MEN_HAIR = ["short01", "short02", "short04", "culturalibre_hair_02", "short", "short", "receding", "crown", "ring", "buzz", None]
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "hair.json")) as f:
    HAIR = json.load(f)
MEN_SUITS = ["toigo_male_suit_3", "toigo_male_suit_tie_and_jacket", "toigo_male_double-breasted_suit", "male_elegantsuit01", "male_elegantsuit01", "male_casualsuit01"]
WOMEN_SUITS = ["toigo_female_suit", "toigo_female_double-breasted_suit", "toigo_female_suit_2", "female_elegantsuit01"]
GLASSES = ["spamrakuen_tbm_glasses_frames_01", "spamrakuen_sagerfrogs_glasses_02", "spamrakuen_sagerfrogs_glasses_04", "kwnet_at_optical_glasses", "spamrakuen_sagerfrogs_glasses_03"]
FEATURES = [("head/head-round", 0, 0.7), ("head/head-square", 0, 0.8), ("head/head-oval", 0, 0.8), ("head/head-rectangular", 0, 0.7), ("head/head-triangular", 0, 0.5), ("head/head-invertedtriangular", 0, 0.6), ("head/head-diamond", 0, 0.6)]
PAIRS = ["head/head-fat", "head/head-scale-vert", "head/head-scale-horiz", "nose/nose-hump", "nose/nose-width1", "nose/nose-width2", "nose/nose-width3", "nose/nose-volume", "nose/nose-greek", "nose/nose-scale-vert", "nose/nose-scale-depth", "nose/nose-flaring", "nose/nose-point-width", "chin/chin-width", "chin/chin-height", "chin/chin-prominent", "chin/chin-bones", "chin/chin-cleft", "chin/chin-prognathism", "mouth/mouth-scale-horiz", "mouth/mouth-upperlip-volume", "mouth/mouth-lowerlip-volume", "mouth/mouth-cupidsbow", "forehead/forehead-temple", "forehead/forehead-scale-vert", "neck/neck-scale-horiz"]
UPDOWN = ["nose/nose-point", "nose/nose-base", "nose/nose-trans", "mouth/mouth-trans", "mouth/mouth-angles", "eyebrows/eyebrows-angle", "eyebrows/eyebrows-trans"]
SIDES = ["cheek/{}-cheek-bones", "cheek/{}-cheek-volume", "cheek/{}-cheek-inner", "eyes/{}-eye-scale", "eyes/{}-eye-height2", "eyes/{}-eye-bag", "ears/{}-ear-scale", "ears/{}-ear-wing"]
RISKY = {"head/head-scale-vert": 0.35, "head/head-scale-horiz": 0.35, "eyes/{}-eye-scale": 0.35, "nose/nose-trans": 0.35, "mouth/mouth-trans": 0.35, "neck/neck-scale-horiz": 0.4, "chin/chin-prognathism": 0.45, "chin/chin-height": 0.45}


def face(r, exists, woman=False):
    f = {}
    for name, a, b in r.sample(FEATURES, 2):
        f[name] = r.uniform(a, b) * (0.35 if woman and any(k in name for k in ("square", "rect")) else 1.0)

    def signed(low, high, spread):
        x = max(-1, min(1, r.gauss(0, 0.45))) * spread
        if exists(low) and exists(high):
            f[high if x > 0 else low] = abs(x)

    for p in PAIRS:
        signed(p + "-decr", p + "-incr", RISKY.get(p, 0.95))
    for p in UPDOWN:
        signed(p + "-down", p + "-up", RISKY.get(p, 0.7))
    for p in SIDES:
        x = max(-1, min(1, r.gauss(0, 0.45))) * RISKY.get(p, 0.85)
        for s in "lr":
            n = p.format(s) + ("-incr" if x > 0 else "-decr")
            if exists(n):
                f[n] = abs(x) * r.uniform(0.85, 1.0)
    if woman:
        for k in f:
            if k.startswith(("chin", "head", "nose", "neck")):
                f[k] *= 0.6
        f["mouth/mouth-upperlip-volume-incr"] = r.uniform(0.1, 0.6)
        f["mouth/mouth-lowerlip-volume-incr"] = r.uniform(0.1, 0.6)
        f.pop("mouth/mouth-upperlip-volume-decr", None)
        f.pop("mouth/mouth-lowerlip-volume-decr", None)
        f["chin/chin-width-decr"] = r.uniform(0.15, 0.5)
        f.pop("chin/chin-width-incr", None)
        for s in "lr":
            f[f"eyes/{s}-eye-scale-incr"] = 0.25
            f.pop(f"eyes/{s}-eye-scale-decr", None)
    return f


def hair_color(r, group, age):
    if group == "euro":
        c = r.choices(["black", "dark", "brown", "light", "blond", "red"], [1, 4, 4, 2.4, 1.8, 0.6])[0]
    else:
        c = r.choices(["black", "dark"], [4, 1 if group in ("easia", "seasia", "africa") else 2.5])[0]
    turn = r.gauss(57, 7)
    return c if age < turn else "grey" if age < turn + 12 else r.choice(["white", "grey"])


def womens_hair(group, n, seed, age):
    r = random.Random(f"hair {group} {n} {seed}")
    at, which, size = r.random(), r.random(), r.uniform(*HAIR["wave"])
    share = HAIR["lengths"][str(age)]
    short, medium = share["short"], share["medium"]
    short *= 1 - HAIR["kept_long"].get(group, 0.0)
    length = "short" if at < short else "medium" if at < short + medium else "long"
    styles = {**HAIR["styles"], **HAIR["own"].get("easia" if group == "seasia" else group, {})}[length]
    total = 0.0
    for style, part in styles.items():
        total += part / sum(styles.values())
        if which < total:
            break
    return style.rstrip("~"), size if style.endswith("~") else 0.0, tuple(r.choice(HAIR["wraps"]))


def one(group, kind, n, exists):
    race, second, mix, _, _ = GROUPS[group]
    r = random.Random(f"{group}-{kind}-{n}")
    woman = kind in ("f", "scarf")
    sex = "female" if woman else "male"
    main = "asian" if group in ("easia", "seasia") else "african" if group == "africa" else "caucasian"
    w = {k: max(0.0, v + r.gauss(0, 0.06)) for k, v in race.items()} if len(race) > 1 else dict(race)
    total = sum(w.values())
    w = {k: v / total for k, v in w.items()}
    blend = max(0.0, min(0.8, mix + r.gauss(0, 0.09))) if 0 < mix < 1 else 0.0
    feats, fat, yaw = face(r, exists, woman), r.gauss(0.18, 0.32), r.choice([-1, 1]) * r.uniform(14, 27)
    hair = r.randrange(16) if woman else r.choice(MEN_HAIR)
    beard = r.choices([None, "stubble", "moustache", "goatee", "short", "full"], [7, 2, 2, 1.2, 2, 1] if group not in ("mena", "sasia") else [3, 2, 4, 1.5, 3, 2])[0]
    glasses = r.choice(GLASSES) if r.random() < (0.22 if woman else 0.32) else None
    clothes = [r.choice(WOMEN_SUITS if woman else MEN_SUITS)]
    dye = [0.5 + r.choice([0, 0, r.uniform(-0.5, 0.5)]), r.uniform(0.15, 0.7), r.uniform(0.55, 1.05)]
    seed, brows = r.randrange(9999), r.choice(["eyebrow%03d" % i for i in range(1, 13)])
    eyes = r.choices(["brown", "brownlight", "blue", "grey", "green", "bluegreen"], [3, 2, 3, 2, 1.5, 1])[0] if group == "euro" else r.choice(["brown", "brown", "brownlight"])
    extra, cap, band = None, None, None
    grow = r.random()
    if kind == "mil":
        extra, clothes = "cap", ["male_elegantsuit01"]
        cap = r.choice([(0.045, 0.055, 0.028), (0.03, 0.045, 0.05), (0.016, 0.022, 0.045), (0.11, 0.095, 0.055)])
        band = r.choice([(0.12, 0.012, 0.012), (0.02, 0.03, 0.02), (0.012, 0.014, 0.03)])
        cloth = {0.045: (0.11, 0.13, 0.07), 0.03: (0.07, 0.10, 0.11), 0.016: (0.035, 0.05, 0.10), 0.11: (0.22, 0.19, 0.11)}[cap[0]]
        hair, beard = r.choice(["buzz", "short"]), r.choice([None, None, None, "moustache"])
    elif kind == "cle":
        cloth = None
        if group in ("mena", "sasia", "seasia"):
            extra, clothes = r.choice(["turban", "kufi"]), ["donitz_monk_robe"]
            cap = r.choice([(0.62, 0.60, 0.54), (0.02, 0.02, 0.022), (0.55, 0.52, 0.45)])
            hair, beard, dye = "buzz", r.choice(["full", "short"]), [0.5, 0.15, r.choice([0.5, 1.6])]
        else:
            extra, clothes, dye = "clerical", ["toigo_fisherman_sweater"], [0.5, 0.0, 0.10]
            beard = r.choice([None, None, "short", "full"])
    elif kind == "trad":
        cloth = None
        extra, clothes = "ghutra", ["donitz_monk_robe"]
        cap, dye, hair = r.choice([(0.72, 0.70, 0.67), (0.72, 0.70, 0.67), (0.50, 0.16, 0.13)]), [0.5, 0.08, r.choice([2.6, 0.5])], None
        beard = r.choice(["goatee", "short", "moustache", "full"])
    elif kind == "scarf":
        cloth = None
        extra, hair = "scarf", None
        cap = r.choice([(0.03, 0.04, 0.06), (0.10, 0.13, 0.12), (0.22, 0.09, 0.08), (0.30, 0.27, 0.22), (0.06, 0.11, 0.16)])
    else:
        cloth = None
    if woman:
        beard = None
    for stage, (skin_age, age) in enumerate(AGES):
        if kind == "mil" and stage == 0:
            continue
        h = hair
        if not woman and extra is None and grow > 0.55 and stage == 2 and h not in ("ring", None, "buzz"):
            h = "crown" if grow < 0.8 else "receding"
        if h in ("ring", "crown") and stage == 0:
            h = "receding" if h == "crown" else "crown"
        wave = 0.0
        if kind == "f":
            h, wave, wrap = womens_hair(group, n, hair, age)
            extra, cap = (None, None) if h != "wrap" else ("turban", wrap)
            h = "buzz" if h == "wrap" else h
        c = hair_color(random.Random(f"{group}{kind}{n}c"), group, age)
        if h == "toigo_blunt_bob_with_bangs" and c in ("grey", "white"):
            h, wave = "toigo_curled_under_bob", 0.03
        yield {
            "id": f"{group}_{kind}{n:02d}_{stage}", "male": 0.0 if woman else 1.0, "age": age, "fat": max(-0.7, min(1, fat + stage * 0.10)), "muscle": -0.1 * stage,
            "race": w, "features": feats, "skin": f"{skin_age}_{main}_{sex}", "skin2": f"{skin_age}_{second}_{sex}" if blend > 0.02 and second != main else None, "skin_mix": blend,
            "clothes": clothes, "dye": dye if not (kind == "mil") else None, "cloth": cloth, "hair": h, "wave": wave, "hair_color": c, "beard": beard, "brows": brows, "lashes": "eyelashes01", "eyes": eyes,
            "glasses": glasses if stage or grow < 0.5 else None, "yaw": yaw, "seed": seed, "extra": extra, "cap": cap, "band": band, "size": [320, 400],
        }


def everyone(exists):
    for g, (_, _, _, men, women) in GROUPS.items():
        for n in range(men):
            yield from one(g, "m", n, exists)
        for n in range(women):
            yield from one(g, "f", n, exists)
        for n in range(6):
            yield from one(g, "mil", n, exists)
        for n in range(4):
            yield from one(g, "cle", n, exists)
    for n in range(8):
        yield from one("mena", "trad", n, exists)
    for g, k in (("mena", 10), ("sasia", 5), ("seasia", 5)):
        for n in range(k):
            yield from one(g, "scarf", n, exists)


if __name__ == "__main__":
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import human
    known = lambda t: os.path.exists(os.path.join(human.MH, "targets", t + ".target"))
    all_ = list(everyone(known))
    if len(sys.argv) > 3:
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "treatments.json")) as f:
            look = json.load(f)
        chosen = look["samples"] + look["beyond"]
        all_ = sorted((s for s in all_ if s["id"] in chosen), key=lambda s: chosen.index(s["id"]))
    parts = int(sys.argv[2])
    for i in range(parts):
        with open(f"{sys.argv[1]}/part{i}.json", "w") as f:
            json.dump(all_[i::parts], f)
    print(len(all_))
