class_name PlacePage
extends RefCounted

const Land := preload("res://ui/panels/land.gd")
const COUNTS := ["nukes", "military"]
const CARDS := ["coup_risk", "approval", "stability", "legitimacy"]

const HIDDEN := ["people.cyberattack", "people.implant", "people.source", "people.rouse", "people.disinformation", "people.support_coup", "people.focus"]
const SOME := ["nations.treaty", "nations.contract", "nations.aid", "nations.talks", "nations.diplomatic_ties", "nations.demand", "nations.sanction", "nations.war"]

static func ink() -> Color:
	return Book.ink("world")

static func _people(thousands: float) -> String:
	return I18n.num(thousands / 1e3, 1) + " " + Kit.t("unit.million")

static func country(p: PanelBase) -> void:
	var id: int = p._id()
	if not Game.alive(id):
		p.add(Poster.note(Kit.t("land.gone")))
		return
	var c: Variant = await p.get_data("world.country", {"country": id})
	if c == null:
		return
	var foreign: bool = id != Game.me() and Game.me() >= 0
	var we: Variant = await p.get_data("world.country", {"country": Game.me()}) if foreign else null
	if foreign and we == null:
		return
	var head := Kit.col(0)
	if c.politics.leader_name != null:
		head.add_child(Kit.row([Cards.skip(Kit.text(Poster.capital(Kit.t("ui.leader")), 14, Look.TEXT_DIM)), Kit.entity("person:%d" % int(c.politics.leader), c.politics.leader_name, 17)], 8))
	head.add_child(Cards.skip(Kit.para(I18n.blocs(c.blocs), 14, Look.TEXT_DIM)))
	p.add(Kit.row([Panels.swatch(id, 56), Kit.wide(head)], 16))
	if c.has("relation"):
		p.add(Poster.line(Poster.capital(Kit.t("ui.relation")), Pull.of(float(c.relation), 100.0), Kit.signed(c.relation, false)))
		p.add(Poster.share(Poster.capital(Kit.t("ui.intel_level")), c.intel if c.intel != null else 0.0, ink()))
	if foreign:
		p.section(Kit.t("shell.place.beside"))
		p.add(Poster.note(Kit.t("shell.place.beside_about", {"them": Game.country_name(id), "us": Game.country_name(Game.me())})))
	else:
		p.section(Kit.t("shell.place.figures"))
	_beside(p, id, c, we)
	if c.has("relation"):
		await _estimates(p, id)
	await NightPage.of_state(p, id)
	if id != Game.me():
		p.offer(toward(id, SOME))
	p.offer([
		Cards.skip(Kit.button(Kit.t("panel.people"), func() -> void: Game.open_panel.emit("people", {"country": id}))),
		Cards.skip(Kit.button(Kit.t("panel.minds"), func() -> void: Game.open_panel.emit("minds", {"country": id}))),
	] + ([Cards.skip(Kit.button(Kit.t("ui.take_control"), func() -> void: Game.set_focus(id)))] if Game.mode() != "play" else []), Kit.t("shell.place.look"))

static func _macro(c: Dictionary, k: String) -> Variant:
	var m: Dictionary = c.macro
	match k:
		"gdp": return m.gdp / maxf(m.fx, 1e-9)
		"population": return c.population
		"debt_gdp": return m.debt / maxf(m.gdp, 1e-9)
		"approval", "stability": return c.politics.get(k)
	return m[k]

static func _say(k: String, v: Variant) -> String:
	if v == null:
		return "?"
	match k:
		"gdp": return I18n.money(v, "USD")
		"population": return _people(v)
		"growth": return Kit.signed(v) + "%"
		"debt_gdp", "approval", "stability": return I18n.percent(v, 0)
	return I18n.percent(v)

static func _beside(p: PanelBase, id: int, c: Dictionary, we: Variant) -> void:
	for k: String in ["gdp", "population", "growth", "inflation", "unemployment", "debt_gdp", "approval", "stability"]:
		var sides: Array = [[_macro(c, k), id, ink(), c]]
		if we != null:
			sides.append([_macro(we, k), Game.me(), Look.TEXT_DIM, we])
		var most: float = sides.reduce(func(n: float, s: Array) -> float: return maxf(n, absf(float(s[0])) if s[0] != null else 0.0), 1.0 if k in ["approval", "stability"] else 1e-9)
		var both := Kit.col(1)
		for s: Array in sides:
			var n := Kit.number(("≈ " if k in ["approval", "stability"] and s[0] != null and s[3].politics.get("estimated", false) else "") + _say(k, s[0]), Look.TEXT if s[1] == id else Look.TEXT_DIM, 16)
			n.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			var v := float(s[0]) if s[0] != null else 0.0
			var line := Kit.row([Kit.wide(ScaleBar.of([[v, s[2]]], most, [], 10.0) if k != "growth" else Pull.of(v, most, 0, NAN, s[2], 10.0)), Kit.fixed(n, 112)], 12)
			both.add_child(Cards.about(Cards.attach(line, k), "country:%d" % s[1]) if k != "population" else Cards.skip(line))
		var name := "debt" if k == "debt_gdp" else k
		p.add(Poster.line(Poster.capital(Kit.t("metric." + name)), both))

static func _estimates(p: PanelBase, id: int) -> void:
	var e: Variant = await p.get_data("people.estimate", {"country": id})
	if e == null or e.is_empty():
		return
	p.section(Kit.t("ui.estimates"))
	p.add(Poster.note(Kit.t("shell.place.range")))
	for k: String in e:
		if k == "gdp":
			continue
		var x: Dictionary = e[k]
		var whole: bool = k in COUNTS
		var f := func(v: float) -> String: return I18n.num(v, 0) if whole else I18n.percent(v, 0)
		var bar := Between.of(x.low, x.high, x.value, maxf(float(x.high) * 1.15, 1.0) if whole else 1.0, ink())
		var line := Poster.line(Poster.capital(str(x.name)), bar, "%s (%s–%s)" % [f.call(x.value), f.call(x.low), f.call(x.high)], "", Look.TEXT, 148.0)
		p.add(Cards.attach(line, k if k in CARDS else "", "country:%d" % id))

static func deeds(p: PanelBase) -> void:
	var id: int = p._id()
	if id == Game.me():
		p.add(Poster.note(Kit.t("ui.own_country")))
		return
	p.add(Poster.note(Kit.t("ui.diplomacy.about", {"country": Game.country_name(id)})))
	if Game.mode() != "play":
		p.offer(toward(id))
	var t: Variant = await p.get_data("nations.relations")
	if t == null:
		return
	for x: Dictionary in t:
		if int(x.country) == id:
			p.add(Cards.attach(Poster.line(Kit.t("ui.relation"), Pull.of(float(x.score), 100.0), Kit.signed(float(x.score), false)), "relation_with/%d" % id))
			p.add(Cards.attach(Poster.line(Kit.t("ui.trade_share"), ScaleBar.of([[float(x.trade), ink()]], 1.0, [], 14.0), I18n.percent(x.trade)), "trade_share/%d" % id))
			if x.threat != null:
				p.add(Cards.attach(Poster.line(Kit.t("ui.threat"), ScaleBar.of([[float(x.threat), Look.fill(Look.RED) if x.threat > 0.3 else Look.TEXT]], 1.0, [], 14.0), I18n.percent(x.threat, 0)), "threat_from/%d" % id))

static func toward(id: int, only: Array = []) -> Array:
	if not Game.can_act():
		return []
	var out: Array = []
	for d in Game.defs.actions:
		if d.editor or not (str(d.id).begins_with("nations.") or d.id in HIDDEN) or not only.is_empty() and not d.id in only:
			continue
		out.append(Deed.toward(d.id, "country", id))
	return out

static func events(p: PanelBase) -> void:
	var list: Variant = await p.get_data("world.events", {"country": p._id(), "since": Game.date() - 60, "min": 20, "joined": true})
	if list == null:
		return
	if list.is_empty():
		p.add(Poster.note(Kit.t("shell.record.quiet")))
	await RecordPage.told(p, list, 60)

static func plans(p: PanelBase) -> void:
	var a: Variant = await p.get_data("nations.ai", {"country": p._id()})
	if a == null:
		return
	p.add(Cards.skip(Kit.para(str(a.plan), 21, Look.TEXT, Look.condensed_bold)))
	p.section(Kit.t("shell.place.goals"))
	var goals: Array = a.goals.duplicate()
	goals.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return x.value > y.value)
	var weight := {}
	var called := {}
	for g in goals:
		weight[g.key] = float(g.value)
		called[g.key] = Poster.capital(str(g.text))
		p.add(Cards.tell(Poster.share(called[g.key], g.value, ink()), "own.goal." + str(g.key), {"name": called[g.key], "about": Kit.t("shell.place.goal_about"), "unit": "percent0", "value": {"now": g.value}, "facts": []}))
	var o: Variant = await p.get_data("ai.options", {"country": p._id()})
	if o == null:
		return
	await _moves(p, o, weight, called)
	p.section(Kit.t("shell.place.log"))
	var log_list: Array = a.log.duplicate()
	log_list.reverse()
	if log_list.is_empty():
		p.add(Poster.note(Kit.t("shell.place.log_none")))
	var month := ""
	for x in log_list.slice(0, 40):
		var now := Poster.capital(I18n.date(int(x[0])))
		p.add(Cards.skip(Kit.row([Kit.fixed(Kit.text(now if now != month else "", 14, Look.TEXT_DIM), 138), Kit.para(str(x[1]), 15)], 12)))
		month = now

static func _moves(p: PanelBase, options: Array, weight: Dictionary, called: Dictionary) -> void:
	var list: Array = options.map(func(x: Dictionary) -> Dictionary:
		var facts: Array = []
		var sum := 0.0
		for g: String in x.value:
			var part: float = float(x.value[g]) * float(weight.get(g, 0.4))
			sum += part
			facts.append({"name": called.get(g, g), "value": part, "unit": "number2"})
		facts.sort_custom(func(m: Dictionary, n: Dictionary) -> bool: return m.value > n.value)
		return {"text": x.text, "sum": sum, "facts": facts})
	list = list.filter(func(x: Dictionary) -> bool: return x.sum > 0.0)
	if list.is_empty():
		return
	list.sort_custom(func(m: Dictionary, n: Dictionary) -> bool: return m.sum > n.sum)
	p.section(Kit.t("shell.place.moves"))
	p.add(Poster.note(Kit.t("shell.place.moves_about")))
	var i := 0
	for x: Dictionary in list.slice(0, 15):
		var row := Kit.row([Kit.wide(Kit.para(str(x.text), 15)), Kit.fixed(ScaleBar.of([[x.sum, ink()]], list[0].sum, [], 12.0), 150)], 16)
		p.add(Cards.tell(row, "own.move.%d" % i, {"name": x.text, "about": Kit.t("shell.place.move_about"), "unit": "number2", "value": {"now": x.sum}, "facts": x.facts}))
		i += 1

static func region(p: PanelBase) -> void:
	var id: int = p._id()
	var r: Variant = await p.get_data("world.region", {"region": id})
	if r == null:
		return
	var owner := int(r.country)
	p.add(ForeignPage._who(owner, 17))
	if r.occupied_by != null:
		p.add(Kit.row([Cards.skip(Kit.text(Kit.t("ui.occupied"), 15, Look.RED)), ForeignPage._who(int(r.occupied_by), 15)], 10))
	elif r.part != null:
		p.add(Kit.row([Cards.skip(Kit.text(Kit.t("ui.part_held"), 15, Look.RED)), ForeignPage._who(int(r.part.by), 15), Cards.skip(Kit.text(I18n.percent(r.part.share, 0), 15, Look.RED, Look.ui_bold))], 10))
		p.add(Poster.note(Kit.t("shell.place.part_war") if r.part.since == null else Kit.t("shell.place.part_peace", {"date": I18n.date(r.part.since)})))
	p.add(Cards.skip(Poster.facts([_fact(I18n.num(r.population / 1e3, 2) + " " + Kit.t("unit.million"), Kit.t("metric.population")), _fact(I18n.money(r.gdp_usd, "USD"), Kit.t("metric.gdp"))], 3)))
	for k: String in ["transport", "power", "digital", "housing"]:
		p.add(Cards.skip(Poster.share(Poster.capital(Kit.t("layer." + k)), clampf(r[k], 0.0, 1.0), ink())))
	for k: Array in [["unrest", 0.02], ["damage", 0.01]]:
		if r[k[0]] > k[1]:
			p.add(Cards.skip(Poster.share(Poster.capital(Kit.t("layer." + k[0])), clampf(r[k[0]], 0.0, 1.0), Look.fill(Look.RED))))
	await Land.region(p, id)
	await _weather(p, id)
	p.section(Kit.t("tab.groups"))
	p.add(Poster.note(Kit.t("shell.place.groups")))
	var groups: Array = r.groups.filter(func(g: Dictionary) -> bool: return g.size > 0)
	groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.approval > b.approval)
	for g in groups:
		var line := Poster.share(Poster.capital(Kit.t("group." + g.kind)), g.approval, ink() if g.approval > 0.45 else Look.fill(Look.RED))
		line.tooltip_text = "%s %s" % [Kit.t("ui.radicalism"), I18n.percent(g.radicalism, 0)]
		p.add(Cards.skip(line))
	if Game.can_act():
		await _acts(p, id, owner)

static func _fact(value: String, name: String) -> Control:
	return Poster.fact(value, Poster.capital(name), "")

static func _weather(p: PanelBase, id: int) -> void:
	var w: Variant = await p.get_data("climate.region", {"region": "region:%d" % id})
	if w == null:
		return
	p.section(Kit.t("ui.climate.weather"))
	p.add(Cards.skip(Poster.facts([
		_fact("%s °C" % I18n.num(w.weather.temp, 1), Kit.t("shell.place.temp", {"n": I18n.num(w.weather.temp_norm, 1)})),
		_fact("%s mm" % I18n.num(w.weather.rain_mm), Kit.t("shell.place.rain", {"n": I18n.num(w.weather.rain_norm_mm)})),
		_fact(I18n.percent(w.effects.crops, 0), Kit.t("climate.layer.crops")),
	], 3)))
	p.add(Cards.skip(Poster.share(Poster.capital(Kit.t("climate.layer.drought")), clampf(w.weather.drought, 0.0, 1.0), Look.fill(Look.RED))))
	var risks: Array = w.hazards.filter(func(h: Dictionary) -> bool: return h.value > 0.15)
	if risks.is_empty():
		return
	risks.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.value > b.value)
	p.add(Cards.skip(Kit.text(Kit.t("shell.place.risks"), 15, Look.TEXT, Look.ui_bold)))
	for h in risks:
		p.add(Cards.skip(Poster.share(Poster.capital(str(h.name)), h.value, Look.TEXT_DIM)))

static func _acts(p: PanelBase, id: int, owner: int) -> void:
	var army: Variant = await p.get_data("nations.military", {"country": Game.me()})
	var armed: bool = army != null and int(army.get("nukes", 0)) > 0
	var list: Array = []
	for d in Game.defs.actions:
		if d.editor or d.id in Land.ALL or d.id == "nations.nuclear_strike" and (owner == Game.me() or not armed):
			continue
		for q in d.params:
			if q.type == "region" and not q.optional and (str(d.id).begins_with("economy") or str(d.id).begins_with("society")) == (owner == Game.me()):
				list.append(Panels.act(d.id, {q.id: id}))
	if list.is_empty():
		return
	if Game.mode() != "play":
		p.offer(list)
