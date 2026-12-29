class_name BesidePage
extends RefCounted

const FIGURES := ["gdp_real", "growth", "inflation", "unemployment", "debt"]
const MOST := 11
static var _figure := "gdp_real"
static var _group := "neighbours"

static func ink() -> Color:
	return Book.ink("record")

static func fill(p: PanelBase) -> void:
	if p.args.get("figure") in FIGURES:
		_figure = p.args.figure
	if p.args.get("group") in ["neighbours", "largest"]:
		_group = p.args.group
	p.args.erase("figure")
	p.args.erase("group")
	var bar := Kit.flow([_choice(p, FIGURES.map(func(k: String) -> Array: return [k, _name(k)]), _figure, func(k: String) -> void: _figure = k), _choice(p, [["neighbours", Kit.t("shell.beside.neighbours")], ["largest", Kit.t("shell.beside.largest")]], _group, func(k: String) -> void: _group = k)], 10)
	p.add(bar)
	var ids: Array = await _states(p)
	if ids.is_empty():
		p.add(Poster.note(Kit.t("shell.beside.nobody")))
		return
	ids.push_front(Game.me())
	var all: Array = []
	var start := 0
	for id: int in ids:
		var h: Variant = await p.get_data("world.history", {"country": id, "metrics": [_figure, "gdp"]})
		if h == null:
			return
		start = int(h.start)
		var values := _values(h.series)
		if values.size() > 1:
			all.append({"id": id, "values": values})
	if all.is_empty() or all[0].id != Game.me():
		p.add(Poster.note(Kit.t("ui.first_month")))
		return
	var ours: Array = all[0].values
	all = all.filter(func(x: Dictionary) -> bool: return x.values.size() == ours.size())
	var last := start + ours.size() - 1
	p.section(_name(_figure))
	p.add(Poster.note(Kit.t("shell.beside.about." + _figure, {"date": I18n.date(start)})))
	all.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.values.back() > b.values.back())
	if _figure == "gdp_real":
		p.add(_bars(all))
	else:
		p.add(_card(Slope.of(all.map(func(x: Dictionary) -> Dictionary: return {"name": Game.country_name(x.id), "from": x.values.front(), "to": x.values.back(), "main": x.id == Game.me(), "tone": Look.TEXT if x.id == Game.me() else Look.TEXT_DIM}), [Poster.capital(I18n.date(start)), Poster.capital(I18n.date(last))], _say), Game.me()))
	p.section(Kit.t("shell.beside.course"))
	p.add(Poster.note(Kit.t("shell.beside.course_about", {"us": Game.country_name(Game.me())})))
	_grid(p, all, ours, start)

static func _choice(p: PanelBase, list: Array, now: String, pick: Callable) -> Control:
	var o := OptionButton.new()
	for x: Array in list:
		o.add_item(x[1])
		if x[0] == now:
			o.select(o.item_count - 1)
	o.item_selected.connect(func(i: int) -> void:
		pick.call(list[i][0])
		p.reload())
	return Cards.skip(o)

static func _card(c: Control, id: int, v := NAN) -> Control:
	if _figure == "gdp_real":
		return Cards.tell(c, "own.beside.%d" % id, {"name": "%s: %s" % [Game.country_name(id), _name(_figure)], "about": Kit.t("shell.beside.card"), "unit": "percent", "value": {} if is_nan(v) else {"now": v}, "facts": []})
	return Cards.about(Cards.attach(c, {"gdp_real": "gdp", "debt": "debt_gdp"}.get(_figure, _figure)), "country:%d" % id)

static func _name(k: String) -> String:
	return Poster.capital(Kit.t("metric." + k))

static func _states(p: PanelBase) -> Array:
	var ids: Array = []
	if _group == "neighbours":
		var d: Variant = await p.get_data("nations.borders")
		if d != null:
			ids = d.neighbours.map(func(n: Dictionary) -> int: return int(n.country))
	else:
		ids = range(Game.defs.countries.size())
		ids.sort_custom(func(a: int, b: int) -> bool: return Game.defs.countries[a].gdp > Game.defs.countries[b].gdp)
	return ids.filter(func(i: int) -> bool: return i != Game.me() and Game.alive(i)).slice(0, MOST)

static func _values(series: Dictionary) -> Array:
	var list: Array = series.get(_figure, [])
	var out: Array = []
	for i in list.size():
		match _figure:
			"gdp_real": out.append(float(list[i]) / maxf(float(list[0]), 1e-9) - 1.0)
			"debt": out.append(float(list[i]) / maxf(float(series.gdp[i]), 1e-9))
			_: out.append(float(list[i]))
	return out

static func _say(v: float) -> String:
	if _figure in ["gdp_real", "growth"]:
		return ("−" if v < -0.0005 else "+" if v >= 0.0005 else "") + I18n.percent(absf(v), 1)
	return I18n.percent(v, 0 if _figure == "debt" else 1)

static func _bars(all: Array) -> Control:
	var c := Kit.col(5)
	var most: float = all.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, absf(x.values.back())), 1e-6)
	for x: Dictionary in all:
		var us: bool = x.id == Game.me()
		var v := float(x.values.back())
		var name := Kit.text(Game.country_name(x.id), 15, Look.TEXT if us else Look.TEXT_DIM, Look.ui_bold if us else Look.ui)
		var n := Kit.number(_say(v), Look.TEXT if us else Look.TEXT_DIM, 16)
		n.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		c.add_child(_card(Kit.row([Kit.fixed(name, 170), Kit.wide(Pull.of(v, most, 0, NAN, Look.TEXT if us else ink().darkened(0.35))), Kit.fixed(n, 74)], 12), x.id, v))
	return c

static func _grid(p: PanelBase, all: Array, ours: Array, start: int) -> void:
	var low := INF
	var high := -INF
	for x: Dictionary in all:
		low = minf(low, x.values.min())
		high = maxf(high, x.values.max())
	var g := GridContainer.new()
	g.columns = 3
	g.add_theme_constant_override("h_separation", 22)
	g.add_theme_constant_override("v_separation", 16)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for x: Dictionary in all:
		if x.id == Game.me():
			continue
		var one := Kit.col(2)
		one.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		one.custom_minimum_size.x = 170
		one.add_child(_card(Kit.row([Panels.swatch(x.id, 18), Kit.para(Game.country_name(x.id), 14, Look.TEXT, Look.ui_medium), Kit.text(_say(x.values.back()), 15, Look.TEXT, Look.ui_bold)], 7), x.id, float(x.values.back())))
		var chart := Lines.of([{"values": ours, "tone": Look.TEXT_DIM.darkened(0.35), "mute": true, "name": Game.country_name(Game.me())}, {"values": x.values, "tone": Look.TEXT, "main": true, "mute": true, "name": Game.country_name(x.id)}], start, _say, _figure != "debt", 74.0)
		chart.within(low, high)
		one.add_child(_card(chart, x.id))
		g.add_child(one)
	p.add(g)
