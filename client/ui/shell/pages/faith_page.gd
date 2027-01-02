class_name FaithPage
extends RefCounted

const PART := 0.02

static func fill(p: PanelBase) -> void:
	var f: Variant = await p.get_data("society.faith")
	if f == null:
		return
	var ink := Book.ink("society")
	p.add(Poster.lead(I18n.percent(f.practice, 0), Kit.t("shell.faith.lead"), Trend.way("society/faith", 0.005), 0, "religious_practice"))
	p.section(Poster.capital(Kit.t("ui.society.faiths")), "faith_mix")
	var faiths: Array = f.faiths.duplicate()
	faiths.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.share) > float(b.share))
	for x in faiths:
		p.add(Poster.marked(Emblems.of(Emblems.FAITHS, x.id, "candle"), Poster.line(Poster.capital(str(x.name)), Count.of([["man", ink if bool(x.main) else Look.TEXT_DIM, float(x.share) / PART]], 28.0, 17.0), I18n.percent(x.share, 1), "faith." + str(x.id)), 24.0, ink if bool(x.main) else Look.TEXT))
	p.add(Poster.note(Kit.t("shell.faith.unit", {"n": I18n.percent(PART, 0)}) + (" " + Kit.t("ui.society.estimated") if bool(f.estimated) else "")))
	p.section(Kit.t("shell.faith.state"), "policy.religion_state")
	p.add(Poster.share(Poster.capital(Kit.t("ui.society.role")), f.role, ink, "policy.religion_state"))
	var reach := Pull.most(faiths.map(func(x: Dictionary) -> float: return float(x.pressure)))
	for x in faiths:
		p.add(Poster.line(Poster.capital(str(x.name)), Pull.of(-float(x.pressure), reach, 0, NAN, ink if float(x.pressure) < 0.0 else Look.TEXT_DIM), Kit.signed(-float(x.pressure)), "faith_policy/" + str(x.id)))
	p.add(Poster.note(Kit.t("shell.faith.state.about")))
	p.section(Kit.t("shell.faith.tension"), "faith_tension")
	p.add(Poster.share(Kit.t("shell.faith.tension.all"), f.tension, Look.fill(Look.RED), "faith_tension"))
	for x in faiths:
		if float(x.extremism) > 0.02:
			p.add(Poster.share(Kit.t("shell.faith.radical", {"faith": x.name}), x.extremism, Look.fill(Look.RED), "extremism/" + str(x.id)))
	p.add(Poster.line(Poster.capital(Kit.t("ui.society.attacks")), Count.of([["blast", Look.fill(Look.RED), minf(float(f.attacks), 24.0)]], 20.0), str(int(f.attacks)), "faith_attacks"))
	for x in faiths:
		if not x.kin.is_empty():
			p.add(Cards.attach(Kit.dim("%s: %s" % [Kit.t("shell.faith.kin", {"faith": x.name}), ", ".join(x.kin.map(func(k: Dictionary) -> String: return "%s (%s)" % [k.name, Kit.signed(float(k.relation))]))], 13), "relation"))
	if not f.laws.is_empty():
		p.section(Poster.capital(Kit.t("ui.society.laws")))
		for l in f.laws:
			p.add(Kit.told([Kit.wide(Kit.para(l.text, 15)), Kit.number(I18n.date(int(l.since)), Look.TEXT_DIM, 15)], "faith_law"))
	p.section(Poster.capital(Kit.t("ui.society.churches")))
	for h in f.churches:
		p.add(_church(p, h, ink))
	if not f.sponsors.is_empty():
		p.section(Poster.capital(Kit.t("ui.society.sponsors")))
		for sp in f.sponsors:
			p.add(Kit.told([Kit.wide(Kit.text("%s · %s" % [sp.name, sp.faith], 15)), Kit.number(I18n.date(int(sp.until)), Look.TEXT_DIM, 15)], "faith_sponsor"))
	p.section(Poster.capital(Kit.t("ui.society.regions")))
	var rows: Array = []
	for r in f.regions:
		var here := "region:%d" % int(r.id)
		var names: String = ", ".join(r.faiths.slice(0, 2).map(func(q: Array) -> String: return "%s %s" % [Kit.t("faith." + str(q[0])), I18n.percent(q[1], 0)]))
		var said := Kit.dim(names, 13)
		rows.append([Kit.entity(here, r.name, 15), Cards.attach(said, "faith." + str(r.faiths[0][0]) if not r.faiths.is_empty() else "religious_practice", here), Cards.attach(Poster.level(r.practice, ink), "religious_practice", here), Cards.attach(Poster.level(r.tension, Look.fill(Look.RED)), "faith_tension", here)])
	p.add(Kit.table([Kit.t("ui.region"), Kit.t("ui.society.faiths"), Kit.t("shell.faith.practising"), Kit.t("ui.society.tension")], rows, [1.3, 1.9, 0.8, 0.8], ["", "faith_mix", "religious_practice", "faith_tension"]))

static func _church(p: PanelBase, h: Dictionary, ink: Color) -> Control:
	var c := Kit.col(8)
	var key := str(h.faith)
	c.add_child(Kit.row([Sign.of(Emblems.of(Emblems.FAITHS, key, "candle"), 32, ink), Kit.wide(Kit.term(Poster.capital(str(h.name)), "faith." + key, 18, Look.TEXT, Look.hero))], 10))
	if h.leader != null:
		c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("shell.faith.head"), 15, Look.TEXT_DIM)), Kit.entity(str(h.leader), str(h.leader_name), 15)], 8))
	c.add_child(Poster.line(Poster.capital(Kit.t("ui.society.influence")), Poster.level(h.influence, ink), I18n.percent(h.influence, 0), "clergy_influence/" + key))
	var stand := 0.5 * (float(h.stance) + 1.0)
	c.add_child(Poster.line(Poster.capital(Kit.t("ui.society.stance")), Poster.level(stand, Look.GREEN if stand >= 0.5 else Look.fill(Look.RED), 0.5 * (float(h.stance_start) + 1.0)), I18n.percent(stand, 0), "clergy_stance/" + key))
	if h.captured != null and float(h.captured) > 0.02:
		c.add_child(Poster.share(Poster.capital(Kit.t("ui.society.captured")), h.captured, Look.TEXT_DIM, "clergy_captured/" + key))
	if float(h.funding) > 0.0:
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.funding") + ": " + I18n.local(float(h.budget)), 13), "budget.churches"))
	return p.pick(Kit.card(c), "faith:%s" % key, str(h.name), ["dialogue", "fund", "control", "repress"].map(func(m: String) -> Control: return Panels.act("society.clergy", {"faith": h.faith, "method": m}, Kit.t("choice.clergy.method." + m))) if Game.can_act() else [])
