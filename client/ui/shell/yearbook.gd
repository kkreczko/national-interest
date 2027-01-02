class_name Yearbook
extends RefCounted

const RELATIVE := ["gdp_real", "growth"]
const OWN := ["approval", "stability", "mood"]
const MOST := 3
const EVENTS := 7

static func years(start: int) -> Array:
	var out: Array = []
	var y := ceili(start / 12.0)
	while (y + 1) * 12 <= Game.date():
		out.push_front(y)
		y += 1
	return out

static func read(p: Node, year: int) -> Dictionary:
	var got := await Published.read(p, Published.states(), Published.FIGURES)
	var own: Variant = await p.get_data("world.history", {"metrics": OWN})
	if got.is_empty() or own == null or not got.series.has(Game.me()):
		return {}
	var from: int = year * 12 - int(got.start)
	if from < 0:
		return {}
	var out := {"year": year, "start": int(got.start), "moves": [], "places": [], "records": []}
	for k: String in Published.FIGURES:
		if p is PanelBase and not await p.breathe():
			return {}
		var ends := {}
		for id: int in got.series:
			if Published.months(got.series[id], k) > from + 12:
				ends[id] = [Published.at(got.series[id], k, from), Published.at(got.series[id], k, from + 12)]
		if not ends.has(Game.me()):
			continue
		var us: Array = ends[Game.me()]
		if k != "growth":
			var step: float = us[1] - us[0]
			var under := ends.values().filter(func(e: Array) -> bool: return e[1] - e[0] < step).size()
			var over := ends.values().filter(func(e: Array) -> bool: return e[1] - e[0] > step).size()
			out.moves.append({"figure": k, "from": us[0], "to": us[1], "under": under, "over": over, "all": ends.size() - 1})
		if not k in RELATIVE:
			out.places.append({"figure": k, "from": _place(ends, 0), "to": _place(ends, 1), "all": ends.size()})
		_record(out.records, k, Published.values(got.series[Game.me()], k), from, Published.say.bind(k))
	for k: String in OWN:
		_record(out.records, k, own.series.get(k, []), from, func(v: float) -> String: return I18n.percent(v, 0))
	out.moves = out.moves.filter(func(m: Dictionary) -> bool: return m.under != m.over and _said(m, m.from) != _said(m, m.to))
	out.moves.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absi(a.under - a.over) * b.all > absi(b.under - b.over) * a.all)
	out.places = out.places.filter(func(m: Dictionary) -> bool: return m.from != m.to)
	out.places.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absi(a.from - a.to) > absi(b.from - b.to))
	return out

static func _place(ends: Dictionary, i: int) -> int:
	var us: float = ends[Game.me()][i]
	return ends.values().filter(func(e: Array) -> bool: return e[i] > us).size() + 1

static func _record(out: Array, k: String, v: Array, from: int, say: Callable) -> void:
	if from < 1 or v.size() <= from + 12 or k == "gdp_real":
		return
	var old: Array = v.slice(0, from + 1)
	var new: Array = v.slice(from + 1, from + 13)
	for up: bool in [true, false]:
		var best: float = new.max() if up else new.min()
		if best > old.max() if up else best < old.min():
			out.append({"figure": k, "up": up, "value": say.call(best) if k in OWN else Published.say(k, best), "month": from + 1 + new.find(best)})

static func title(k: String) -> String:
	return Poster.capital(Kit.t("metric." + k)) if k in OWN else Published.title(k)

static func told(m: Dictionary) -> String:
	return Published.compared(m.to - m.from, m.under, m.over, m.all)

static func quote(d: Dictionary) -> String:
	var words: Array = d.moves.slice(0, 2).map(func(m: Dictionary) -> String: return "%s: %s. %s" % [title(m.figure), change(m), Poster.capital(told(m))])
	if not d.records.is_empty():
		var r: Dictionary = d.records[0]
		words.append(record(r, d))
	return " ".join(words)

static func change(m: Dictionary) -> String:
	return Published.say(m.figure, m.to) if m.figure == "gdp_real" and is_zero_approx(m.from) else Kit.t("shell.yearbook.change", {"from": _said(m, m.from), "to": _said(m, m.to)})

static func _said(m: Dictionary, v: float) -> String:
	return I18n.percent(v, 2 if absf(m.to - m.from) < 0.001 else 1) if m.figure in Published.WHOLE else Published.say(m.figure, v)

static func record(r: Dictionary, d: Dictionary) -> String:
	return Kit.t("shell.yearbook.highest" if r.up else "shell.yearbook.lowest", {"name": title(r.figure), "value": r.value, "month": I18n.date(d.start + r.month), "since": I18n.date(d.start)})
