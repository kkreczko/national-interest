extends PanelBase

func title() -> String:
	return Kit.t("panel.society")

func tabs() -> Array:
	return ["opinion", "groups", "population"]

func fill(t: String) -> void:
	match t:
		"opinion": await _opinion()
		"groups": await _groups()
		"population": await _population()

func _opinion() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("metric.mood"), I18n.percent(s.mood, 0), Look.score(s.mood * 2 - 1)),
		Kit.stat(Kit.t("metric.trust"), I18n.percent(s.trust, 0), Look.score(s.trust * 2 - 1)),
		Kit.stat(Kit.t("ui.cohesion"), I18n.percent(s.cohesion, 0)),
		Kit.stat(Kit.t("ui.strikes"), I18n.percent(s.strikes, 0), Look.score(-s.strikes)),
	], 28))
	section(Kit.t("ui.approval_why"))
	add(Kit.reasons(s.drivers))
	section(Kit.t("ui.issues"))
	for i in s.issues.slice(0, 8):
		add(Kit.meter(i.text, i.weight, Look.OCHRE))
	if not s.unrest.is_empty():
		section(Kit.t("ui.unrest"))
		for u in s.unrest:
			add(Kit.row([Kit.wide(Kit.entity("region:%d" % int(u.region), u.name)), Kit.bar(u.value, Look.CINNABAR), Panels.act("society.calm", {"region": int(u.region)}) if not Game.action_def("society.calm").is_empty() else Kit.fill()]))
	add(Kit.flow(_actions("society."), 6))
	add(Kit.flow([_layer("approval"), _layer("mood"), _layer("unrest"), _layer("radicalism")], 6))

func _actions(prefix: String) -> Array:
	return Game.defs.actions.filter(func(a: Dictionary) -> bool: return str(a.id).begins_with(prefix) and not a.editor).map(func(a: Dictionary) -> Button: return Panels.act(a.id))

func _layer(l: String) -> Button:
	return Kit.button(Kit.t("ui.on_map") + ": " + Kit.t("layer." + l), func() -> void: Game.show_layer(l))

func _groups() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.dim(Kit.t("ui.groups.about"), 15))
	for g in s.groups:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.text(g.name, 17, Look.CHALK, Look.ui_bold)), Kit.text(I18n.num(g.size / 1000.0, 1) + " " + Kit.t("unit.million") if g.size < 1e6 else I18n.num(g.size / 1e6, 1) + " " + Kit.t("unit.million"), 14, Look.CHALK_DIM)]))
		c.add_child(Kit.meter(Kit.t("metric.approval"), g.approval, Look.MOSS if g.approval >= 0.45 else Look.CINNABAR))
		c.add_child(Kit.meter(Kit.t("metric.mood"), g.mood))
		c.add_child(Kit.meter(Kit.t("ui.radicalism"), g.radicalism, Look.CINNABAR))
		c.add_child(Compass.of(g.views, s.stance))
		add(Kit.card(c))

func _population() -> void:
	var p: Variant = await get_data("society.population")
	if p == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("metric.population"), I18n.num(p.total / 1e6, 2) + " " + Kit.t("unit.million")),
		Kit.stat(Kit.t("ui.births"), I18n.num(p.births / 1e3, 0) + " " + Kit.t("unit.thousand")),
		Kit.stat(Kit.t("ui.deaths"), I18n.num(p.deaths / 1e3, 0) + " " + Kit.t("unit.thousand")),
	], 28))
	add(Kit.dim(Kit.t("ui.pyramid.legend")))
	var y := Pyramid.new()
	y.ages = p.ages
	add(y)
	add(Kit.meter(Kit.t("metric.education"), p.education))
	add(Kit.meter(Kit.t("metric.health"), p.health))
	section(Kit.t("ui.graduates"))
	for k in p.graduates:
		add(Kit.row([Kit.wide(Kit.text(Kit.t("graduates." + k))), Kit.number(I18n.num(p.graduates[k] / 1e3, 1) + " " + Kit.t("unit.thousand"))]))
