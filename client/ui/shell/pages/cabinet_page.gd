class_name CabinetPage
extends RefCounted

const HELD := ["head_of_state", "head_of_government", "opposition_leader"]

static func fill(p: PanelBase) -> void:
	if p._office != "":
		await candidates(p)
		return
	await Posts.learn()
	var g: Variant = await p.get_data("politics.government")
	if g == null:
		return
	Posts.take(g)
	p.add(Poster.lead(I18n.percent(g.stability, 0), Kit.t("shell.government.lead"), Trend.way("cabinet/government", 0.005), 1, "stability"))
	p.add(_leader(g))
	if g.get("emergency") != null:
		p.add(MajorityPage._alarm(Kit.t("ui.emergency", {"date": I18n.date(int(g.emergency))}), "emergency"))
	var ink := Book.ink("state")
	p.add(Poster.share(Kit.t("metric.approval"), g.approval, ink, "approval"))
	p.add(Poster.share(Kit.t("metric.legitimacy"), g.legitimacy, ink, "legitimacy"))
	if int(g.seats_total) > 0:
		var ours := ScaleBar.of([[float(g.seats), ink]], float(g.seats_total), [float(g.majority)], 14.0)
		p.add(Poster.line(Kit.t("ui.coalition"), ours, "%d / %d" % [int(g.seats), int(g.seats_total)], "coalition"))
	if g.forming != null:
		p.add(MajorityPage.to_talks())
	if not g.coalition.is_empty():
		p.add(Kit.flow(g.coalition.map(func(x: Dictionary) -> Control: return MajorityPage._party(x)), 16))
	p.section(Kit.t("ui.offices"))
	var grid := Poster.facts(g.offices.filter(func(o: Dictionary) -> bool: return str(o.id) != "head_of_government").map(func(o: Dictionary) -> Control: return _post(p, o)), 2)
	p.add(grid)
	if Game.can_act():
		p.offer(["address", "appoint", "confidence_vote", "early_election", "emergency", "rig"].map(func(a: String) -> Button: return Panels.act("politics." + a)))
	if not g.past.is_empty():
		p.section(Kit.t("ui.past_governments"))
		for i in g.past.size():
			var x: Dictionary = g.past[i]
			var years := "%s – %s" % [I18n.date(int(x.since)), I18n.date(int(x.until)) if x.until != null else ""]
			var c := Kit.col(2)
			c.add_child(Poster.line(str(x.leader), Poster.level(float(x.score) / 100.0, ink), I18n.num(x.score, 0)))
			c.add_child(Kit.dim(years, 13))
			p.add(Cards.attach(c, "past_score/%d" % i))

static func _leader(g: Dictionary) -> Control:
	var words := Kit.col(0)
	var head: Array = g.offices.filter(func(o: Dictionary) -> bool: return str(o.id) == "head_of_government")
	var who: Variant = head[0].person if not head.is_empty() else g.get("leader")
	if who == null:
		words.add_child(Kit.term(Kit.t("ui.vacant"), "office.head_of_government", 18, Look.TEXT, Look.ui_bold))
	else:
		words.add_child(Kit.entity("person:%d" % int(who.id), str(who.name), 20))
		words.add_child(Kit.term(str(head[0].name) if not head.is_empty() else Kit.t("ui.succession.leader"), "office.head_of_government", 15, Look.TEXT_DIM))
	words.add_child(Cards.attach(Kit.para(Kit.t("shell.government.since", {"regime": g.regime_name, "date": I18n.date(int(g.since))}), 15, Look.TEXT_DIM), "regime." + str(g.regime)))
	if g.next_election != null:
		words.add_child(Cards.attach(Kit.para(Kit.t("ui.next_election", {"date": I18n.date(int(g.next_election))}), 15, Look.TEXT_DIM), "next_election"))
	return Kit.row(([Posts.face(who, 84)] if who != null else []) + [Kit.wide(words)], 18)

static func _post(p: PanelBase, o: Dictionary) -> Control:
	var words := Kit.col(1)
	words.add_child(Cards.attach(Kit.para(Poster.capital(str(o.name)), 13, Look.TEXT_DIM), "office." + str(o.id)))
	if o.person == null:
		words.add_child(Kit.term(Kit.t("ui.vacant"), "office." + str(o.id), 16, Look.RED, Look.ui_bold))
	else:
		words.add_child(Kit.entity("person:%d" % int(o.person.id), str(o.person.name), 16))
	if o.has("competence") and o.person != null:
		words.add_child(Cards.attach(ScaleBar.of([[float(o.competence), Look.TEXT]], 1.0, [], 7.0), "office_competence/" + str(o.id)))
	var sign: Control = Poster.top(Posts.face(o.person, 52)) if o.person != null else Poster.top(Sign.of("seat", 52, Look.RULE))
	var change: Array = [Cards.attach(Kit.button(Kit.t("ui.candidates.see"), func() -> void:
		p._office = str(o.id)
		p.reload()), "office." + str(o.id)), Panels.act("politics.appoint", {"office": str(o.id)}, Kit.t("ui.candidates.other"))] if Game.can_act() and not str(o.id) in HELD else []
	return p.pick(Kit.row([sign, Kit.wide(words)], 12), "office:" + str(o.id), str(o.name) + (": " + str(o.person.name) if o.person != null else ""), change)

static func candidates(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.candidates", {"office": p._office})
	if g == null:
		return
	var back := func() -> void:
		p._office = ""
		p.reload()
	p.add(Kit.row([Cards.skip(Poster.square("back", back)), Kit.heading(Poster.capital(str(g.name)), "office." + str(g.office))], 12))
	p.add(Kit.para(Kit.t("ui.candidates.needs", {"first": g.skills[0].name, "second": g.skills[1].name}) + (" " + Kit.t("ui.candidates.subject", {"subject": g.subject}) if g.subject != null else ""), 15, Look.TEXT_DIM))
	if g.holder != null:
		p.section(Kit.t("ui.candidates.now"))
		p.add(_nominee(p, g, g.holder, false))
	p.section(Kit.t("ui.candidates.list"))
	for x in g.list:
		p.add(_nominee(p, g, x, true))
		p.add(Kit.line())

static func _nominee(p: PanelBase, g: Dictionary, x: Dictionary, choose: bool) -> Control:
	var ink := Book.ink("state")
	var c := Kit.col(5)
	var about := Kit.t("ui.years", {"n": int(x.age)})
	if x.party != null:
		about += " · " + str(x.party.name)
	if x.office != null:
		about += " · " + str(x.office)
	var names := Kit.col(0)
	names.add_child(Kit.entity(str(x.id), str(x.name), 17))
	names.add_child(Kit.dim(about, 13))
	var head := Kit.row([Kit.wide(names)], 12)
	c.add_child(head)
	var most := I18n.percent(x.ability, 0) + (" ± " + I18n.num(x.error * 100.0, 0) if x.error > 0.015 else "")
	var fit := ScaleBar.of([[float(x.ability), ink]], 1.0, [], 14.0)
	c.add_child(Poster.apart(Kit.t("shell.candidate.fit"), fit, most, "office_competence/" + str(g.office)))
	for i in 2:
		c.add_child(Cards.attach(Poster.line(Poster.capital(str(g.skills[i].name)), ScaleBar.of([[float(x.marks[i]), Look.TEXT_DIM]], 1.0, [], 7.0), I18n.percent(x.marks[i], 0), "", Look.TEXT_DIM), "skill." + str(g.skills[i].id), str(x.id)))
	c.add_child(Cards.attach(Poster.line(Poster.capital(Kit.t("ui.opinion")), Pull.of(float(x.opinion), 1.0, 1, NAN, null, 7.0), Kit.signed(float(x.opinion)), "", Look.TEXT_DIM), "opinion", str(x.id)))
	var past := Kit.t("ui.candidates.past", {"n": int(x.months)}) if x.months > 0 else Kit.t("ui.candidates.new")
	c.add_child(Cards.skip(Kit.para("%s %s" % [Kit.t("ui.skills.basis", {"school": x.school, "subject": x.subject}), past], 13, Look.TEXT_DIM)))
	if x.problem != null:
		c.add_child(Cards.skip(Kit.row([Sign.of("minus", 13, Look.fill(Look.RED)), Kit.para(Poster.capital(I18n.error(str(x.problem))), 15)], 8)))
	return p.pick(Kit.row([Poster.top(Posts.face(x, 60)), Kit.wide(c)], 14), str(x.id), str(x.name), [{"id": "politics.appoint", "title": Kit.t("ui.candidates.choose"), "text": Deed.said("politics.appoint"), "order": {"action": "politics.appoint", "params": {"office": g.office, "person": x.id}}, "blocked": x.problem if bool(x.get("refuses", false)) else null, "own": true}] if choose and Game.can_act() else [])
