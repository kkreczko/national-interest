class_name ReinsPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var g: Variant = await p.get_data("cabinet.overview")
	if g == null:
		return
	var mine: int = g.fields.filter(func(f: Dictionary) -> bool: return f.rein != "run").size()
	p.add(Poster.lead("%d / %d" % [mine, g.fields.size()], Kit.t("shell.reins.lead"), 0, 0, "delegation"))
	p.add(Kit.para(Kit.t("ui.reins.about"), 15, Look.TEXT_DIM))
	p.section(Kit.t("ui.reins.fields"), "delegation")
	for f in g.fields:
		p.add(_field(p, g, f))
	p.offer(["mine", "ask", "run", "usual"].map(func(k: String) -> Button: return Reins._press(p, Kit.t("ui.reins.all." + k), "all", {"rein": k})), Kit.t("ui.reins.all"))
	p.section(Kit.t("ui.reins.priorities"), "government_priorities")
	Reins._priorities(p, g)
	p.section(Kit.t("ui.reins.orders"), "cabinet_orders")
	Reins._orders(p, g)
	p.section(Kit.t("ui.reins.reserve"), "cabinet_reserve")
	p.add(Poster.apart(Kit.t("ui.reins.reserve"), ScaleBar.of([[float(g.reserve), Book.ink("state")]], maxf(float(g.capital), 1.0), [], 14.0), "%s / %s" % [I18n.num(g.reserve, 0), I18n.num(g.capital, 0)], "cabinet_reserve"))
	p.offer([0, 10, 20, 40].map(func(n: int) -> Button: return Reins._press(p, str(n), "reserve", {"value": n}, int(g.reserve) == n)), Kit.t("ui.reins.reserve"))

static func _field(p: PanelBase, g: Dictionary, f: Dictionary) -> Control:
	var id := str(f.id)
	var who := Kit.col(0)
	who.add_child(Cards.attach(Kit.para(Poster.capital(str(f.name)), 17, Look.TEXT, Look.ui_bold), "cabinet_field." + id))
	if f.who == null:
		who.add_child(Kit.term(Kit.t("ui.vacant"), "office." + str(f.office), 15, Look.RED))
	else:
		who.add_child(Kit.entity(str(f.who.ref), str(f.who.name), 15))
	var now: Array = g.reins.filter(func(r: Dictionary) -> bool: return str(r.id) == str(f.rein))
	var acts: Array = g.reins.filter(func(r: Dictionary) -> bool: return str(r.id) != str(f.rein)).map(func(r: Dictionary) -> Button: return Reins._press(p, Kit.t("shell.reins.turn", {"to": r.name}), "field", {"field": f.id, "rein": r.id}))
	var c := Kit.col(5)
	c.add_child(Kit.row([Kit.wide(who), Cards.attach(Kit.text(Poster.capital(str(now[0].name)) if not now.is_empty() else "", 15, Look.TEXT, Look.ui_bold), "delegation")], 12))
	c.add_child(Cards.attach(ScaleBar.of([[float(f.skill), Look.TEXT_DIM]], 1.0, [], 5.0), "office_competence/" + str(f.office)))
	if f.mood != "calm":
		c.add_child(Cards.attach(Kit.row([Sign.of("minus", 13, Look.fill(Look.RED)), Kit.para(Kit.t("shell.reins.mood", {"mood": f.mood_name}), 15)], 8), "cabinet_strain"))
	if f.open > 0:
		c.add_child(Cards.attach(Kit.text(Kit.t("ui.reins.waiting", {"n": int(f.open)}), 15, Look.TEXT, Look.ui_medium), "cabinet_matters"))
	for x in f.pins:
		c.add_child(Cards.attach(Kit.para("%s %s: %s" % [Kit.t("ui.reins.pinned"), x.name, x.value], 14), "cabinet_pin/" + str(x.lever)))
		acts.append(Reins._press(p, "%s: %s" % [Kit.t("ui.reins.release"), x.name], "release", {"lever": x.lever}))
	for x in f.orders:
		c.add_child(Cards.attach(Kit.para("%s %s" % [Kit.t("ui.reins.ordered"), x.text], 14, Look.TEXT_DIM), "cabinet_orders"))
	for d in f.last.slice(0, 2):
		c.add_child(Cards.attach(Kit.para("%s: %s" % [Poster.capital(I18n.date(int(d.date))), RichCard.plain(Reins.deed_text(d))], 13, Look.TEXT_DIM), "cabinet_deed/%d" % int(d.id)))
	var face: Control = Posts.face(f.who, 52) if f.who != null else Sign.of("seat", 52, Look.RULE)
	return p.pick(Kit.row([Poster.top(face), Kit.wide(c)], 14), "field:%s" % id, str(f.name), acts if Game.can_act() else [])

static func report(p: PanelBase) -> void:
	var back := int(p.args.get("back", 0))
	var g: Variant = await p.get_data("cabinet.report", {"back": back})
	if g == null:
		return
	var turn := func(to: int) -> void:
		p.args["back"] = clampi(to, 0, 36)
		p.reload()
	var newer := Poster.square("onward", func() -> void: turn.call(back - 1))
	newer.disabled = back == 0
	var deeds: int = g.fields.reduce(func(n: int, f: Dictionary) -> int: return n + f.deeds.size(), 0)
	p.add(Kit.row([Kit.wide(Poster.lead(str(deeds), I18n.count("shell.report.lead", deeds, {"date": I18n.date(int(g.month))}), 0, 0, "cabinet_report/%d" % back)), Cards.skip(Poster.square("back", func() -> void: turn.call(back + 1))), Cards.skip(newer)], 8))
	if not g.silent.is_empty():
		p.section(Kit.t("ui.report.silent"), "cabinet_matters")
		for m in g.silent:
			p.add(Cards.attach(Kit.para("%s – %s" % [RichCard.plain(Reins.deed_text(m)), m.state_name], 15), "cabinet_matter/%d" % int(m.id)))
	for f in g.fields:
		p.section(Poster.capital(str(f.name)), "cabinet_field." + str(f.id))
		var c := Kit.col(12)
		c.add_child(Kit.row([Kit.wide(Kit.entity(str(f.who.ref), str(f.who.name), 16)) if f.who != null else Kit.term(Kit.t("ui.vacant"), "office." + str(f.office), 16, Look.RED), Cards.attach(Kit.text(Poster.capital(str(f.office_name)), 13, Look.TEXT_DIM), "office." + str(f.office))], 10))
		for d in f.deeds:
			c.add_child(_deed(d))
		for x in f.protests:
			c.add_child(Cards.attach(Kit.row([Sign.of("minus", 14, Look.fill(Look.RED)), Kit.para("%s%s" % [x.text, ": " + str(x.lever) if str(x.lever) != "" else ""], 15, Look.TEXT, Look.ui_medium)], 8), "cabinet_strain"))
			if not x.expect.is_empty():
				c.add_child(Cards.attach(_weighing(x.expect), "cabinet_strain"))
		p.add(Kit.row([Poster.top(Posts.face(f.who, 60)) if f.who != null else Poster.top(Sign.of("seat", 60, Look.RULE)), Kit.wide(c)], 16))
	if not g.quiet.is_empty():
		p.add(Kit.gap(6))
		p.add(Kit.dim(Kit.t("ui.report.quiet", {"list": ", ".join(g.quiet)}), 14))

static func _weighing(list: Array) -> Control:
	var two := Poster.facts(list.map(func(x: Dictionary) -> Variant: return Poster.reason(Poster.capital(str(x.text)), float(x.value))).filter(func(x: Variant) -> bool: return x != null), 2)
	two.add_theme_constant_override("v_separation", 4)
	return two

static func _deed(d: Dictionary) -> Control:
	var topic := "cabinet_deed/%d" % int(d.id)
	var c := Kit.col(5)
	c.add_child(Kit.para(str(d.title), 18, Look.TEXT, Look.ui_bold))
	if str(d.text) != "":
		c.add_child(Cards.rich(d.text))
	for x in d.details:
		c.add_child(Kit.para(str(x), 14, Look.TEXT_DIM))
	c.add_child(_weighing(d.reasons))
	if d.get("said") != null and str(d.said) != "":
		c.add_child(Kit.para(str(d.said), 14, Look.TEXT_DIM, Look.serif_italic))
	var foot := Reins._cost(d)
	if d.by != "holder":
		foot.add_child(Cards.skip(Kit.text(Poster.capital(str(d.by_name)), 14, Look.TEXT_DIM)))
	c.add_child(foot)
	return Cards.attach(c, topic)
