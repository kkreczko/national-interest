class_name GenerationsPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var g: Variant = await p.get_data("society.generations")
	if g == null or g.cohorts.is_empty():
		return
	var ink := Book.ink("society")
	var heavy: Dictionary = g.cohorts[0]
	for x in g.cohorts:
		if float(x.weight) > float(heavy.weight):
			heavy = x
	p.add(Poster.lead(I18n.percent(heavy.weight, 0), Kit.t("shell.generations.lead", {"a": int(heavy.born), "b": int(heavy.until)}), Trend.way("society/generations", 0.005), 0, "generation/%d" % int(heavy.born)))
	p.add(Poster.note(Kit.t("ui.society.generations.about")))
	p.section(Kit.t("shell.generations.lives"))
	p.add(Cards.skip(Lives.of(g.cohorts, ink, Game.date() / 12)))
	var kinds := {}
	for x in g.cohorts:
		for m in x.marks:
			kinds[str(m.kind)] = str(m.name)
	var legend := Kit.flow([], 16)
	for k: String in kinds:
		legend.add_child(Cards.attach(_short(Kit.row([Sign.of(Emblems.of(Emblems.MARKS, k, "paper"), 20, ink), Kit.text(kinds[k], 13, Look.TEXT_DIM)], 6)), "mark." + k))
	p.add(legend)
	p.add(Poster.note(Kit.t("shell.generations.lives.about") + " " + Kit.t("ui.society.estimated")))
	var most: float = g.cohorts.map(func(x: Dictionary) -> float: return float(x.size)).max()
	var unit := Poster.unit(most, 20)
	p.section(Kit.t("shell.generations.each"))
	p.add(Poster.note(Kit.t("shell.figure", {"n": Poster.people(unit)}) + " " + Kit.t("shell.generations.closest")))
	var swing := []
	var views := []
	for x in g.cohorts:
		swing.append_array([float(x.trust), float(x.protest)])
		views.append_array(x.views)
	var reach := Pull.most(swing)
	for x in g.cohorts:
		p.add(_cohort(x, unit, reach, ink))
	p.section(Kit.t("shell.generations.views"))
	p.add(Poster.note(Kit.t("shell.generations.views.about")))
	for i in 4:
		var axis: String = ["econ", "social", "auth", "foreign"][i]
		p.add(Cards.attach(Stands.of(g.cohorts.map(func(x: Dictionary) -> Dictionary: return {"words": str(int(x.born)), "value": x.views[i], "tone": ink}), axis, NAN, Pull.most(views)), "view." + axis))
	if not g.live.is_empty():
		p.section(Kit.t("ui.society.live_marks"))
		for l in g.live.slice(0, 10):
			p.add(Cards.attach(Kit.row([Sign.of(Emblems.of(Emblems.MARKS, l.kind, "paper"), 24, ink), Kit.wide(Kit.text("%d · %s" % [int(l.year), str(l.name)], 15)), Kit.wide(Poster.level(l.weight, ink))], 12), "mark." + str(l.kind)))

static func _short(c: Control) -> Control:
	c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	return c

static func _figure(age: float) -> String:
	return "child" if age < 15.0 else "student" if age < 25.0 else "pensioner" if age >= 65.0 else "man"

static func _cohort(x: Dictionary, unit: float, reach: float, ink: Color) -> Control:
	var c := Kit.col(8)
	var topic := "generation/%d" % int(x.born)
	c.add_child(Cards.attach(Kit.row([Kit.text("%d–%d" % [int(x.born), int(x.until)], 18, Look.TEXT, Look.hero), Kit.wide(Kit.text(Kit.t("ui.society.age", {"a": int(x.age[0]), "b": int(x.age[1])}), 15, Look.TEXT_DIM)), Kit.text(Poster.people(float(x.size)), 15, Look.TEXT, Look.ui_medium)], 12), topic))
	c.add_child(Cards.attach(Count.of([[_figure((float(x.age[0]) + float(x.age[1])) * 0.5), ink, float(x.size) / unit]], 32.0, 22.0), topic))
	var two := Kit.row([], 24)
	for k: Array in [["ui.society.cohort_trust", x.trust, 1, "generation_trust/%d"], ["ui.society.cohort_protest", x.protest, -1, "generation_protest/%d"]]:
		two.add_child(Kit.wide(Cards.attach(Kit.row([Kit.text(Kit.t(k[0]), 13, Look.TEXT_DIM), Kit.wide(Pull.of(float(k[1]), reach, k[2], NAN, null, 9.0)), Kit.number(Kit.signed(float(k[1])), Look.TEXT, 15)], 8), k[3] % int(x.born))))
	c.add_child(two)
	if not x.votes.is_empty():
		var parts: Array = x.votes.map(func(v: Dictionary) -> Array: return [v.share, Look.lift(Color(str(v.color)), Look.CARD)])
		c.add_child(Cards.attach(ScaleBar.of(parts, 1.0, [], 14.0, Callable(), 2), "generation_votes"))
		var names := Kit.flow([], 14)
		for v in x.votes:
			var d := Medallion._new(11.0)
			d._ground = Look.lift(Color(str(v.color)), Look.CARD)
			names.add_child(_short(Kit.row([d, Cards.attach(Kit.text(str(v.name), 13, Look.TEXT_DIM), str(v.party)), Kit.number(I18n.percent(v.share, 0), Look.TEXT, 13, "generation_votes")], 5)))
		c.add_child(names)
	if not x.marks.is_empty():
		var told := Kit.col(4)
		for m in x.marks:
			told.add_child(Cards.attach(Kit.row([Sign.of(Emblems.of(Emblems.MARKS, m.kind, "paper"), 16, ink if float(m.weight) >= 0.2 else Look.TEXT_DIM), Kit.wide(Kit.para("%d · %s" % [int(m.year), m.text if str(m.text) != "" else m.name], 13, Look.TEXT_DIM))], 8), "mark." + str(m.kind)))
		c.add_child(told)
	if not x.foes.is_empty():
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.foes") + ": " + ", ".join(x.foes.map(func(f: Dictionary) -> String: return "%s (%s)" % [f.name, Kit.signed(float(f.feeling))])), 13), "generation_foes"))
	return Kit.card(c)
