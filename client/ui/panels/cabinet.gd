extends PanelBase

func title() -> String:
	return Kit.t("panel.cabinet")

func tabs() -> Array:
	return ["government", "delivery", "succession", "delegation", "pillars", "pledges", "assessment"] if Game.sees(Game.me()) else ["government", "succession", "assessment"]

func fill(t: String) -> void:
	match t:
		"government": await _government()
		"delivery": await _delivery()
		"succession": await _succession()
		"delegation": await _delegation()
		"pillars": await _pillars()
		"pledges": await _pledges()
		"assessment": await _assessment()

func _government() -> void:
	var g: Variant = await get_data("politics.government")
	if g == null:
		return
	add(Kit.dim("%s · %s %s" % [g.regime_name, Kit.t("ui.since"), I18n.date(int(g.since))], 15))
	add(Kit.flow([
		Kit.stat(Kit.t("metric.approval"), I18n.percent(g.approval, 0), Look.score(g.approval * 2 - 1)),
		Kit.stat(Kit.t("metric.stability"), I18n.percent(g.stability, 0), Look.score(g.stability * 2 - 1)),
		Kit.stat(Kit.t("metric.legitimacy"), I18n.percent(g.legitimacy, 0), Look.score(g.legitimacy * 2 - 1)),
	], 28))
	if g.next_election != null:
		add(Kit.dim(Kit.t("ui.next_election", {"date": I18n.date(int(g.next_election))}), 15))
	if g.get("emergency") != null:
		add(Kit.para(Kit.t("ui.emergency", {"date": I18n.date(int(g.emergency))}), 15, Look.AMBER))
	if not g.coalition.is_empty():
		add(Kit.row([Kit.text(Kit.t("ui.coalition"), 15, Look.TEXT_DIM), Kit.flow(g.coalition.map(Panels.party_tag), 12), Kit.number("%d / %d" % [int(g.seats), int(g.seats_total)])]))
	section(Kit.t("ui.offices"))
	var actions := Kit.flow([Panels.act("politics.address"), Panels.act("politics.appoint"), Panels.act("politics.confidence_vote"), Panels.act("politics.early_election"), Panels.act("politics.emergency"), Panels.act("politics.rig")], 6)
	for o in g.offices:
		var who: Variant = o.person
		var line := Kit.row([Kit.fixed(Kit.text(o.name, 15, Look.TEXT_DIM), 178)])
		if who == null:
			line.add_child(Kit.wide(Kit.text(Kit.t("ui.vacant"), 15, Look.AMBER)))
		else:
			line.add_child(Kit.wide(Kit.entity("person:%d" % int(who.id), who.name)))
		line.add_child(Kit.fixed(Panels.party_tag(o.party) if o.party != null else Kit.fill(), 62))
		if o.has("competence"):
			var c := Kit.bar(o.competence, Look.BLUE, 8, 54)
			c.tooltip_text = Kit.t("trait.competence") + " " + I18n.percent(o.competence, 0)
			line.add_child(c)
		if Game.can_act():
			var change: Control = Panels.act("politics.appoint", {"office": o.id}, Kit.t("ui.change")) if o.id not in ["head_of_state", "head_of_government", "opposition_leader"] else Control.new()
			line.add_child(Kit.fixed(change, 72))
		add(line)
	add(actions)
	if not g.past.is_empty():
		section(Kit.t("ui.past_governments"))
		for x in g.past:
			add(Kit.row([Kit.wide(Kit.text(x.leader)), Kit.dim("%s – %s" % [I18n.date(int(x.since)), I18n.date(int(x.until)) if x.until != null else ""]), Kit.number(I18n.num(x.score, 0))]))

func _delegation() -> void:
	var g: Variant = await get_data("politics.government")
	if g == null or not g.has("domains"):
		return
	add(Kit.dim(Kit.t("ui.delegation.about"), 15))
	for d in g.domains:
		var c := CheckButton.new()
		c.button_pressed = d.delegated
		c.disabled = not Game.can_act()
		c.toggled.connect(func(on: bool) -> void: Game.act("politics.delegate", {"domain": d.id, "on": on}))
		var about: String = ""
		for o in g.offices:
			if o.id == d.office:
				about = o.name + (": " + o.person.name if o.person != null else "")
		var info := Kit.col(0)
		info.add_child(Kit.text(str(d.name).capitalize() if I18n.lang == "en" else str(d.name).left(1).to_upper() + str(d.name).substr(1)))
		info.add_child(Kit.dim(about, 13))
		add(Kit.row([info, c]))

func _pillars() -> void:
	var g: Variant = await get_data("politics.pillars")
	if g == null:
		return
	add(Kit.flow([Kit.stat(Kit.t("metric.coup_risk"), I18n.percent(g.coup_risk, 1), Look.score(-g.coup_risk * 6)), Kit.stat(Kit.t("ui.revolt"), I18n.percent(g.revolt, 0), Look.score(-g.revolt * 2))], 28))
	if g.plot != null:
		add(Kit.card(Kit.para(Kit.t("ui.plot", {"who": Kit.t("pillar." + g.plot.pillar), "date": I18n.date(int(g.plot.since)), "known": I18n.percent(g.plot.known, 0)}), 16, Look.RED)))
	add(Kit.reasons(g.coup_parts))
	section(Kit.t("ui.pillars"))
	for p in g.pillars:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.text(p.name, 17, Look.TEXT, Look.ui_bold)), Panels.act("politics.favor", {"pillar": p.id}, Kit.t("ui.favor")), Panels.act("politics.purge", {"pillar": p.id}, Kit.t("ui.purge"))]))
		c.add_child(Kit.meter(Kit.t("trait.loyalty"), p.loyalty, Look.GREEN if p.loyalty > 0.5 else Look.RED))
		c.add_child(Kit.meter(Kit.t("ui.power"), p.power))
		c.add_child(Kit.reasons(p.why))
		add(Kit.card(c))
	section(Kit.t("ui.grievances"))
	for x in g.grievances:
		add(Kit.meter(x.name, x.value, Look.RED))

func _pledges() -> void:
	var g: Variant = await get_data("politics.government")
	if g == null or not g.has("pledges"):
		return
	if g.pledges.is_empty():
		add(Kit.dim(Kit.t("ui.no_pledges"), 15))
	for p in g.pledges:
		var state := Kit.t("ui.pledge.open") if p.kept == null else (Kit.t("ui.pledge.kept") if p.kept else Kit.t("ui.pledge.broken"))
		add(Kit.card(Kit.row([Panels.party_tag(p.to) if p.to != null else Kit.text(Kit.t("ui.voters")), Kit.para(p.text), Kit.text(state + ("\n" + I18n.date(int(p.due)) if p.due != null else ""), 14, Look.TEXT_DIM)])))

func _assessment() -> void:
	var g: Variant = await get_data("politics.assessment")
	if g == null:
		return
	add(Kit.row([Kit.text(I18n.num(g.score, 0), 54, Look.score((g.score - 50) / 40.0), Look.serif_bold), Kit.para(g.verdict, 16, Look.TEXT, Look.serif)], 18))
	if g.edited:
		add(Kit.dim(Kit.t("ui.edited")))
	for x in g.grades:
		var c := Kit.col(2)
		c.add_child(Kit.row([Kit.wide(Kit.text(x.name)), Kit.bar(x.value / 100.0, Look.BLUE, 8, 130), Kit.number(I18n.num(x.value, 0))]))
		c.add_child(Kit.dim(x.text))
		add(c)
	await _crises()

func _crises() -> void:
	var g: Variant = await get_data("crisis.history")
	if g == null or g.past.is_empty():
		return
	section(Kit.t("ui.crisis.past"))
	var soft := float(g.precedent)
	add(Kit.meter(Kit.t("ui.crisis.reputation"), clampf(0.5 - soft * 0.5, 0.0, 1.0), Look.BLUE))
	add(Kit.dim(Kit.t("ui.crisis.reputation_" + ("soft" if soft > 0.15 else ("firm" if soft < -0.15 else "even"))), 15))
	for x in g.past:
		add(Kit.row([Kit.wide(Kit.para(x.ending_name, 16)), Kit.dim("%s · %s" % [x.title, I18n.date(int(x.date))], 14)]))

func _delivery() -> void:
	var g: Variant = await get_data("politics.rollouts")
	if g == null:
		return
	add(Kit.dim(Kit.t("ui.delivery.about"), 15))
	add(Kit.flow([Kit.stat(Kit.t("ui.delivery.capacity"), "%s · %s" % [I18n.percent(g.capacity, 0), g.grade_name], Look.score(g.capacity * 2.0 - 1.0))], 28))
	var tools := Kit.flow([Panels.act("politics.digitize"), Panels.act("politics.replace_staff"), Panels.act("politics.emergency")], 6)
	add(tools)
	section(Kit.t("ui.delivery.list"))
	if g.get("list", []).is_empty():
		add(Kit.dim(Kit.t("ui.delivery.none"), 15))
	for r in g.get("list", []):
		add(_rollout(r))
	section(Kit.t("ui.delivery.parts"))
	add(Kit.reasons(g.parts.map(func(x: Dictionary) -> Dictionary: return {"text": x.name, "value": x.value}), 2.0))

func _rollout(r: Dictionary) -> Control:
	var c := Kit.col(6)
	var state := Kit.t("ui.delivery.stuck") if r.stuck else (Kit.t("ui.delivery.months", {"n": I18n.num(r.months_left, 0)}) if r.months_left < 200 else "")
	c.add_child(Kit.row([Kit.para(r.title, 18, Look.TEXT, Look.ui_bold), Kit.text(state, 14, Look.RED if r.stuck else Look.TEXT_DIM)]))
	var tone: Color = Look.RED.lerp(Look.GREEN, float(r.done))
	var bar := Kit.bar(r.done, tone, 11, 120)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.add_child(Kit.row([Kit.text(Kit.t("ui.delivery.in_practice"), 15), bar, Kit.number(I18n.percent(r.done, 0), Look.TEXT, 18)]))
	var note := Kit.t("ui.delivery.audited") if r.verified else Kit.t("ui.delivery.reported")
	if r.ceiling < 0.97:
		note += " · " + Kit.t("ui.delivery.ceiling", {"p": I18n.percent(r.ceiling, 0)})
	c.add_child(Kit.dim(note, 14))
	for s in r.steps:
		var line := Kit.row([Kit.para(s.name, 15)], 8)
		if s.kind == "policy":
			line.add_child(Kit.text("%s → %s → %s" % [s.from, s.now, s.to], 15, Look.TEXT, Look.condensed_bold))
			line.tooltip_text = "%s → %s → %s" % [s.from, Kit.t("ui.delivery.now"), Kit.t("ui.delivery.enacted")]
		else:
			line.add_child(Kit.number(I18n.percent(s.done, 0), Look.TEXT, 15))
		c.add_child(line)
	var people := Kit.flow([Kit.text(Kit.t("ui.delivery.minister") + ": " + str(r.office_name if r.office_name != null else ""), 15, Look.TEXT_DIM)], 8)
	if r.minister != null:
		people.add_child(Kit.entity("person:%d" % int(r.minister.id), r.minister.name, 15))
	if r.envoy != null:
		people.add_child(Kit.text(Kit.t("ui.delivery.envoy") + ":", 15, Look.TEXT_DIM))
		people.add_child(Kit.entity("person:%d" % int(r.envoy.id), r.envoy.name, 15))
	c.add_child(people)
	if not r.drags.is_empty():
		c.add_child(Kit.text(Kit.t("ui.delivery.why"), 15, Look.TEXT, Look.caps))
		for d in r.drags.slice(0, 6):
			var tag: Control = Kit.para(d.name, 15)
			var line := Kit.row([tag], 8)
			if d.who != null and str(d.who).begins_with("person"):
				line.add_child(Kit.entity(str(d.who), d.who_name, 14))
			line.add_child(Kit.signed_bar(float(d.value) * 2.0, 80))
			line.add_child(Kit.fixed(Kit.number(Kit.signed(d.value), Look.score(signf(d.value)), 15), 48))
			c.add_child(line)
	if r.lost != null and r.lost > 0:
		c.add_child(Kit.para(Kit.t("ui.delivery.stolen") + ": " + I18n.money(r.lost), 15, Look.RED))
	if Game.can_act():
		var law := int(r.law)
		c.add_child(Kit.flow([
			Kit.button(Kit.t("ui.delivery.unpriority" if r.priority else "ui.delivery.priority"), func() -> void: _step("expedite", {"law": law, "on": not r.priority})),
			Panels.act("politics.envoy", {"law": law}, Kit.t("ui.delivery.envoy")),
			Panels.act("politics.rollout_money", {"law": law}, Kit.t("ui.delivery.money")),
			Panels.act("politics.inspect", {"law": law}, Kit.t("ui.delivery.inspect")),
			Kit.button(Kit.t("ui.delivery.take_back" if r.local else "ui.delivery.entrust"), func() -> void: _step("entrust", {"law": law, "on": not r.local})),
		], 6))
	return Kit.card(c)

func _step(action: String, params: Dictionary) -> void:
	var r: Dictionary = await Game.act("politics." + action, params)
	if r.ok and is_inside_tree():
		reload()

func _figure(p: Dictionary, about: String, extra: Control = null) -> Control:
	var c := Kit.col(0)
	c.add_child(Kit.entity(str(p.ref), p.name, 18))
	c.add_child(Kit.para("%s · %s" % [about, Kit.t("ui.years", {"n": int(p.age)})], 14, Look.TEXT_DIM))
	if p.office != null:
		c.add_child(Kit.dim(p.office, 13))
	var line := Kit.row([Portrait.of(p, 52), c], 12)
	if extra:
		line.add_child(extra)
	return line

func _succession() -> void:
	var g: Variant = await get_data("politics.succession")
	if g == null:
		return
	if g.leader != null:
		add(_figure(g.leader, Kit.t("ui.succession.leader")))
	if g.acting != null:
		add(Kit.para(Kit.t("ui.succession.acting", {"who": g.acting.who.name if g.acting.who != null else "–"}), 16, Look.RED, Look.ui_bold))
	if g.regency != null:
		add(Kit.para(Kit.t("ui.succession.regency", {"date": I18n.date(int(g.regency.until))}), 16, Look.AMBER))
	var h: Variant = g.get("health")
	if h != null:
		section(Kit.t("ui.succession.health"))
		add(Kit.para(h.grade_name, 18, Look.TEXT, Look.serif))
		if h.ills.is_empty():
			add(Kit.dim(Kit.t("ui.succession.healthy"), 15))
		for i in h.ills:
			add(Kit.row([Kit.para(i.name, 16), Kit.bar(i.grade, Look.RED, 8, 110), Kit.text(I18n.date(int(i.since)), 14, Look.TEXT_DIM)]))
		if h.away != null:
			add(Kit.para(Kit.t("ui.succession.away", {"date": I18n.date(int(h.away))}), 15, Look.RED))
		if h.hush:
			add(Kit.para(Kit.t("ui.succession.hush"), 15, Look.AMBER))
		if h.stress != null:
			add(Kit.meter(Kit.t("ui.succession.stress"), h.stress, Look.AMBER))
		if h.hush and h.gossip != null:
			add(Kit.meter(Kit.t("ui.succession.gossip"), clampf(h.gossip, 0, 1), Look.RED))
		if Game.can_act():
			add(Kit.flow([Panels.act("people.health_statement"), Panels.act("people.leader_leave")], 6))
	section(Kit.t("ui.succession.rule"))
	add(Kit.para(g.rule_name, 17, Look.TEXT, Look.ui_bold))
	add(Kit.dim(g.rule_text, 15))
	if g.deputy != null:
		add(_figure(g.deputy, "%s: %s" % [Kit.t("ui.succession.deputy"), g.deputy_title]))
	if g.contest != null:
		section(Kit.t("ui.succession.contest"))
		add(Kit.dim(Kit.t("ui.succession.until", {"date": I18n.date(int(g.contest.until))}), 15))
		_rivals(g.contest.rivals, true)
	section(Kit.t("ui.succession.blessed"))
	if g.heir != null:
		add(_figure(g.heir, Kit.t("ui.succession.blessed")))
	else:
		add(Kit.dim(Kit.t("ui.succession.none"), 15))
	if g.get("testament") != null:
		add(_figure(g.testament, Kit.t("ui.succession.testament")))
	if g.get("clarity") != null:
		add(Kit.meter(Kit.t("ui.succession.clarity"), g.clarity, Look.GREEN if g.clarity > 0.5 else Look.RED))
	if g.has("backing"):
		add(Kit.meter(Kit.t("ui.succession.backing"), clampf(g.backing, 0, 1)))
	if Game.can_act():
		add(Kit.flow([Panels.act("politics.anoint"), Panels.act("politics.build_base"), Panels.act("politics.testament")], 6))
	if g.contest == null and not g.get("rivals", []).is_empty():
		section(Kit.t("ui.succession.rivals"))
		_rivals(g.rivals, false)

func _rivals(list: Array, live: bool) -> void:
	for r in list:
		if r.who == null:
			continue
		var side := Kit.row([Kit.bar(clampf(r.force, 0, 1), Look.BLUE, 9, 90)], 8)
		side.size_flags_horizontal = Control.SIZE_SHRINK_END
		if live and Game.can_act():
			side.add_child(Panels.act("politics.back_rival", {"person": r.who.ref}, Kit.t("ui.succession.back")))
		add(_figure(r.who, r.base_name, side))
