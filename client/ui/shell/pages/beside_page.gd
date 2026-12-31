class_name BesidePage
extends RefCounted

const MOST := 11
static var _figure := "gdp_real"
static var _group := "neighbours"

static func ink() -> Color:
	return Book.ink("record")

static func fill(p: PanelBase) -> void:
	if p.args.get("figure") in Published.FIGURES:
		_figure = p.args.figure
	if p.args.get("group") in ["neighbours", "largest"]:
		_group = p.args.group
	p.args.erase("figure")
	p.args.erase("group")
	var bar := Kit.flow([_choice(p, Published.FIGURES.map(func(k: String) -> Array: return [k, _name(k)]), _figure, func(k: String) -> void: _figure = k), _choice(p, [["neighbours", Kit.t("shell.beside.neighbours")], ["largest", Kit.t("shell.beside.largest")]], _group, func(k: String) -> void: _group = k)], 10)
	p.add(bar)
	var ids: Array = await _states(p)
	if ids.is_empty():
		p.add(Poster.note(Kit.t("shell.beside.nobody")))
		return
	ids.push_front(Game.me())
	var got: Dictionary = await Published.read(p, Published.states(), [_figure])
	if got.is_empty():
		return
	var start: int = got.start
	var world := {}
	for id: int in got.series:
		world[id] = Published.values(got.series[id], _figure)
	var all: Array = []
	for id: int in ids:
		if world.has(id) and world[id].size() > 1:
			all.append({"id": id, "values": world[id]})
	if all.is_empty() or all[0].id != Game.me():
		p.add(Poster.note(Kit.t("ui.first_month.note")))
		return
	var ours: Array = all[0].values
	all = all.filter(func(x: Dictionary) -> bool: return x.values.size() == ours.size())
	var last := start + ours.size() - 1
	p.section(_name(_figure))
	p.add(Poster.note(Kit.t("shell.beside.about." + _figure if _figure in ["gdp_real", "growth", "inflation", "unemployment", "debt"] else "shell.beside.about.other", {"date": I18n.date(start)})))
	all.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.values.back() > b.values.back())
	if _figure != "gdp_real":
		p.add(_card(Slope.of(all.map(func(x: Dictionary) -> Dictionary: return {"name": Game.country_name(x.id), "from": x.values.front(), "to": x.values.back(), "main": x.id == Game.me(), "tone": Look.TEXT if x.id == Game.me() else Look.TEXT_DIM}), [Poster.capital(I18n.date(start)), Poster.capital(I18n.date(last))], _say), Game.me()))
		p.section(Kit.t("shell.ranking"))
	_ranking(p, all, world, start)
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
	if _figure in ["gdp_real", "gdp_head"]:
		return Cards.tell(c, "own.beside.%d" % id, {"name": "%s: %s" % [Game.country_name(id), _name(_figure)], "about": Kit.t("shell.beside.card" if _figure == "gdp_real" else "shell.beside.card.gdp_head"), "unit": "percent" if _figure == "gdp_real" else "money", "money": "USD", "value": {} if is_nan(v) else {"now": v}, "facts": []})
	return Cards.about(Cards.attach(c, Published.TOPICS.get(_figure, _figure)), "country:%d" % id)

static func _name(k: String) -> String:
	return Published.title(k)

static func _states(p: PanelBase) -> Array:
	return (await Published.neighbours(p) if _group == "neighbours" else Published.largest()).slice(0, MOST)

static func _say(v: float) -> String:
	return Published.say(_figure, v)

static func _ranking(p: PanelBase, all: Array, world: Dictionary, start: int) -> void:
	var long: int = all[0].values.size()
	var list: Array = world.values().filter(func(v: Array) -> bool: return v.size() == long)
	var places := {}
	for x: Dictionary in all:
		places[x.id] = []
	for m in long:
		var column := PackedFloat64Array(list.map(func(v: Array) -> float: return v[m]))
		column.sort()
		for x: Dictionary in all:
			places[x.id].append(column.size() - column.bsearch(x.values[m], false) + 1)
	var ours: Array = places[Game.me()]
	p.add(Cards.skip(Kit.para(Kit.t("shell.ranking.world_now" if _figure == "gdp_real" else "shell.ranking.world", {"now": ours.back(), "then": ours.front(), "all": list.size(), "date": I18n.date(start)}), 15)))
	var chart := Ranking.of(all.map(func(x: Dictionary) -> Dictionary: return {"name": Game.country_name(x.id), "values": x.values, "places": places[x.id], "main": x.id == Game.me()}), start, _say)
	chart.set_meta("called", _name(_figure) + ", " + Kit.t("shell.export.monthly"))
	p.add(chart)
	p.add(Poster.note(Kit.t("shell.ranking.about")))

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
		chart.set_meta("part", true)
		one.add_child(_card(chart, x.id))
		g.add_child(one)
	p.add(g)
