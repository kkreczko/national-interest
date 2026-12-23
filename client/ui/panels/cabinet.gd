extends PanelBase

func title() -> String:
	return Kit.t("panel.cabinet")

func tabs() -> Array:
	return ["government", "delegation", "pillars", "pledges", "assessment"] if Game.sees(Game.me()) else ["government", "assessment"]

func fill(t: String) -> void:
	match t:
		"government": await _government()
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
		add(Kit.para(Kit.t("ui.emergency", {"date": I18n.date(int(g.emergency))}), 15, Look.OCHRE))
	if not g.coalition.is_empty():
		add(Kit.row([Kit.text(Kit.t("ui.coalition"), 15, Look.CHALK_DIM), Kit.flow(g.coalition.map(Panels.party_tag), 12), Kit.number("%d / %d" % [int(g.seats), int(g.seats_total)])]))
	section(Kit.t("ui.offices"))
	var actions := Kit.flow([Panels.act("politics.address"), Panels.act("politics.appoint"), Panels.act("politics.confidence_vote"), Panels.act("politics.early_election"), Panels.act("politics.emergency"), Panels.act("politics.rig")], 6)
	for o in g.offices:
		var who: Variant = o.person
		var line := Kit.row([Kit.fixed(Kit.text(o.name, 15, Look.CHALK_DIM), 178)])
		if who == null:
			line.add_child(Kit.wide(Kit.text(Kit.t("ui.vacant"), 15, Look.OCHRE)))
		else:
			line.add_child(Kit.wide(Kit.entity("person:%d" % int(who.id), who.name)))
		line.add_child(Kit.fixed(Panels.party_tag(o.party) if o.party != null else Kit.fill(), 62))
		if o.has("competence"):
			var c := Kit.bar(o.competence, Look.STEEL, 8, 54)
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
		add(Kit.card(Kit.para(Kit.t("ui.plot", {"who": Kit.t("pillar." + g.plot.pillar), "date": I18n.date(int(g.plot.since)), "known": I18n.percent(g.plot.known, 0)}), 16, Look.CINNABAR.lightened(0.25))))
	add(Kit.reasons(g.coup_parts))
	section(Kit.t("ui.pillars"))
	for p in g.pillars:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.text(p.name, 17, Look.CHALK, Look.ui_bold)), Panels.act("politics.favor", {"pillar": p.id}, Kit.t("ui.favor")), Panels.act("politics.purge", {"pillar": p.id}, Kit.t("ui.purge"))]))
		c.add_child(Kit.meter(Kit.t("trait.loyalty"), p.loyalty, Look.MOSS if p.loyalty > 0.5 else Look.CINNABAR))
		c.add_child(Kit.meter(Kit.t("ui.power"), p.power))
		c.add_child(Kit.reasons(p.why))
		add(Kit.card(c))
	section(Kit.t("ui.grievances"))
	for x in g.grievances:
		add(Kit.meter(x.name, x.value, Look.CINNABAR))

func _pledges() -> void:
	var g: Variant = await get_data("politics.government")
	if g == null or not g.has("pledges"):
		return
	if g.pledges.is_empty():
		add(Kit.dim(Kit.t("ui.no_pledges"), 15))
	for p in g.pledges:
		var state := Kit.t("ui.pledge.open") if p.kept == null else (Kit.t("ui.pledge.kept") if p.kept else Kit.t("ui.pledge.broken"))
		add(Kit.card(Kit.row([Panels.party_tag(p.to) if p.to != null else Kit.text(Kit.t("ui.voters")), Kit.para(p.text), Kit.text(state + ("\n" + I18n.date(int(p.due)) if p.due != null else ""), 14, Look.CHALK_DIM)])))

func _assessment() -> void:
	var g: Variant = await get_data("politics.assessment")
	if g == null:
		return
	add(Kit.row([Kit.text(I18n.num(g.score, 0), 54, Look.score((g.score - 50) / 40.0), Look.serif_bold), Kit.para(g.verdict, 16, Look.CHALK, Look.serif)], 18))
	if g.edited:
		add(Kit.dim(Kit.t("ui.edited")))
	for x in g.grades:
		var c := Kit.col(2)
		c.add_child(Kit.row([Kit.wide(Kit.text(x.name)), Kit.bar(x.value / 100.0, Look.STEEL, 8, 130), Kit.number(I18n.num(x.value, 0))]))
		c.add_child(Kit.dim(x.text))
		add(c)
