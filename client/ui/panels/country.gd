extends PanelBase

func title() -> String:
	return Game.country_name(_id())

func _id() -> int:
	return int(args.get("country", Game.me()))

func tabs() -> Array:
	var t := ["overview", "diplomacy", "events_here"]
	if Game.sees(_id()):
		t.append("ai")
	return t

func fill(t: String) -> void:
	match t:
		"overview": await _overview()
		"diplomacy": _diplomacy()
		"events_here": await _events()
		"ai": await _ai()

func _overview() -> void:
	if not Game.alive(_id()):
		add(Kit.para(Kit.t("land.gone"), 16, Look.AMBER))
		return
	var c: Variant = await get_data("world.country", {"country": _id()})
	if c == null:
		return
	var m: Dictionary = c.macro
	var fx: float = maxf(m.fx, 1e-9)
	add(Kit.row([Panels.swatch(_id(), 44), Kit.dim(", ".join(c.blocs), 14)]))
	if c.politics.leader_name != null:
		add(Kit.row([Kit.text(Kit.t("ui.leader"), 15, Look.TEXT_DIM), Kit.entity("person:%d" % int(c.politics.leader), c.politics.leader_name)]))
	add(Cards.about(Kit.flow([
		Kit.stat(Kit.t("metric.gdp"), I18n.money(m.gdp / fx, "USD"), Look.TEXT, "", "gdp"),
		Kit.stat(Kit.t("metric.population"), I18n.num(c.population / 1e3, 1) + " " + Kit.t("unit.million")),
		Kit.stat(Kit.t("metric.growth"), Kit.signed(m.growth) + "%", Look.score(m.growth * 20), "", "growth"),
		Kit.stat(Kit.t("metric.inflation"), I18n.percent(m.inflation), Look.score(-(m.inflation - 0.03) * 12), "", "inflation"),
		Kit.stat(Kit.t("metric.unemployment"), I18n.percent(m.unemployment), Look.TEXT, "", "unemployment"),
		Kit.stat(Kit.t("metric.debt"), I18n.percent(m.debt / maxf(m.gdp, 1e-9), 0), Look.TEXT, "", "debt_gdp"),
		_guess(c.politics, "approval"),
		_guess(c.politics, "stability"),
	], 26), "country:%d" % _id()))
	if c.has("relation"):
		add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.relation"))), Kit.signed_bar(c.relation / 100.0, 160), Kit.number(Kit.signed(c.relation, false), Look.score(c.relation / 60.0))]))
		add(Kit.meter(Kit.t("ui.intel_level"), c.intel if c.intel != null else 0.0))
		var e: Variant = await get_data("people.estimate", {"country": _id()})
		if e == null:
			return
		if not e.is_empty():
			section(Kit.t("ui.estimates"))
			for k in e:
				if k == "gdp":
					continue
				var x: Dictionary = e[k]
				var f := func(v: float) -> String: return I18n.num(v, 0) if k in ["nukes", "military", "gdp"] else I18n.percent(v, 0)
				add(Cards.attach(Kit.row([Kit.wide(Kit.text(x.name)), Kit.number("%s (%s–%s)" % [f.call(x.value), f.call(x.low), f.call(x.high)]), Kit.bar(x.confidence, Look.AMBER, 8, 50)]), k if k in ["coup_risk", "approval", "stability", "legitimacy"] else "", "country:%d" % _id()))
	add(Kit.flow([
		Kit.button(Kit.t("panel.people"), func() -> void: Game.open_panel.emit("people", {"country": _id()})),
		Kit.button(Kit.t("panel.minds"), func() -> void: Game.open_panel.emit("minds", {"country": _id()})),
		Kit.button(Kit.t("ui.take_control"), func() -> void: Game.set_focus(_id())) if Game.mode() != "play" else Kit.fill(),
	], 6))

func _diplomacy() -> void:
	if _id() == Game.me():
		add(Kit.dim(Kit.t("ui.own_country"), 15))
		return
	add(Kit.dim(Kit.t("ui.diplomacy.about", {"country": Game.country_name(_id())}), 15))
	for d in Game.defs.actions:
		if d.editor or not (str(d.id).begins_with("nations.") or d.id in ["people.cyberattack", "people.disinformation", "people.support_coup", "people.focus"]):
			continue
		var key := ""
		for p in d.params:
			if p.type == "country" and p.id in ["country", "to", "target"]:
				key = p.id
		if key == "":
			continue
		var about := Kit.col(0)
		about.add_child(Kit.text(Game.action_text(d.id)))
		about.add_child(Kit.dim(Game.action_text(d.id, true), 13))
		add(Kit.row([about, Panels.act(d.id, {key: _id()}, Kit.t("ui.prepare"))]))

func _events() -> void:
	var list: Variant = await get_data("world.events", {"country": _id(), "since": Game.date() - 60, "min": 20})
	if list == null:
		return
	list.reverse()
	for e in list.slice(0, 60):
		add(Kit.dim(I18n.date(int(e.date)), 13))
		add(preload("res://ui/panels/chronicle.gd").event_row(e))

func _ai() -> void:
	var a: Variant = await get_data("nations.ai", {"country": _id()})
	if a == null:
		return
	add(Kit.para(a.plan, 18, Look.TEXT, Look.serif_bold))
	for g in a.goals:
		add(Kit.meter(g.text, g.value, Look.AMBER))
	var o: Variant = await get_data("ai.options", {"country": _id()})
	if o == null:
		return
	section(Kit.t("ui.ai.options"))
	for x in o.slice(0, 20):
		var total := 0.0
		for v in x.value.values():
			total += v
		add(Kit.row([Kit.para(x.text, 15), Kit.number(Kit.signed(total, false), Look.score(total))]))
	section(Kit.t("ui.ai.log"))
	var log_list: Array = a.log.duplicate()
	log_list.reverse()
	for x in log_list.slice(0, 40):
		add(Kit.row([Kit.text(I18n.date(int(x[0])), 13, Look.TEXT_DIM), Kit.para(str(x[1]), 15)]))

func _guess(p: Dictionary, k: String) -> Control:
	if p.get(k) == null:
		return Kit.stat(Kit.t("metric." + k), "?", Look.TEXT_DIM, "", k)
	return Kit.stat(Kit.t("metric." + k), ("≈ " if p.get("estimated", false) else "") + I18n.percent(p[k], 0), Look.score(float(p[k]) * 2 - 1), "", k)
