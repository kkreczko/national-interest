class_name ScenarioReport
extends RefCounted

const FIGURES := ["states", "population", "gdp", "wars", "democracies", "crowns", "nuclear", "warheads", "occupied"]

static func create(r: Dictionary) -> Control:
	var c := Kit.col(10)
	var good: bool = r.ok
	c.add_child(Kit.para(Kit.t("scenario.report.ok") if good else Kit.t("scenario.report.failed", {"n": int(r.failed)}), 18, Look.GREEN if good else Look.RED, Look.ui_medium))
	for x in r.problems:
		c.add_child(Kit.para("• " + I18n.error(str(x)), 15, Look.RED))
	_steps(c, r.steps, Draft.FIRST)
	for i in r.moments.size():
		var m: Dictionary = r.moments[i]
		if m.error != null:
			c.add_child(Kit.para("%s: %s" % [Kit.t("scenario.moment.n", {"n": i + 1}), I18n.error(str(m.error))], 15, Look.RED))
		_steps(c, m.steps, i)
	c.add_child(Kit.heading(Kit.t("scenario.first_day")))
	var rows: Array = []
	for k: String in FIGURES:
		var a := float(r.before[k])
		var b := float(r.after[k])
		if a == b and k in ["occupied", "crowns", "wars", "democracies", "warheads"]:
			continue
		rows.append([Kit.text(Kit.t("scenario.world." + k), 15), _figure(k, a), Kit.number(_figure(k, b), Look.TEXT if a == b else Look.BLUE)])
	c.add_child(Kit.table(["", Kit.t("scenario.before"), Kit.t("scenario.after_steps")], rows))
	if not r.states.is_empty():
		var faces: Array = []
		for x in r.states.slice(0, 8):
			faces.append([Kit.text(I18n.pick(x.name), 15), Kit.text(Kit.t("regime." + str(x.regime)), 14, Look.TEXT_DIM), Kit.text(I18n.pick(x.leader) if x.leader != null else "—", 14), I18n.money(x.gdp, "USD"), I18n.percent(x.approval, 0)])
		c.add_child(Kit.table([Kit.t("ui.country"), Kit.t("param.throne.regime") if I18n.has("param.throne.regime") else Kit.t("scenario.regime"), Kit.t("scenario.leader"), Kit.t("short.gdp"), Kit.t("short.approval")], faces, [1.3, 1.3, 1.3, 1.0, 0.8]))
	if not r.headlines.is_empty():
		c.add_child(Kit.heading(Kit.t("scenario.headlines")))
		for h in r.headlines:
			c.add_child(RichCard.create("• " + I18n.pick(h), 15))
	return c

static func _steps(c: VBoxContainer, list: Array, at: int) -> void:
	var steps: Array = Draft.steps(at)
	for x in list:
		if int(x.index) >= steps.size():
			continue
		var name := "%s %d. %s" % [Kit.t("scenario.moment.n", {"n": at + 1}) + "," if at >= 0 else Kit.t("scenario.step"), int(x.index) + 1, Draft.title(steps[int(x.index)]).left(70)]
		if x.error != null:
			c.add_child(Kit.para("%s — %s" % [name, I18n.error(str(x.error))], 15, Look.RED))
		for w in x.warnings:
			c.add_child(Kit.para("%s — %s" % [name, I18n.error(str(w))], 14, Look.AMBER))

static func _figure(k: String, v: float) -> String:
	match k:
		"population": return GodBar.people(v * 1000.0)
		"gdp": return I18n.money(v, "USD")
	return I18n.num(v, 0)
