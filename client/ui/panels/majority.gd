class_name Majority
extends RefCounted

static func fill(p: PanelBase) -> void:
	var now := p.serial()
	var g: Variant = await p.get_data("politics.tenure")
	if g == null:
		if now == p.serial():
			p.add(Kit.dim(Kit.t("ui.majority.none"), 15))
		return
	if g.bench != null:
		_bench(p, g)
	p.add(Kit.flow([
		Kit.stat(Kit.t("ui.coalition"), "%d / %d" % [int(g.seats), int(g.seats_total)], Look.score(1.0 if g.seats >= g.majority else -1.0), "", "coalition"),
		Kit.stat(Kit.t("ui.majority.needed"), str(int(g.majority)), Look.TEXT, "", "majority"),
	], 28))
	p.add(Cards.attach(Kit.para(str(g.type_name).left(1).to_upper() + str(g.type_name).substr(1), 16), "tenure"))
	if g.budget.rolled:
		p.add(Cards.attach(Kit.para(Kit.t("ui.majority.rolled", {"date": I18n.date(int(g.budget.next))}), 16, Look.RED), "rolled_budget"))
	if g.motion != null:
		var m: Dictionary = g.motion
		p.add(Cards.attach(Kit.card(Kit.para(Kit.t("ui.majority.motion", {"what": m.name, "date": I18n.date(int(m.due))}) + (" " + Kit.t("ui.majority.motion_by", {"party": m.by.name}) if m.by != null else ""), 17, Look.AMBER, Look.ui_bold)), "censure"))
	if not g.partners.is_empty():
		p.section(Kit.t("ui.majority.partners"), "partner_case")
		for x in g.partners:
			p.add(_partner(x))
	if g.count != null:
		_count(p, g)
	p.section(Kit.t("ui.majority.rules"), "tenure")
	for r in g.rules:
		p.add(Kit.para(str(r), 15, Look.TEXT_DIM))
	if Game.sees(Game.me()) and g.bench == null:
		p.add(Kit.flow([Panels.act("politics.coalition"), Panels.act("politics.confidence_vote"), Panels.act("politics.early_election")] + ([Panels.act("politics.opposition", {"on": true}, Kit.t("ui.majority.go"))] if g.mine != null else []), 6))
	if not g.past.is_empty():
		p.section(Kit.t("ui.majority.past"), "censure")
		for x in g.past:
			p.add(Cards.attach(Kit.row([Kit.wide(Kit.para(str(x.name), 15)), Kit.text("%d : %d" % [int(x.support), int(x.against)], 15, Look.RED if x.fell else Look.TEXT), Kit.dim(I18n.date(int(x.date)), 14)], 10), "censure"))

static func _bench(p: PanelBase, g: Dictionary) -> void:
	p.add(Kit.row([Kit.wide(Kit.para(Kit.t("ui.majority.bench"), 17, Look.TEXT, Look.ui_bold)), Panels.party_tag(g.bench)]))
	p.add(Kit.meter(Kit.t("ui.majority.voice"), float(g.voice) / 100.0, Look.BLUE, "", "opposition_voice"))
	p.add(Kit.flow([Panels.act("politics.motion"), Panels.act("politics.rally"), Panels.act("politics.opposition", {"on": false}, Kit.t("ui.majority.back"))], 6))

static func _partner(x: Dictionary) -> Control:
	var c := Kit.col(5)
	var pull := 0.5 + 0.5 * float(x.value)
	var topic := "partner_case/" + str(int(x.party.id))
	c.add_child(Kit.row([Kit.wide(Panels.party_tag(x.party)), Cards.attach(Kit.text(Kit.t("ui.majority.leaves") if x.value > 0 else Kit.t("ui.majority.stays"), 15, Look.RED if x.value > 0 else Look.GREEN, Look.ui_bold), topic)], 10))
	c.add_child(Kit.meter(Kit.t("ui.majority.pull"), pull, Look.RED if x.value > 0 else Look.AMBER, "", topic))
	c.add_child(Cards.attach(Kit.reasons(x.why, 1.0, "", true), topic))
	c.add_child(Cards.attach(Kit.dim(Kit.t("ui.majority.word", {"kept": int(x.kept), "broken": int(x.broken)}), 14), "pledge"))
	return Kit.card(c)

static func _count(p: PanelBase, g: Dictionary) -> void:
	var n: Dictionary = g.count
	p.section(Kit.t("ui.majority.count"), "censure")
	p.add(Cards.attach(Kit.para(Kit.t("ui.majority.forecast", {"against": int(n.against), "support": int(n.support), "away": int(n.away), "needed": int(n.needed)}), 16, Look.RED if n.falls else Look.TEXT), "censure"))
	if g.rival != null:
		p.add(Kit.row([Kit.term(Kit.t("ui.majority.rival"), "censure", 15, Look.TEXT_DIM), Kit.flow(g.rival.map(Panels.party_tag), 10)]))
	for v in n.voters:
		var topic := "censure/" + str(int(v.party.id))
		var word := Kit.t("ui.majority.side_" + ("against" if v.side < 0 else ("for" if v.side > 0 else "away")))
		var line := Kit.row([Kit.fixed(Panels.party_tag(v.party), 90), Cards.attach(Kit.number(str(int(v.seats)), Look.TEXT, 15), topic), Kit.wide(Cards.attach(Kit.text(word, 15, Look.RED if v.side < 0 else (Look.GREEN if v.side > 0 else Look.TEXT_DIM)), topic)), Cards.attach(Kit.signed_bar(clampf(-float(v.lean), -1.0, 1.0), 90), topic)], 10)
		if g.bench != null and int(v.party.id) != int(g.bench.id):
			line.add_child(Panels.act("politics.accord", {"party": str(v.party.ref)}, Kit.t("ui.majority.accord")))
		p.add(line)
		if v.get("backing") != null:
			p.add(Cards.attach(Kit.dim(Kit.t("ui.majority.backing_ends" if v.backing.notice != null else "ui.majority.backing", {"open": int(v.backing.open), "kept": int(v.backing.kept), "broken": int(v.backing.broken)}), 14), "pledge"))
