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

static func months(series: Dictionary, k: String) -> int:
	var need: Array = NEEDS.get(k, [k])
	return series[need[0]].size() if need.all(func(m: String) -> bool: return series.has(m)) else 0

static func at(series: Dictionary, k: String, i: int) -> float:
	var v := float(series[NEEDS.get(k, [k])[0]][i])
	match k:
		"gdp_real": return v / maxf(float(series.gdp_real[0]), 1e-9) - 1.0
		"debt": return v / maxf(float(series.gdp[i]), 1e-9)
		"gdp_head": return v / maxf(float(series.fx[i]), 1e-9) / maxf(float(series.population[i]), 1e-9) * 1000.0
	return v

static func values(series: Dictionary, k: String) -> Array:
	return range(months(series, k)).map(func(i: int) -> float: return at(series, k, i))

static func say(k: String, v: float) -> String:
	if k == "gdp_head":
		return I18n.num(v, 0) + " USD"
	if k in ["gdp_real", "growth"]:
		return ("−" if v < -0.0005 else "+" if v >= 0.0005 else "") + I18n.percent(absf(v), 1)
	return I18n.percent(v, 0 if k in WHOLE else 1)

static func states() -> Array:
	return range(Game.defs.countries.size()).filter(func(i: int) -> bool: return Game.alive(i))

static func read(p: Node, ids: Array, list: Array) -> Dictionary:
	var h: Variant = await p.get_data("world.histories", {"countries": ids, "metrics": metrics(list)})
	if h == null:
		return {}
	var series := {}
	for i in h.states.size():
		var own := {}
		for k: String in h.series:
			if not h.series[k][i].has(null):
				own[k] = h.series[k][i]
		series[int(h.states[i])] = own
	return {"start": int(h.start), "series": series}

static func neighbours(p: PanelBase) -> Array:
	var d: Variant = await p.get_data("nations.borders")
	return [] if d == null else d.neighbours.map(func(n: Dictionary) -> int: return int(n.country)).filter(func(i: int) -> bool: return i != Game.me() and Game.alive(i))

static func largest() -> Array:
	var ids := states().filter(func(i: int) -> bool: return i != Game.me())
	ids.sort_custom(func(a: int, b: int) -> bool: return Game.defs.countries[a].gdp > Game.defs.countries[b].gdp)
	return ids

static func compared(step: float, under: int, over: int, all: int) -> String:
	var ahead := under >= over
	var key := ("rose_more" if ahead else "rose_less") if step > 0.0 else ("fell_less" if ahead else "fell_more")
	return Kit.t("shell.compared." + key, {"n": under if ahead else over, "all": all})
