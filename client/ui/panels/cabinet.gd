extends PanelBase

var _office := ""

func title() -> String:
	return Kit.t("panel.cabinet")

func tabs() -> Array:
	return ["government", "majority", "ask", "speech", "reins", "matters", "report", "delivery", "offices", "succession", "pillars", "pledges", "assessment"].filter(func(t: String) -> bool: return t != "speech" or Game.can_act()) if Game.sees(Game.me()) else ["government", "majority", "succession", "assessment"]

func fill(t: String) -> void:
	match t:
		"government": await _government()
		"majority": await Majority.fill(self)
		"ask": add(AskBox.new())
		"speech": add(SpeechBox.new())
		"delivery": await _delivery()
		"offices": await _offices()
		"succession": await _succession()
		"reins": await Reins.fields(self)
		"matters": await CallList.fill(self)
		"report": await Reins.report(self)
		"pillars": await _pillars()
		"pledges": await _pledges()
		"assessment": await _assessment()

func _candidates() -> void:
	var g: Variant = await get_data("politics.candidates", {"office": _office})
	if g == null:
		return
	add(Kit.row([Kit.button("‹", func() -> void:
		_office = ""
		reload()), Kit.wide(Kit.heading(g.name, "office." + str(g.office)))]))
	add(Kit.para(Kit.t("ui.candidates.needs", {"first": g.skills[0].name, "second": g.skills[1].name}) + (" " + Kit.t("ui.candidates.subject", {"subject": g.subject}) if g.subject != null else ""), 15, Look.TEXT_DIM))
	if g.holder != null:
		section(Kit.t("ui.candidates.now"))
		add(_nominee(g, g.holder, false))
	section(Kit.t("ui.candidates.list"))
	for x in g.list:
		add(_nominee(g, x, true))

func _nominee(g: Dictionary, x: Dictionary, choose: bool) -> Control:
	var c := Kit.col(5)
	var who := Kit.col(0)
	who.add_child(Kit.entity(str(x.id), x.name, 17))
	who.add_child(Kit.dim("%s%s" % [Kit.t("ui.years", {"n": int(x.age)}), " · " + str(x.office) if x.office != null else ""], 13))
	var side := Kit.flow([], 6)
	if x.party != null:
		side.add_child(Panels.party_tag(x.party))
	if choose and Game.can_act():
		var b := Panels.act("politics.appoint", {"office": g.office, "person": x.id}, Kit.t("ui.candidates.choose"))
		b.disabled = b.disabled or bool(x.get("refuses", false))
		side.add_child(b)
	c.add_child(Kit.row([Posts.face(x, 46), Kit.wide(who), side], 10))
	var mark := Kit.t("ui.candidates.ability", {"n": I18n.percent(x.ability, 0)})
	if x.error > 0.015:
		mark += " ± %s" % I18n.num(x.error * 100.0, 0)
	c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.text(mark, 15, Look.TEXT, Look.ui_bold), "office_competence/" + str(g.office))), Kit.bar(x.ability, Look.BLUE, 8, 90), Kit.dim(Kit.t("ui.opinion"), 13), Kit.signed_bar(x.opinion, 70)], 8))
	var basis := "%s %s, %s %s" % [g.skills[0].name, I18n.percent(x.marks[0], 0), g.skills[1].name, I18n.percent(x.marks[1], 0)]
	c.add_child(Kit.para(basis, 14, Look.TEXT_DIM))
	var past := Kit.t("ui.candidates.past", {"n": int(x.months)}) if x.months > 0 else Kit.t("ui.candidates.new")
	c.add_child(Kit.para("%s %s" % [Kit.t("ui.skills.basis", {"school": x.school, "subject": x.subject}), past], 14, Look.TEXT_DIM))
	if x.problem != null:
		c.add_child(Kit.para(I18n.error(str(x.problem)), 14, Look.RED if x.get("refuses", false) else Look.AMBER))
	return Kit.card(c)

func _government() -> void:
	if _office != "":
		await _candidates()
		return
	var g: Variant = await get_data("politics.government")
	if g == null:
		return
	add(Cards.attach(Kit.dim("%s · %s %s" % [g.regime_name, Kit.t("ui.since"), I18n.date(int(g.since))], 15), "regime." + str(g.regime)))
	add(Kit.flow([
		Kit.stat(Kit.t("metric.approval"), I18n.percent(g.approval, 0), Look.score(g.approval * 2 - 1), "", "approval"),
		Kit.stat(Kit.t("metric.stability"), I18n.percent(g.stability, 0), Look.score(g.stability * 2 - 1), "", "stability"),
		Kit.stat(Kit.t("metric.legitimacy"), I18n.percent(g.legitimacy, 0), Look.score(g.legitimacy * 2 - 1), "", "legitimacy"),
	], 28))
	if g.next_election != null:
		add(Cards.attach(Kit.dim(Kit.t("ui.next_election", {"date": I18n.date(int(g.next_election))}), 15), "next_election"))
	if g.get("emergency") != null:
		add(Cards.attach(Kit.para(Kit.t("ui.emergency", {"date": I18n.date(int(g.emergency))}), 15, Look.AMBER), "emergency"))
	if not g.coalition.is_empty():
		add(Kit.row([Kit.term(Kit.t("ui.coalition"), "coalition", 15, Look.TEXT_DIM), Kit.flow(g.coalition.map(Panels.party_tag), 12), Kit.number("%d / %d" % [int(g.seats), int(g.seats_total)], Look.TEXT, 16, "coalition")]))
	section(Kit.t("ui.offices"))
	var actions := Kit.flow([Panels.act("politics.address"), Panels.act("politics.appoint"), Panels.act("politics.confidence_vote"), Panels.act("politics.early_election"), Panels.act("politics.emergency"), Panels.act("politics.rig")], 6)
	for o in g.offices:
		var who: Variant = o.person
		var line := Kit.row([Kit.fixed(Kit.term(o.name, "office." + str(o.id), 15, Look.TEXT_DIM), 178)])
		if who == null:
			line.add_child(Kit.wide(Kit.term(Kit.t("ui.vacant"), "office." + str(o.id), 15, Look.AMBER)))
		else:
			line.add_child(Kit.wide(Kit.entity("person:%d" % int(who.id), who.name)))
		line.add_child(Kit.fixed(Panels.party_tag(o.party) if o.party != null else Kit.fill(), 62))
		if o.has("competence"):
			var c := Kit.bar(o.competence, Look.BLUE, 8, 54)
			Cards.attach(c, "office_competence/" + str(o.id))
			line.add_child(c)
		if Game.can_act():
			var pick := func() -> void:
				_office = str(o.id)
				reload()
			var change: Control = Cards.attach(Kit.button(Kit.t("ui.change"), pick), "office." + str(o.id)) if o.id not in ["head_of_state", "head_of_government", "opposition_leader"] else Control.new()
			line.add_child(Kit.fixed(change, 88))
		add(line)
	add(actions)
	if not g.past.is_empty():
		section(Kit.t("ui.past_governments"))
		for x in g.past:
			add(Kit.row([Kit.wide(Kit.text(x.leader)), Kit.dim("%s – %s" % [I18n.date(int(x.since)), I18n.date(int(x.until)) if x.until != null else ""]), Kit.number(I18n.num(x.score, 0), Look.TEXT, 16, "past_score/%d" % g.past.find(x))]))

func _pillars() -> void:
	var g: Variant = await get_data("politics.pillars")
	if g == null:
		return
	add(Kit.flow([Kit.stat(Kit.t("metric.coup_risk"), I18n.percent(g.coup_risk, 1), Look.score(-g.coup_risk * 6), "", "coup_risk"), Kit.stat(Kit.t("ui.revolt"), I18n.percent(g.revolt, 0), Look.score(-g.revolt * 2), "", "revolt")], 28))
	if g.plot != null:
		add(Cards.attach(Kit.card(Kit.para(Kit.t("ui.plot", {"who": Kit.t("pillar." + g.plot.pillar), "date": I18n.date(int(g.plot.since)), "known": I18n.percent(g.plot.known, 0)}), 16, Look.RED)), "plot"))
	add(Cards.attach(Kit.reasons(g.coup_parts, 1.0, "", true), "coup_risk"))
	section(Kit.t("ui.pillars"))
	for p in g.pillars:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.term(p.name, "pillar." + str(p.id), 17, Look.TEXT, Look.ui_bold)), Panels.act("politics.favor", {"pillar": p.id}, Kit.t("ui.favor")), Panels.act("politics.purge", {"pillar": p.id}, Kit.t("ui.purge"))]))
		c.add_child(Kit.meter(Kit.t("trait.loyalty"), p.loyalty, Look.GREEN if p.loyalty > 0.5 else Look.RED, "", "pillar_loyalty/" + str(p.id)))
		c.add_child(Kit.meter(Kit.t("ui.power"), p.power, Look.BLUE, "", "pillar_power/" + str(p.id)))
		c.add_child(Cards.attach(Kit.reasons(p.why), "pillar_loyalty/" + str(p.id)))
		add(Kit.card(c))
	section(Kit.t("ui.grievances"), "grievance")
	for x in g.grievances:
		add(Kit.meter(x.name, x.value, Look.RED, "", "grievance/" + str(x.group)))

func _pledges() -> void:
	var g: Variant = await get_data("politics.government")
	if g == null or not g.has("pledges"):
		return
	if g.pledges.is_empty():
		add(Kit.dim(Kit.t("ui.no_pledges"), 15))
	for p in g.pledges:
		var state := Kit.t("ui.pledge.open") if p.kept == null else (Kit.t("ui.pledge.kept") if p.kept else Kit.t("ui.pledge.broken"))
		add(Cards.attach(Kit.card(Kit.row([Panels.party_tag(p.to) if p.to != null else Kit.text(Kit.t("ui.voters")), Kit.para(p.text), Kit.text(state + ("\n" + I18n.date(int(p.due)) if p.due != null else ""), 14, Look.TEXT_DIM)])), "pledge"))

func _assessment() -> void:
	var g: Variant = await get_data("politics.assessment")
	if g == null:
		return
	add(Cards.attach(Kit.row([Kit.text(I18n.num(g.score, 0), 54, Look.score((g.score - 50) / 40.0), Look.serif_bold), Kit.para(g.verdict, 16, Look.TEXT, Look.serif)], 18), "assessment"))
	if g.edited:
		add(Kit.dim(Kit.t("ui.edited")))
	for x in g.grades:
		var c := Kit.col(2)
		c.add_child(Kit.row([Kit.wide(Kit.text(x.name)), Kit.bar(x.value / 100.0, Look.BLUE, 8, 130), Kit.number(I18n.num(x.value, 0))]))
		c.add_child(Kit.dim(x.text))
		add(Cards.attach(c, "grade/" + str(x.id)))
	await _crises()

func _crises() -> void:
	var g: Variant = await get_data("crisis.history")
	if g == null or g.past.is_empty():
		return
	section(Kit.t("ui.crisis.past"))
	var soft := float(g.precedent)
	add(Kit.meter(Kit.t("ui.crisis.reputation"), clampf(0.5 - soft * 0.5, 0.0, 1.0), Look.BLUE, "", "crisis_reputation"))
	add(Kit.dim(Kit.t("ui.crisis.reputation_" + ("soft" if soft > 0.15 else ("firm" if soft < -0.15 else "even"))), 15))
	for x in g.past:
		add(Cards.attach(Kit.row([Kit.wide(Kit.para(x.ending_name, 16)), Kit.dim("%s · %s" % [x.title, I18n.date(int(x.date))], 14)]), "crisis_reputation"))

func _delivery() -> void:
	var g: Variant = await get_data("politics.rollouts")
	if g == null:
		return
	add(Kit.dim(Kit.t("ui.delivery.about"), 15))
	add(Kit.flow([Kit.stat(Kit.t("ui.delivery.capacity"), "%s · %s" % [I18n.percent(g.capacity, 0), g.grade_name], Look.score(g.capacity * 2.0 - 1.0), "", "capacity")], 28))
	var tools := Kit.flow([Panels.act("politics.digitize"), Panels.act("politics.replace_staff"), Panels.act("politics.emergency")], 6)
	add(tools)
	section(Kit.t("ui.delivery.list"))
	if g.get("list", []).is_empty():
		add(Kit.dim(Kit.t("ui.delivery.none"), 15))
	for r in g.get("list", []):
		add(_rollout(r))
	section(Kit.t("ui.delivery.parts"))
	add(Cards.attach(Kit.reasons(g.parts.map(func(x: Dictionary) -> Dictionary: return {"text": x.name, "value": x.value}), 2.0), "capacity"))

func _offices() -> void:
	var g: Variant = await get_data("state.bodies")
	if g == null:
		return
	var rot := func(x: Variant) -> String: return I18n.percent(1.0 - float(x), 0)
	add(Kit.dim(Kit.t("ui.offices.about"), 15))
	var tone := Look.score(4.0 * (float(g.clean) - float(g.clean_start)))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.offices.corruption"), rot.call(g.clean), tone, "", "corruption"),
		Kit.stat(Kit.t("ui.offices.able"), I18n.percent(float(g.able), 0), Look.score(4.0 * (float(g.able) - float(g.able_start))), "", "effectiveness"),
		Kit.stat(Kit.t("ui.offices.law"), I18n.percent(float(g.fair), 0), Look.score(4.0 * (float(g.fair) - float(g.fair_start))), "", "rule_of_law"),
		Kit.stat(Kit.t("ui.offices.officials"), I18n.num(float(g.officials)), Look.TEXT, "", "officials"),
		Kit.stat(Kit.t("ui.offices.anger"), I18n.percent(float(g.strain), 0), Look.score(-float(g.strain)), "", "officials_anger"),
		Kit.stat(Kit.t("ui.offices.gap"), I18n.percent(float(g.tax_gap[1]), 0), Look.score(6.0 * (float(g.tax_gap[0]) - float(g.tax_gap[1]))), "", "tax_gap"),
		Kit.stat(Kit.t("ui.offices.permit"), I18n.num(float(g.permit_days[1])), Look.score(2.0 * (float(g.permit_days[0]) / maxf(float(g.permit_days[1]), 1.0) - 1.0)), "", "permit_days"),
		Kit.stat(Kit.t("ui.offices.graft"), I18n.percent(float(g.graft), 1), Look.TEXT, "", "graft"),
	], 20))
	add(Cards.skip(Kit.dim(Kit.t("ui.offices.start", {"n": rot.call(g.clean_start), "to": rot.call(g.clean_ahead)}), 14)))
	if float(g.strike) > 0.0:
		add(Cards.skip(Kit.para(Kit.t("ui.offices.strike", {"n": I18n.percent(float(g.strike), 0)}), 15, Look.BAD)))
	if g.frozen != null:
		add(Cards.skip(Kit.dim(Kit.t("ui.offices.frozen", {"n": str(int(g.frozen))}), 14)))
	if Game.can_act():
		add(Kit.flow([Panels.act("state.purge"), Panels.act("state.chiefs"), Panels.act("state.freeze_pay")], 10))
	section(Kit.t("ui.offices.work"))
	var crew: Array = []
	for x in g.desks:
		if float(x.staff) <= 0.0:
			continue
		var parts: Array = x.parts.duplicate()
		parts.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(float(a.value)) > absf(float(b.value)))
		var why: Array = parts.slice(0, 2).map(func(y: Dictionary) -> String: return ("+ " if float(y.value) > 0.0 else "− ") + str(y.text))
		var topic := "office_work/" + str(x.id)
		crew.append([Kit.term(str(x.name), topic, 15), Kit.number(I18n.percent(float(x.work), 0), Look.score(3.0 * (float(x.work) - 1.0)), 15, topic), Kit.number(I18n.num(float(x.staff)), Look.TEXT, 15, "office_staff/" + str(x.id)), Kit.number(I18n.percent(float(x.empty), 0), Look.score(-4.0 * float(x.empty)), 15, "office_empty/" + str(x.id)), _moved(why)])
	add(Cards.skip(Kit.dim(Kit.t("ui.offices.work.about"), 14)))
	add(Kit.table(["", Kit.t("ui.offices.head.work"), Kit.t("ui.offices.head.staff"), Kit.t("ui.offices.head.empty"), Kit.t("ui.offices.head.why")], crew, [1.0, 0.0, 0.0, 0.0, 1.4], ["", "effectiveness", "officials", "officials", "effectiveness"]))
	section(Kit.t("ui.offices.bodies"))
	var rows: Array = []
	for x in g.desks:
		var why: Array = x.why.slice(0, 2).map(func(y: Dictionary) -> String: return ("+ " if float(y.value) > 0.0 else "− ") + str(y.text))
		rows.append([Kit.term(str(x.name), "bribery/" + str(x.id), 15), Kit.number(rot.call(x.honest), Look.score(4.0 * (float(x.honest) - float(x.honest_start))), 15, "bribery/" + str(x.id)), _moved(why), Kit.dim(Kit.t("ui.offices.checked"), 14) if x.inquiry != null else (Panels.act("state.inquiry", {"body": str(x.id)}, Kit.t("ui.offices.check")) if Game.can_act() else Kit.text(""))])
	add(Kit.table(["", Kit.t("ui.offices.head.corruption"), Kit.t("ui.offices.head.why"), ""], rows, [1.2, 0.7, 2.0, 1.0], ["", "corruption", "corruption", ""]))
	section(Kit.t("ui.offices.affairs"))
	if g.affairs.is_empty():
		add(Kit.dim(Kit.t("ui.offices.none"), 15))
	for a in g.affairs:
		add(Kit.row([Cards.skip(Kit.fixed(Kit.dim(I18n.date(int(a.date)), 14), 110)), Kit.entity(str(a.who), str(a.name), 15), Kit.para(str(a.body), 14, Look.TEXT_DIM), Cards.skip(Kit.text(I18n.money(float(a.amount)), 15)), Kit.text(str(a.end_text), 14, Look.TEXT_DIM)], 10))

func _moved(why: Array) -> Label:
	return Kit.para("\n".join(why) if not why.is_empty() else Kit.t("ui.offices.same"), 14, Look.TEXT_DIM)

func _rollout(r: Dictionary) -> Control:
	var c := Kit.col(6)
	var own := str(int(r.law))
	var state := Kit.t("ui.delivery.stuck") if r.stuck else (Kit.t("ui.delivery.months", {"n": I18n.num(r.months_left, 0)}) if r.months_left < 200 else "")
	c.add_child(Kit.row([Cards.attach(Kit.para(r.title, 18, Look.TEXT, Look.ui_bold), "law/" + own), Kit.term(state, "rollout_speed/" + own, 14, Look.RED if r.stuck else Look.TEXT_DIM)]))
	var tone: Color = Look.RED.lerp(Look.GREEN, float(r.done))
	var bar := Kit.bar(r.done, tone, 11, 120)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.add_child(Cards.attach(Kit.row([Kit.text(Kit.t("ui.delivery.in_practice"), 15), bar, Kit.number(I18n.percent(r.done, 0), Look.TEXT, 18)]), "rollout_done/" + own))
	var note := Kit.t("ui.delivery.audited") if r.verified else Kit.t("ui.delivery.reported")
	if r.ceiling < 0.97:
		note += " · " + Kit.t("ui.delivery.ceiling", {"p": I18n.percent(r.ceiling, 0)})
	c.add_child(Cards.attach(Kit.dim(note, 14), "rollout_ceiling/" + own if r.ceiling < 0.97 else "rollout_audit"))
	for s in r.steps:
		var line := Kit.row([Kit.para(s.name, 15)], 8)
		if s.kind == "policy":
			line.add_child(Kit.text("%s → %s → %s" % [s.from, s.now, s.to], 15, Look.TEXT, Look.condensed_bold))
			Cards.attach(line, "policy." + str(s.id))
		else:
			line.add_child(Kit.number(I18n.percent(s.done, 0), Look.TEXT, 15, "rollout_done/" + own))
		c.add_child(line)
	var people := Kit.flow([Kit.term(Kit.t("ui.delivery.minister") + ": " + str(r.office_name if r.office_name != null else ""), "office." + str(r.office) if r.office != null else "", 15, Look.TEXT_DIM)], 8)
	if r.minister != null:
		people.add_child(Kit.entity("person:%d" % int(r.minister.id), r.minister.name, 15))
	if r.envoy != null:
		people.add_child(Kit.term(Kit.t("ui.delivery.envoy") + ":", "rollout_envoy", 15, Look.TEXT_DIM))
		people.add_child(Kit.entity("person:%d" % int(r.envoy.id), r.envoy.name, 15))
	c.add_child(people)
	if not r.drags.is_empty():
		c.add_child(Kit.term(Kit.t("ui.delivery.why"), "rollout_drag", 15, Look.TEXT, Look.caps))
		for d in r.drags.slice(0, 6):
			var tag: Control = Kit.para(d.name, 15)
			var line := Kit.row([tag], 8)
			if d.who != null and str(d.who).begins_with("person"):
				line.add_child(Kit.entity(str(d.who), d.who_name, 14))
			line.add_child(Kit.signed_bar(float(d.value) * 2.0, 80))
			line.add_child(Kit.fixed(Kit.number(Kit.signed(d.value), Look.score(signf(d.value)), 15), 48))
			c.add_child(Cards.attach(line, "rollout_drag"))
	if r.lost != null and r.lost > 0:
		c.add_child(Cards.attach(Kit.para(Kit.t("ui.delivery.stolen") + ": " + I18n.local(r.lost), 15, Look.RED), "rollout_stolen/" + own))
	if Game.can_act():
		var law := int(r.law)
		c.add_child(Kit.flow([
			Cards.attach(Kit.button(Kit.t("ui.delivery.unpriority" if r.priority else "ui.delivery.priority"), func() -> void: _step("expedite", {"law": law, "on": not r.priority})), "action.politics.expedite", "", {"law": law, "on": not r.priority}),
			Panels.act("politics.envoy", {"law": law}, Kit.t("ui.delivery.envoy")),
			Panels.act("politics.rollout_money", {"law": law}, Kit.t("ui.delivery.money")),
			Panels.act("politics.inspect", {"law": law}, Kit.t("ui.delivery.inspect")),
			Cards.attach(Kit.button(Kit.t("ui.delivery.take_back" if r.local else "ui.delivery.entrust"), func() -> void: _step("entrust", {"law": law, "on": not r.local})), "action.politics.entrust", "", {"law": law, "on": not r.local}),
		], 6))
	return Kit.card(c)

func _step(action: String, params: Dictionary) -> void:
	var r: Dictionary = await Game.act("politics." + action, params)
	if r.ok and is_inside_tree():
		reload()

func _figure(p: Dictionary, about: String, topic: String, extra: Control = null) -> Control:
	var c := Kit.col(0)
	c.add_child(Kit.entity(str(p.ref), p.name, 18))
	c.add_child(Cards.attach(Kit.para("%s · %s" % [about, Kit.t("ui.years", {"n": int(p.age)})], 14, Look.TEXT_DIM), topic))
	if p.office != null:
		c.add_child(Kit.dim(p.office, 13))
	var line := Kit.row([Posts.face(p, 52), c], 12)
	if extra:
		line.add_child(extra)
	return line

func _succession() -> void:
	var g: Variant = await get_data("politics.succession")
	if g == null:
		return
	if g.leader != null:
		add(_figure(g.leader, Kit.t("ui.succession.leader"), "leader_health"))
	if g.acting != null:
		add(Cards.attach(Kit.para(Kit.t("ui.succession.acting", {"who": g.acting.who.name if g.acting.who != null else "–"}), 16, Look.RED, Look.ui_bold), "acting." + str(g.acting.title)))
	if g.regency != null:
		add(Cards.attach(Kit.para(Kit.t("ui.succession.regency", {"date": I18n.date(int(g.regency.until))}), 16, Look.AMBER), "regency"))
	var h: Variant = g.get("health")
	if h != null:
		section(Kit.t("ui.succession.health"), "leader_health")
		add(Cards.attach(Kit.para(h.grade_name, 18, Look.TEXT, Look.serif), "leader_health"))
		if h.ills.is_empty():
			add(Kit.dim(Kit.t("ui.succession.healthy"), 15))
		for i in h.ills:
			add(Cards.attach(Kit.row([Kit.para(i.name, 16), Kit.bar(i.grade, Look.RED, 8, 110), Kit.text(I18n.date(int(i.since)), 14, Look.TEXT_DIM)]), "illness." + str(i.id)))
		if h.away != null:
			add(Cards.attach(Kit.para(Kit.t("ui.succession.away", {"date": I18n.date(int(h.away))}), 15, Look.RED), "leader_health"))
		if h.hush:
			add(Cards.attach(Kit.para(Kit.t("ui.succession.hush"), 15, Look.AMBER), "gossip"))
		if h.stress != null:
			add(Kit.meter(Kit.t("ui.succession.stress"), h.stress, Look.AMBER, "", "leader_stress"))
		if h.hush and h.gossip != null:
			add(Kit.meter(Kit.t("ui.succession.gossip"), clampf(h.gossip, 0, 1), Look.RED, "", "gossip"))
		if Game.can_act():
			add(Kit.flow([Panels.act("people.health_statement"), Panels.act("people.leader_leave")], 6))
	section(Kit.t("ui.succession.rule"), "succession_rule")
	add(Cards.attach(Kit.para(g.rule_name, 17, Look.TEXT, Look.ui_bold), "succession_rule/" + str(g.rule)))
	add(Kit.dim(g.rule_text, 15))
	if g.deputy != null:
		add(_figure(g.deputy, "%s: %s" % [Kit.t("ui.succession.deputy"), g.deputy_title], "succession_rule"))
	if g.contest != null:
		section(Kit.t("ui.succession.contest"), "contest")
		add(Cards.attach(Kit.dim(Kit.t("ui.succession.until", {"date": I18n.date(int(g.contest.until))}), 15), "contest"))
		_rivals(g.contest.rivals, true)
	section(Kit.t("ui.succession.blessed"), "heir")
	if g.heir != null:
		add(_figure(g.heir, Kit.t("ui.succession.blessed"), "heir"))
	else:
		add(Kit.dim(Kit.t("ui.succession.none"), 15))
	if g.get("testament") != null:
		add(_figure(g.testament, Kit.t("ui.succession.testament"), "testament"))
	if g.get("clarity") != null:
		add(Kit.meter(Kit.t("ui.succession.clarity"), g.clarity, Look.GREEN if g.clarity > 0.5 else Look.RED, "", "succession_clarity"))
	if g.has("backing"):
		add(Kit.meter(Kit.t("ui.succession.backing"), clampf(g.backing, 0, 1), Look.BLUE, "", "succession_backing"))
	if Game.can_act():
		add(Kit.flow([Panels.act("politics.anoint"), Panels.act("politics.build_base"), Panels.act("politics.testament")], 6))
	if g.contest == null and not g.get("rivals", []).is_empty():
		section(Kit.t("ui.succession.rivals"), "contest")
		_rivals(g.rivals, false)

func _rivals(list: Array, live: bool) -> void:
	for r in list:
		if r.who == null:
			continue
		var side := Kit.row([Cards.attach(Kit.bar(clampf(r.force, 0, 1), Look.BLUE, 9, 90), "rival_force/" + str(r.who.ref).get_slice(":", 1))], 8)
		side.size_flags_horizontal = Control.SIZE_SHRINK_END
		if live and Game.can_act():
			side.add_child(Panels.act("politics.back_rival", {"person": r.who.ref}, Kit.t("ui.succession.back")))
		add(_figure(r.who, r.base_name, "rival." + str(r.base), side))
