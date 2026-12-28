class_name GroupsPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var s: Variant = await p.get_data("society.overview")
	if s == null:
		return
	var ink := Book.ink("society")
	var groups: Array = s.groups.duplicate()
	groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.approval) > float(b.approval))
	var least: Dictionary = groups.back()
	p.add(Poster.lead(I18n.percent(least.approval, 0), Kit.t("shell.groups.lead", {"who": least.name}), Trend.way("society/groups", 0.005), 1, "group_approval/" + str(least.kind)))
	var most: float = groups.map(func(g: Dictionary) -> float: return float(g.size)).max()
	var unit := Poster.unit(most, 20)
	p.add(Poster.note(Kit.t("shell.groups.unit", {"n": Poster.people(unit)})))
	for g in groups:
		p.add(_group(g, unit, ink))
	p.section(Kit.t("shell.groups.views"))
	p.add(Poster.note(Kit.t("shell.groups.views.about")))
	for i in 4:
		var axis: String = ["econ", "social", "auth", "foreign"][i]
		p.add(Cards.attach(Stands.of(s.groups.map(func(g: Dictionary) -> Dictionary: return {"sign": Emblems.of(Emblems.GROUPS, g.kind, "man"), "value": g.views[i], "tone": ink}), axis, float(s.stance[i])), "view." + axis))

static func _group(g: Dictionary, unit: float, ink: Color) -> Control:
	var kind := str(g.kind)
	var names := Kit.col(0)
	names.add_child(Kit.para(Poster.capital(str(g.name)), 15, Look.TEXT, Look.ui_medium))
	names.add_child(Kit.text(Poster.people(float(g.size)), 13, Look.TEXT_DIM))
	names.custom_minimum_size.x = Poster.LABEL
	names.size_flags_horizontal = Control.SIZE_FILL
	names.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	Cards.attach(names, "group." + kind)
	var many := float(g.size) / unit
	var yes := roundf(roundf(many) * float(g.approval))
	var name := Emblems.of(Emblems.GROUPS, kind, "man")
	var both := Kit.col(8)
	var heads := Count.of([[name, ink, yes], [name, Look.RULE, maxf(roundf(many), 1.0) - yes]], 32.0, 19.0)
	both.add_child(heads)
	var small := Kit.row([], 14)
	for x: Array in [["metric.mood", g.mood, Look.TEXT_DIM, "group_mood/"], ["ui.radicalism", g.radicalism, Look.fill(Look.RED), "group_radicalism/"]]:
		small.add_child(Kit.wide(Cards.attach(Kit.row([Kit.text(Kit.t(x[0]), 13, Look.TEXT_DIM), ScaleBar.of([[x[1], x[2]]], 1.0, [], 7.0, Callable(), 0), Kit.number(I18n.percent(x[1], 0), Look.TEXT_DIM, 13)], 8), x[3] + kind)))
	both.add_child(small)
	var value := Kit.fixed(Kit.number(I18n.percent(g.approval, 0), Look.TEXT, 18), Poster.LABEL * 0.45)
	value.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	Cards.attach(value, "group_approval/" + kind)
	Cards.attach(heads, "group_approval/" + kind)
	var r := Kit.row([names, Kit.wide(both), value], 12)
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_bottom", 8)
	pad.add_child(r)
	return pad
