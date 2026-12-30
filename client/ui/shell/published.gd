class_name Published
extends RefCounted

const FIGURES := ["gdp_real", "gdp_head", "growth", "inflation", "unemployment", "debt", "bond_yield", "gini", "health", "education", "crime", "trust"]
const NEEDS := {"gdp_head": ["gdp", "fx", "population"], "debt": ["debt", "gdp"]}
const TOPICS := {"gdp_real": "", "gdp_head": "", "debt": "debt_gdp"}
const WHOLE := ["debt", "gini", "health", "education", "crime", "trust"]

static func title(k: String) -> String:
	return Poster.capital(plain(k))

static func plain(k: String) -> String:
	return Kit.t("shell.figure." + k if k in ["gdp_head", "debt"] else "metric." + k)

static func metrics(list: Array) -> Array:
	var out := {}
	for k: String in list:
		for m: String in NEEDS.get(k, [k]):
			out[m] = true
	return out.keys()

static func values(series: Dictionary, k: String) -> Array:
	var need: Array = NEEDS.get(k, [k])
	var out: Array = []
	if need.any(func(m: String) -> bool: return not series.has(m)):
		return out
	for i in series[need[0]].size():
		var v := float(series[need[0]][i])
		match k:
			"gdp_real": v = v / maxf(float(series.gdp_real[0]), 1e-9) - 1.0
			"debt": v = v / maxf(float(series.gdp[i]), 1e-9)
			"gdp_head": v = v / maxf(float(series.fx[i]), 1e-9) / maxf(float(series.population[i]), 1e-9) * 1000.0
		out.append(v)
	return out

static func say(k: String, v: float) -> String:
	if k == "gdp_head":
		return I18n.num(v, 0) + " USD"
	if k in ["gdp_real", "growth"]:
		return ("−" if v < -0.0005 else "+" if v >= 0.0005 else "") + I18n.percent(absf(v), 1)
	return I18n.percent(v, 0 if k in WHOLE else 1)

static func states() -> Array:
	return range(Game.defs.countries.size()).filter(func(i: int) -> bool: return Game.alive(i))

static func read(p: PanelBase, ids: Array, list: Array) -> Dictionary:
	var now: int = p._serial
	var need := metrics(list)
	var got := {"left": ids.size(), "start": 0, "series": {}}
	for id: int in ids:
		_one(id, need, got)
	while got.left > 0:
		await Engine.get_main_loop().process_frame
	return got if p.is_inside_tree() and now == p._serial else {}

static func _one(id: int, need: Array, got: Dictionary) -> void:
	var r: Dictionary = await Net.ask("world.history", {"country": id, "metrics": need})
	if r.ok:
		got.start = int(r.result.start)
		got.series[id] = r.result.series
	got.left -= 1

static func neighbours(p: PanelBase) -> Array:
	var d: Variant = await p.get_data("nations.borders")
	return [] if d == null else d.neighbours.map(func(n: Dictionary) -> int: return int(n.country)).filter(func(i: int) -> bool: return i != Game.me() and Game.alive(i))

static func largest() -> Array:
	var ids := states().filter(func(i: int) -> bool: return i != Game.me())
	ids.sort_custom(func(a: int, b: int) -> bool: return Game.defs.countries[a].gdp > Game.defs.countries[b].gdp)
	return ids
