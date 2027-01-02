class_name OrderPage
extends RefCounted

static func succession(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.succession")
	if g == null:
		return
	var chain := HBoxContainer.new()
	chain.add_theme_constant_override("separation", 10)
	var links: Array = []
	if g.leader != null:
		links.append([g.leader, Kit.t("ui.succession.leader"), "leader_health"])
	if g.deputy != null:
		links.append([g.deputy, "%s: %s" % [Kit.t("ui.succession.deputy"), g.deputy_title], "succession_rule"])
	if g.heir != null:
		links.append([g.heir, Kit.t("ui.succession.blessed"), "heir"])
	for i in links.size():
		if i > 0:
			var way := Sign.of("onward", 22, Look.TEXT_DIM)
			way.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			chain.add_child(_pad(way, 32))
		chain.add_child(_link(links[i][0], links[i][1], links[i][2]))
	p.add(chain)
	if g.acting != null:
		p.add(MajorityPage._alarm(Kit.t("ui.succession.acting", {"who": g.acting.who.name if g.acting.who != null else "–"}), "acting." + str(g.acting.title)))
	if g.regency != null:
		p.add(MajorityPage._alarm(Kit.t("ui.succession.regency", {"date": I18n.date(int(g.regency.until))}), "regency"))
	p.section(Poster.capital(str(g.rule_name)), "succession_rule/" + str(g.rule))
	p.add(Kit.para(str(g.rule_text), 15, Look.TEXT_DIM))
	if g.get("clarity") != null:
		p.add(Poster.share(Kit.t("ui.succession.clarity"), g.clarity, Look.TEXT if g.clarity > 0.5 else Look.fill(Look.RED), "succession_clarity"))
	if g.heir != null and g.has("backing"):
		p.add(Poster.share(Kit.t("ui.succession.backing"), clampf(g.backing, 0, 1), Look.TEXT, "succession_backing"))
	if g.heir == null:
		p.add(Cards.attach(Kit.para("%s: %s" % [Kit.t("ui.succession.blessed"), Kit.t("ui.succession.none").left(1).to_lower() + Kit.t("ui.succession.none").substr(1)], 15), "heir"))
	if g.get("testament") != null:
		p.add(_one(g.testament, Kit.t("ui.succession.testament"), "testament", null))
	if Game.can_act():
		p.offer([Panels.act("politics.anoint"), Panels.act("politics.build_base"), Panels.act("politics.testament")])
	if g.get("health") != null:
		_health(p, g.health)
	var live: bool = g.contest != null
	var rivals: Array = g.contest.rivals if live else g.get("rivals", [])
	if rivals.is_empty():
		return
	p.section(Kit.t("ui.succession.contest" if live else "ui.succession.rivals"), "contest")
	if live:
		p.add(Cards.attach(Kit.dim(Kit.t("ui.succession.until", {"date": I18n.date(int(g.contest.until))}), 15), "contest"))
	p.add(Poster.note(Kit.t("shell.succession.force")))
	for r in rivals:
		if r.who == null:
			continue
		var side := Kit.row([Cards.attach(ScaleBar.of([[clampf(r.force, 0, 1), Book.ink("state")]], 1.0, [], 14.0), "rival_force/" + str(r.who.ref).get_slice(":", 1))], 10)
		p.add(p.pick(_one(r.who, str(r.base_name), "rival." + str(r.base), side), str(r.who.ref), str(r.who.name), [Panels.act("politics.back_rival", {"person": r.who.ref}, Kit.t("ui.succession.back"))] if live and Game.can_act() else []))

static func _pad(c: Control, above: int) -> Control:
	var m := MarginContainer.new()
	m.add_theme_constant_override("margin_top", above)
	m.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	m.add_child(c)
	return m

static func _link(who: Dictionary, about: String, topic: String) -> Control:
	var c := Kit.col(2)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	c.add_child(Posts.face(who, 88))
	c.add_child(Kit.gap(2))
	c.add_child(Cards.attach(Kit.para(about, 13, Look.TEXT_DIM), topic))
	c.add_child(Kit.entity(str(who.ref), str(who.name), 18))
	c.add_child(Cards.skip(Kit.dim("%s%s" % [str(who.office) + ", " if who.office != null else "", Kit.t("ui.years", {"n": int(who.age)})], 13)))
	return c

static func _one(who: Dictionary, about: String, topic: String, side: Variant) -> Control:
	var c := Kit.col(0)
	c.add_child(Kit.entity(str(who.ref), str(who.name), 17))
	c.add_child(Cards.attach(Kit.para("%s · %s" % [str(who.office) if who.office != null else about, Kit.t("ui.years", {"n": int(who.age)})], 13, Look.TEXT_DIM), topic))
	var r := Kit.row([Posts.face(who, 48), Kit.wide(c, 1.3)], 12)
	if side != null:
		side.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		r.add_child(Kit.wide(side))
	return r

static func _health(p: PanelBase, h: Dictionary) -> void:
	p.section(Kit.t("ui.succession.health"), "leader_health")
	var words := Kit.col(0)
	words.add_child(Kit.para(Poster.capital(str(h.grade_name)), 18, Look.TEXT, Look.ui_bold))
	if h.ills.is_empty():
		words.add_child(Kit.para(Kit.t("ui.succession.healthy"), 15, Look.TEXT_DIM))
	p.add(Cards.attach(Kit.row([Sign.of("heart", 34, Look.TEXT if h.ills.is_empty() else Look.fill(Look.RED)), Kit.wide(words)], 12), "leader_health"))
	for i in h.ills:
		p.add(Cards.attach(Poster.line("%s, %s" % [i.name, I18n.date(int(i.since))], ScaleBar.of([[float(i.grade), Look.fill(Look.RED)]], 1.0, [], 14.0)), "illness." + str(i.id)))
	if h.away != null:
		p.add(MajorityPage._alarm(Kit.t("ui.succession.away", {"date": I18n.date(int(h.away))}), "leader_health"))
	if h.stress != null:
		p.add(Poster.share(Kit.t("ui.succession.stress"), h.stress, Look.TEXT_DIM, "leader_stress"))
	if h.hush:
		p.add(Cards.attach(Kit.para(Kit.t("ui.succession.hush"), 15, Look.TEXT, Look.ui_medium), "gossip"))
		if h.gossip != null:
			p.add(Poster.share(Kit.t("ui.succession.gossip"), clampf(h.gossip, 0, 1), Look.fill(Look.RED), "gossip"))
	if Game.can_act():
		p.offer([Panels.act("people.health_statement"), Panels.act("people.leader_leave")])

static func pillars(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.pillars")
	if g == null:
		return
	p.add(Poster.lead(I18n.percent(g.coup_risk, 1), Kit.t("shell.pillars.lead"), 0, -1, "coup_risk"))
	if g.plot != null:
		p.add(MajorityPage._alarm(Kit.t("ui.plot", {"who": Kit.t("pillar." + g.plot.pillar), "date": I18n.date(int(g.plot.since)), "known": I18n.percent(g.plot.known, 0)}), "plot"))
	var under := HBoxContainer.new()
	under.add_theme_constant_override("separation", 0)
	for x in g.pillars:
		var c := Kit.col(0)
		c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		c.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		var name := Kit.para(Poster.capital(str(x.name)), 15, Look.TEXT, Look.ui_bold)
		var loyal := Kit.para(Kit.t("shell.pillars.loyal", {"p": I18n.percent(x.loyalty, 0)}), 13, Look.TEXT if x.loyalty >= 0.5 else Look.RED)
		var strong := Kit.para(Kit.t("shell.pillars.strong", {"p": I18n.percent(x.power, 0)}), 13, Look.TEXT_DIM)
		for l: Label in [name, loyal, strong]:
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		c.add_child(Cards.attach(name, "pillar." + str(x.id)))
		c.add_child(Cards.attach(loyal, "pillar_loyalty/" + str(x.id)))
		c.add_child(Cards.attach(strong, "pillar_power/" + str(x.id)))
		under.add_child(c)
	var front := Kit.col(6)
	front.add_child(Cards.skip(Colonnade.of(g.pillars)))
	front.add_child(under)
	p.add(front)
	p.add(Poster.note(Kit.t("shell.pillars.reading")))
	for x in g.pillars:
		p.section(Poster.capital(str(x.name)), "pillar." + str(x.id))
		var why := Kit.col(4)
		for y in x.why.slice(0, 4):
			var r := Poster.reason(Poster.capital(str(y.text)), float(y.value))
			if r != null:
				why.add_child(r)
		if why.get_child_count() == 0:
			why.add_child(Kit.dim(Kit.t("shell.pillars.still"), 15))
		Cards.attach(why, "pillar_loyalty/" + str(x.id))
		p.add(p.pick(why, "pillar:%s" % x.id, str(x.name), [Panels.act("politics.favor", {"pillar": x.id}, Kit.t("ui.favor")), Panels.act("politics.purge", {"pillar": x.id}, Kit.t("ui.purge"))] if Game.can_act() else []))
	p.section(Kit.t("shell.pillars.coup"), "coup_risk")
	var reach := Pull.most(g.coup_parts.map(func(x: Dictionary) -> float: return float(x.value)))
	for x in g.coup_parts:
		p.add(Poster.apart(Poster.capital(str(x.text)), Pull.of(float(x.value), reach, -1), Kit.signed(float(x.value)), "coup_risk"))
	p.add(Poster.share(Kit.t("ui.revolt"), g.revolt, Look.fill(Look.RED), "revolt"))
	var sore: Array = g.grievances.filter(func(x: Dictionary) -> bool: return float(x.value) >= 0.005)
	p.section(Kit.t("ui.grievances"), "grievance")
	if sore.is_empty():
		p.add(Kit.dim(Kit.t("shell.pillars.calm"), 15))
	sore.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) > float(b.value))
	for x in sore:
		p.add(Poster.marked(Emblems.of(Emblems.GROUPS, x.group, "man"), Poster.share(Poster.capital(str(x.name)), x.value, Look.fill(Look.RED), "grievance/" + str(x.group)), 26.0))

static func pledges(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.government")
	if g == null or not g.has("pledges"):
		return
	var kept: int = g.pledges.filter(func(x: Dictionary) -> bool: return x.kept != null and bool(x.kept)).size()
	var broken: int = g.pledges.filter(func(x: Dictionary) -> bool: return x.kept != null and not bool(x.kept)).size()
	var open: int = g.pledges.size() - kept - broken
	p.add(Poster.lead(str(open), I18n.count("shell.pledges.lead", open) if not g.pledges.is_empty() else Kit.t("ui.no_pledges"), 0, 0, "pledge"))
	if g.pledges.is_empty():
		return
	p.add(Cards.attach(Count.of([["hand", Look.GREEN, kept], ["hand", Look.fill(Look.RED), broken], ["hand", Look.TEXT, open]], 34.0, 40.0), "pledge"))
	p.add(Poster.note(Kit.t("shell.pledges.count", {"kept": kept, "broken": broken})))
	var order: Array = g.pledges.duplicate()
	var place := {}
	for i in order.size():
		place[order[i]] = i
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return (0 if a.kept == null else 1) < (0 if b.kept == null else 1))
	var item := str(p.args.get("item", ""))
	var asked := int(item.get_slice(":", 1)) if item.begins_with("pledge:") else -1
	var mark: Control = null
	for x in order:
		var tone: Color = Look.TEXT if x.kept == null else Look.GREEN if x.kept else Look.RED
		var words := Kit.col(1)
		words.add_child(Kit.para(Poster.capital(str(x.text)), 16, Look.TEXT, Look.ui_medium))
		var to: String = str(x.who.name) if x.get("who") != null else str(x.to.name) if x.to != null else Kit.t("ui.voters")
		words.add_child(Kit.dim(Kit.t("shell.pledges.to", {"who": to}) + (" · " + I18n.date(int(x.due)) if x.due != null else ""), 13))
		var state := Kit.text(Kit.t("ui.pledge.open") if x.kept == null else Kit.t("ui.pledge.kept" if x.kept else "ui.pledge.broken"), 15, tone, Look.ui_bold)
		state.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		p.add(Cards.attach(Kit.card(Kit.row([Sign.of("hand", 30, Look.TEXT if x.kept == null else Look.GREEN if x.kept else Look.fill(Look.RED)), Kit.wide(words), state], 14)), "pledge"))
		if place[x] == asked:
			mark = p.body.get_child(-1)
	if mark != null:
		p.args.erase("item")
		p.show_at(mark)

static func assessment(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.assessment")
	if g == null:
		return
	p.add(Poster.lead(I18n.num(g.score, 0), Kit.t("shell.assessment.lead"), 0, 1, "assessment"))
	p.add(Kit.para(str(g.verdict).get_slice(". ", 1) + ".", 16))
	if g.edited:
		p.add(Kit.dim(Kit.t("ui.edited")))
	p.section(Kit.t("shell.assessment.grades"), "assessment")
	p.add(Poster.note(Kit.t("shell.assessment.middle")))
	var order: Array = g.grades.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) > float(b.value))
	for x in order:
		var c := Kit.col(1)
		c.add_child(Poster.line(Poster.capital(str(x.name)), Pull.of(float(x.value) - 50.0, 50.0), I18n.num(x.value, 0)))
		c.add_child(Kit.dim(str(x.text), 14))
		p.add(Cards.attach(c, "grade/" + str(x.id)))
	var h: Variant = await p.get_data("crisis.history")
	if h == null or h.past.is_empty():
		return
	p.section(Kit.t("ui.crisis.past"), "crisis_reputation")
	var soft := float(h.precedent)
	p.add(Cards.attach(Poster.line(Kit.t("ui.crisis.reputation"), Pull.of(-soft, 1.0, 0)), "crisis_reputation"))
	p.add(Kit.dim(Kit.t("ui.crisis.reputation_" + ("soft" if soft > 0.15 else ("firm" if soft < -0.15 else "even"))), 15))
	for x in h.past:
		var words := Kit.col(0)
		words.add_child(Kit.para(str(x.ending_name), 16, Look.TEXT, Look.ui_medium))
		words.add_child(Kit.dim("%s · %s" % [x.title, I18n.date(int(x.date))], 13))
		p.add(Cards.attach(Kit.row([Sign.of("siren", 26, Look.TEXT_DIM), Kit.wide(words)], 12), "crisis_reputation"))
