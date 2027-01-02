class_name MandatePage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var now := p.serial()
	var g: Variant = await p.get_data("politics.mandate")
	if now != p.serial():
		return
	if g == null:
		p.add(Kit.dim(Kit.t("ui.majority.none"), 15))
		return
	p.add(Poster.lead("%d / %d" % [int(g.seats), int(g.seats_total)], Kit.t("shell.majority.lead", {"n": int(g.majority)}), 0, 1, "coalition"))
	if g.forming != null:
		p.add(MajorityPage.to_talks())
	_story(p, g)
	var lead: Dictionary = g.parties.filter(func(x: Dictionary) -> bool: return x.lead)[0]
	p.section(Kit.t("ui.mandate.voters", {"party": lead.party.name}), "pledge")
	if g.voters.is_empty():
		p.add(Kit.dim(Kit.t("ui.mandate.voters.none"), 15))
	else:
		p.add(Poster.note(Kit.t("ui.mandate.voters.about")))
	for x in g.voters:
		p.add(_demand(p, x, g))
	p.section(Kit.t("ui.mandate.parties"), "coalition")
	for x in g.parties:
		p.add(_party(p, x, g))
	if g.before != null:
		p.section(Kit.t("ui.mandate.undo"), "law")
		p.add(Poster.note(Kit.t("ui.mandate.undo.about" if not g.undo.is_empty() else "ui.mandate.undo.none", {"party": lead.party.name})))
		for x in g.undo:
			p.add(_undo(p, x, g))
	if not g.out.is_empty():
		p.section(Kit.t("ui.mandate.out"), "censure")
		for x in g.out:
			p.add(_out(x, g))
	var ways: Array = [Cards.skip(Kit.button(Kit.t("ui.inbox.room.coalition"), func() -> void: Game.open_panel.emit("cabinet", {"tab": "majority"})))]
	if Game.can_act():
		ways.append(Panels.act("politics.coalition"))
	p.offer(ways)

static func _story(p: PanelBase, g: Dictionary) -> void:
	var lead: Dictionary = g.parties.filter(func(x: Dictionary) -> bool: return x.lead)[0]
	p.add(Cards.attach(Kit.para(Kit.t("ui.mandate.head", {"leader": g.leader, "party": lead.party.name, "date": I18n.date(int(g.since))}), 20, Look.TEXT, Look.ui_medium), "tenure"))
	if g.before != null:
		p.add(Kit.para(Kit.t("ui.mandate.before", {"leader": g.before.leader, "why": g.before.fall if g.before.fall != null else ""}), 16))
		p.add(Kit.row([Kit.dim(Kit.t("ui.mandate.then"), 14), Kit.flow(g.before.parties.map(func(x: Dictionary) -> Control: return MajorityPage._party(x)), 12)], 12))
	if g.passed:
		p.add(Kit.para(Kit.t("ui.mandate.you"), 16, Look.TEXT_DIM))

static func _count(n: Dictionary, g: Dictionary) -> Control:
	var tone := Look.GREEN if n.passes else Look.fill(Look.RED)
	var bar := ScaleBar.of([[n.yes, tone]], float(g.seats_total), [float(n.needed)], 12.0)
	bar.custom_minimum_size.x = 160
	var c := Kit.col(2)
	c.add_child(Kit.row([Kit.text(Kit.t("ui.mandate.count", {"yes": int(n.yes), "needed": int(n.needed)}), 14, Look.TEXT, Look.ui_medium), Kit.wide(bar)], 10))
	if not n.against.is_empty():
		c.add_child(Kit.dim(Kit.t("ui.mandate.against", {"list": ", ".join(n.against.map(func(x: Dictionary) -> String: return str(x.name)))}), 13))
	return Cards.attach(c, "majority")

static func _of(ops: Variant, other: String) -> String:
	for o in ops if ops is Array else []:
		if o.op == "set_policy":
			return "policy." + str(o.policy)
	return other

static func _demand(p: PanelBase, x: Dictionary, g: Dictionary) -> Control:
	var c := Kit.col(4)
	c.add_child(Cards.attach(Kit.para(Poster.capital(str(x.text)), 16, Look.TEXT if x.get("kept") == null else Look.TEXT_DIM, Look.ui_medium), _of(x.get("ops"), "pledge")))
	if x.get("kept") != null:
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.pledge.kept" if x.kept else "ui.pledge.broken"), 14), "pledge"))
	elif x.has("due"):
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.mandate.due", {"date": I18n.date(int(x.due))}), 14), "pledge"))
	if x.has("count"):
		c.add_child(_count(x.count, g))
	var state: Variant = x.get("kept")
	var r := Kit.row([Poster.top(Sign.of("hand" if x.has("due") else "speech", 24, Look.TEXT if state == null else Look.GREEN if state else Look.fill(Look.RED))), Kit.wide(c)], 14)
	return p.pick(r, "demand:" + str(x.text), str(x.text), [{"id": "", "title": Kit.t("ui.mandate.draft"), "text": Kit.t("shell.mandate.drafts"), "run": func() -> void: Game.open_panel.emit("law", {"tab": "new_law", "ops": x.ops, "title": x.title})}] if x.has("ops") and Game.can_act() else [])

static func _party(p: PanelBase, x: Dictionary, g: Dictionary) -> Control:
	var c := Kit.col(10)
	var role: String = "lead" if x.lead else "partner" if x.inside else "backer"
	c.add_child(Kit.row([AssemblyPage.block(x.party), Kit.wide(Kit.term(str(x.party.name), str(x.party.ref), 18, Look.TEXT, Look.ui_bold)), Cards.attach(Kit.text(Kit.t("shell.majority.seats", {"n": int(x.seats)}) + " · " + Kit.t("ui.mandate.role." + role), 15, Look.TEXT_DIM), str(x.party.ref))], 10))
	if x.has("pull"):
		c.add_child(_pull(x, g))
	elif x.lead:
		c.add_child(Kit.para(Kit.t("ui.mandate.lead"), 15, Look.TEXT_DIM))
	else:
		c.add_child(Kit.para(Kit.t("ui.mandate.backer"), 15, Look.TEXT_DIM))
	if not x.owed.is_empty():
		c.add_child(Cards.attach(Kit.text(Kit.t("ui.mandate.owed"), 14, Look.TEXT_DIM), "pledge"))
		for y in x.owed:
			c.add_child(_demand(p, y, g))
	if not x.wishes.is_empty():
		c.add_child(Cards.attach(Kit.text(Kit.t("ui.mandate.wishes"), 14, Look.TEXT_DIM), str(x.party.ref)))
		for y in x.wishes:
			c.add_child(_demand(p, y, g))
	return Kit.card(c)

static func _pull(x: Dictionary, g: Dictionary) -> Control:
	var tone := Look.lift(Color(str(x.party.color)), Look.SHEET)
	var c := Kit.col(4)
	c.add_child(Kit.row([Kit.text(Kit.t("shell.majority.stay"), 13, Look.TEXT_DIM), ScaleBar.of([[0.5 + 0.5 * float(x.pull), tone]], 1.0, [0.5], 14.0), Kit.text(Kit.t("shell.majority.leave"), 13, Look.TEXT_DIM)], 10))
	var words := Kit.t("ui.mandate.pull.leaves" if x.pull > 0 else "ui.mandate.pull.stays")
	if x.broken_pull != null:
		words += " " + Kit.t("ui.mandate.broken.leaves" if x.broken_pull > 0 else "ui.mandate.broken.stays")
	words += " " + Kit.t("ui.mandate.without.falls" if int(x.without) < int(g.majority) else "ui.mandate.without.holds", {"n": int(x.without), "need": int(g.majority)})
	c.add_child(Kit.para(words, 15))
	if int(x.kept) + int(x.broken) > 0:
		c.add_child(Kit.dim(Kit.t("ui.majority.word", {"kept": int(x.kept), "broken": int(x.broken)}), 13))
	return Cards.attach(c, "partner_case/" + str(int(x.party.id)))

static func _undo(p: PanelBase, x: Dictionary, g: Dictionary) -> Control:
	var c := Kit.col(4)
	c.add_child(Cards.attach(Kit.para(str(x.title), 16, Look.TEXT, Look.ui_bold), "law/%d" % int(x.id)))
	for s in x.changes:
		c.add_child(Cards.attach(Kit.para(Poster.capital(str(s)), 14, Look.TEXT_DIM), "law/%d" % int(x.id)))
	c.add_child(Cards.attach(Kit.dim(Kit.t("ui.mandate.undo.by", {"date": I18n.date(int(x.date)), "list": ", ".join(x["for"].map(func(y: Dictionary) -> String: return str(y.name)))}), 13), "law/%d" % int(x.id)))
	c.add_child(_count(x.count, g))
	var r := Kit.row([Poster.top(Sign.of("paper", 26, Look.TEXT)), Kit.wide(c)], 14)
	return p.pick(r, "law:%d" % int(x.id), str(x.title), [Panels.act("politics.repeal", {"law": int(x.id)}, Kit.t("ui.repeal"))] if Game.can_act() else [])

static func _out(x: Dictionary, g: Dictionary) -> Control:
	var c := Kit.col(8)
	c.add_child(Kit.row([AssemblyPage.block(x.party), Kit.wide(Kit.term(str(x.party.name), str(x.party.ref), 18, Look.TEXT, Look.ui_bold)), Cards.attach(Kit.text(Kit.t("ui.mandate.out.seats", {"n": int(x.seats), "polls": I18n.percent(x.polls, 0), "vote": I18n.percent(x.vote, 0)}), 15, Look.TEXT_DIM), str(x.party.ref))], 10))
	var said := []
	if x.heads:
		said.append(Kit.t("ui.mandate.out.heads"))
	if x.backs:
		said.append(Kit.t("ui.mandate.out.backs"))
	elif x.side != null:
		said.append(Kit.t("ui.mandate.out.side." + ("against" if x.side < 0 else "for" if x.side > 0 else "away")))
	if g.motion != null:
		said.append(Kit.t("ui.mandate.out.signs" if x.signs else "ui.mandate.out.short", {"n": int(g.motion.signatures)}))
	if int(x.motions) > 0:
		said.append(I18n.count("ui.mandate.out.motions", int(x.motions), {"n": int(x.motions)}))
	if not said.is_empty():
		c.add_child(Cards.attach(Kit.para(" ".join(said), 15), "censure/" + str(int(x.party.id))))
	if x.why != null and not x.why.is_empty():
		var two := GridContainer.new()
		two.columns = 2
		two.add_theme_constant_override("h_separation", 18)
		two.add_theme_constant_override("v_separation", 4)
		for y in x.why:
			var r := Poster.reason(Poster.capital(str(y.text)), -float(y.value))
			if r:
				two.add_child(r)
		c.add_child(Cards.attach(two, "censure/" + str(int(x.party.id))))
	for b in x.bills:
		c.add_child(Kit.row([Sign.of("paper", 18, Look.TEXT_DIM), Kit.wide(PageCards.give(Kit.para(Kit.t("ui.mandate.out.bill", {"title": b.title}), 14), "mandate.bill", str(int(b.id)), null, "", {"kind": "term", "facts": [PageCards.said("mover", str(x.party.name), str(x.party.ref))]}, {"who": str(b.title)}))], 8))
	for b in x.inquiries:
		c.add_child(Kit.row([Sign.of("eye", 18, Look.TEXT_DIM), Kit.wide(Cards.attach(Kit.para(Kit.t("ui.mandate.out.inquiry", {"who": b.who, "title": b.title}), 14), "inquiry"))], 8))
	return Kit.card(c)

static func felt(list: Array) -> Control:
	var c := Kit.col(8)
	for x in list:
		var words := []
		for s in x.keeps:
			words.append(Kit.t("ui.mandate.felt.keeps", {"what": s}))
		for s in x.breaks:
			words.append(Kit.t("ui.mandate.felt.breaks", {"what": s}))
		if x.party == null:
			c.add_child(Kit.row([Kit.fixed(Kit.text(Kit.t("ui.mandate.felt.voters"), 15, Look.TEXT, Look.ui_medium), 150), Kit.wide(Kit.para(" ".join(words), 15))], 12))
			continue
		var step := float(x.after) - float(x.now)
		var way := "leaves" if x.after > 0 and x.now <= 0 else "wants" if x.after > 0 else "calmer" if x.now > 0 else "nearer" if step > 0.005 else "further" if step < -0.005 else "same"
		words.push_front(Kit.t("ui.mandate.felt." + way))
		var tone := Look.lift(Color(str(x.party.color)), Look.SHEET)
		var bar := ScaleBar.of([[0.5 + 0.5 * float(x.after), tone]], 1.0, [0.5, 0.5 + 0.5 * float(x.now)], 12.0)
		bar.custom_minimum_size.x = 140
		c.add_child(Cards.attach(Kit.row([Kit.fixed(MajorityPage._party(x.party), 150), Poster.top(bar), Kit.wide(Kit.para(" ".join(words), 15))], 12), "partner_case/" + str(int(x.party.id))))
	return c
