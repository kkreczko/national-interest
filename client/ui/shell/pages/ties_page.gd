class_name TiesPage
extends RefCounted

const SAME := ["gdp_real", "growth"]
const NAMED := 14
const FOUND := 6
const LEAST := 8
static var _across := "gdp_head"
static var _up := "health"

static func fill(p: PanelBase) -> void:
	if p.args.get("across") in Published.FIGURES:
		_across = p.args.across
	if p.args.get("up") in Published.FIGURES:
		_up = p.args.up
	p.args.erase("across")
	p.args.erase("up")
	p.add(Kit.flow([_choice(p, true), _choice(p, false)], 10))
	var got: Dictionary = await Published.read(p, Published.states(), Published.FIGURES)
	if got.is_empty():
		return
	var near: Array = await Published.neighbours(p)
	if not got.series.has(Game.me()):
		p.add(Poster.note(Kit.t("ui.first_month.note")))
		return
	var now := _now(got.series)
	if now.ids.size() < LEAST:
		p.add(Poster.note(Kit.t("shell.ties.few")))
		return
	_plot(p, now, near)
	await _found(p, now)

static func _choice(p: PanelBase, across: bool) -> Control:
	var o := OptionButton.new()
	for k: String in Published.FIGURES:
		o.add_item(Published.title(k))
	o.select(Published.FIGURES.find(_across if across else _up))
	o.item_selected.connect(func(i: int) -> void:
		var was := _across if across else _up
		if across:
			_across = Published.FIGURES[i]
			_up = was if _up == _across else _up
		else:
			_up = Published.FIGURES[i]
			_across = was if _across == _up else _across
		p.reload())
	return Cards.skip(Kit.row([Kit.text(Kit.t("shell.ties.across" if across else "shell.ties.up"), 14, Look.TEXT_DIM), o], 8))

static func _now(series: Dictionary) -> Dictionary:
	var out := {"ids": []}
	var long: int = series[Game.me()].gdp_real.size()
	for k: String in Published.FIGURES:
		out[k] = PackedFloat64Array()
	for id: int in series:
		var row := {}
		for k: String in Published.FIGURES:
			if Published.months(series[id], k) == long:
				row[k] = Published.at(series[id], k, long - 1)
		if row.size() == Published.FIGURES.size():
			out.ids.append(id)
			for k: String in row:
				out[k].append(row[k])
	return out

static func _plot(p: PanelBase, now: Dictionary, near: Array) -> void:
	var x: PackedFloat64Array = now[_across]
	var y: PackedFloat64Array = now[_up]
	var great: Array = Published.largest().slice(0, NAMED)
	var dots: Array = []
	for i in now.ids.size():
		var id: int = now.ids[i]
		var rank := 0 if id == Game.me() else 1 if id in near else 2
		dots.append({"id": id, "name": Game.country_name(id), "x": x[i], "y": y[i], "rank": rank, "named": rank < 2 or id in great, "weight": float(Game.defs.countries[id].gdp)})
	var share := Tie.share(x, y)
	var by_chance := Tie.chance(x.size())
	var seen := absf(share - 0.5) > by_chance
	var up := share >= 0.5
	var pairs := roundi((share if up else 1.0 - share) * 100.0)
	p.add(Cards.skip(Poster.lead(Kit.t("shell.ties.of", {"n": pairs}), Kit.t("shell.ties.together" if up else "shell.ties.apart", {"a": Published.title(_across), "b": Published.title(_up)}))))
	p.add(Cards.skip(Kit.para(Kit.t("shell.ties.seen" if seen else "shell.ties.unseen", {"low": roundi((0.5 - by_chance) * 100.0), "high": roundi((0.5 + by_chance) * 100.0)}), 15, Look.TEXT if seen else Look.TEXT_DIM)))
	var chart := Scatter.of(dots, [Published.title(_across), Published.title(_up)], [_say(_across), _say(_up)], Tie.fit(x, y))
	chart.set_meta("called", Kit.t("shell.ties.pair", {"a": Published.title(_across), "b": Published.plain(_up)}))
	p.add(Cards.skip(chart))
	var words := [Kit.t("shell.ties.reading", {"n": now.ids.size()})]
	var out := chart.beyond()
	if not out.is_empty():
		words.append(Kit.t("shell.ties.beyond", {"list": ", ".join(out.map(func(d: Dictionary) -> String: return "%s (%s; %s)" % [d.name, _say(_across).call(d.x), _say(_up).call(d.y)]))}))
	p.add(Poster.note(" ".join(words)))
	p.add(Cards.skip(Kit.para(Kit.t("shell.ties.cause"), 15)))
	p.section(Kit.t("shell.trial"))
	p.add(Trial.of(_across, _up))

static func _say(k: String) -> Callable:
	return func(v: float) -> String: return Published.say(k, v)

static func _found(p: PanelBase, now: Dictionary) -> void:
	var serial: int = p._serial
	var list: Array = []
	for i in Published.FIGURES.size():
		for j in i:
			var a: String = Published.FIGURES[j]
			var b: String = Published.FIGURES[i]
			if a in SAME and b in SAME:
				continue
			list.append([a, b, Tie.share(now[a], now[b])])
		await Engine.get_main_loop().process_frame
		if not p.is_inside_tree() or serial != p._serial:
			return
	var least := Tie.chance(now.ids.size())
	list = list.filter(func(x: Array) -> bool: return absf(x[2] - 0.5) > least)
	list.sort_custom(func(m: Array, n: Array) -> bool: return absf(m[2] - 0.5) > absf(n[2] - 0.5))
	p.section(Kit.t("shell.ties.found"))
	p.add(Poster.note(Kit.t("shell.ties.found_about", {"n": Published.FIGURES.size() * (Published.FIGURES.size() - 1) / 2 - 1})))
	for x: Array in list.slice(0, FOUND):
		var up: bool = x[2] >= 0.5
		var open := Kit.button(Kit.t("shell.ties.show"), func() -> void:
			_across = x[0]
			_up = x[1]
			p.reload())
		var name := Kit.para(Kit.t("shell.ties.pair" if up else "shell.ties.pair_apart", {"a": Published.title(x[0]), "b": Published.plain(x[1])}), 15)
		p.add(Cards.skip(Kit.row([Kit.wide(name), Kit.fixed(Pull.of(x[2] - 0.5, 0.5, 0, NAN, Look.TEXT), 150), Kit.fixed(Kit.number(Kit.t("shell.ties.of", {"n": roundi((x[2] if up else 1.0 - x[2]) * 100.0)}), Look.TEXT, 16), 90), open], 12)))
