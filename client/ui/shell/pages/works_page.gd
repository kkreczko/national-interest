class_name WorksPage
extends RefCounted

const DESKS := {"tax": "coins", "customs": "gate", "police": "shield", "courts": "scales", "ministries": "state", "regions": "pin", "tenders": "paper"}

static func delivery(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.rollouts")
	if g == null:
		return
	await Posts.learn()
	var ink := Book.ink("state")
	p.add(Poster.lead(I18n.percent(g.capacity, 0), Kit.t("shell.delivery.lead", {"grade": str(g.grade_name).left(1).to_lower() + str(g.grade_name).substr(1)}), 0, 1, "capacity"))
	p.add(Kit.para(Kit.t("ui.delivery.about"), 15, Look.TEXT_DIM))
	p.section(Kit.t("ui.delivery.list"))
	var list: Array = g.get("list", [])
	if list.is_empty():
		p.add(Kit.dim(Kit.t("ui.delivery.none"), 15))
	elif list.any(func(r: Dictionary) -> bool: return float(r.ceiling) < 0.97):
		p.add(Poster.note(Kit.t("shell.delivery.mark")))
	for r in list:
		p.add(_decision(p, r, ink))
	p.section(Kit.t("ui.delivery.parts"), "capacity")
	var reach := Pull.most(g.parts.map(func(x: Dictionary) -> float: return float(x.value)))
	for x in g.parts:
		p.add(Poster.apart(Poster.capital(str(x.name)), Pull.of(float(x.value), reach), Kit.signed(float(x.value)), "capacity"))
	if Game.can_act():
		p.offer([Panels.act("politics.digitize"), Panels.act("politics.replace_staff"), Panels.act("politics.emergency")])

static func _step(p: PanelBase, action: String, params: Dictionary) -> void:
	var r: Dictionary = await Game.act("politics." + action, params)
	if r.ok and is_instance_valid(p) and p.is_inside_tree():
		p.reload()

static func _decision(p: PanelBase, r: Dictionary, ink: Color) -> Control:
	var own := str(int(r.law))
	var c := Kit.col(7)
	c.add_child(Cards.attach(Kit.para(str(r.title), 18, Look.TEXT, Look.ui_bold), "law/" + own))
	var bar := ScaleBar.of([[float(r.done), ink if not r.stuck else Look.fill(Look.RED)]], 1.0, [float(r.ceiling)] if r.ceiling < 0.97 else [], 18.0)
	c.add_child(Poster.line(Kit.t("ui.delivery.in_practice"), bar, I18n.percent(r.done, 0), "rollout_done/" + own))
	var when := Kit.t("ui.delivery.stuck") if r.stuck else Kit.t("ui.delivery.months", {"n": I18n.num(r.months_left, 0)}) if r.months_left >= 0.5 and r.months_left < 200 else ""
	var said := Kit.t("ui.delivery.audited") if r.verified else Kit.t("ui.delivery.reported")
	var notes := Kit.flow([Cards.attach(Kit.text(Poster.capital(said), 14, Look.TEXT_DIM), "rollout_audit")], 16)
	if when != "":
		notes.add_child(Cards.attach(Kit.text(Poster.capital(when), 14, Look.RED if r.stuck else Look.TEXT_DIM), "rollout_speed/" + own))
	if r.ceiling < 0.97:
		notes.add_child(Cards.attach(Kit.text(Poster.capital(Kit.t("ui.delivery.ceiling", {"p": I18n.percent(r.ceiling, 0)})), 14, Look.TEXT_DIM), "rollout_ceiling/" + own))
	c.add_child(notes)
	for s in r.steps:
		if s.kind == "policy":
			var words := Kit.para(Kit.t("shell.delivery.step", {"name": Poster.capital(str(s.name)), "from": s.from, "now": s.now, "to": s.to}), 15)
			c.add_child(Cards.attach(words, "policy." + str(s.id)))
		else:
			c.add_child(Poster.line(Poster.capital(str(s.name)), ScaleBar.of([[float(s.done), Look.TEXT_DIM]], 1.0, [], 7.0), I18n.percent(s.done, 0), "rollout_done/" + own, Look.TEXT_DIM))
	var people := Kit.flow([], 24)
	if r.minister != null:
		people.add_child(_hand(r.minister, str(r.office_name) if r.office_name != null else Kit.t("ui.delivery.minister"), "office." + str(r.office) if r.office != null else ""))
	if r.envoy != null:
		people.add_child(_hand(r.envoy, Kit.t("ui.delivery.envoy"), "rollout_envoy"))
	c.add_child(people)
	if not r.drags.is_empty():
		var why := Kit.col(4)
		for d in r.drags.slice(0, 6):
			var words := Poster.capital(str(d.name))
			if d.who != null and d.who_name != null:
				words += ": " + str(d.who_name)
			var line := Poster.reason(words, float(d.value))
			if line != null:
				why.add_child(line)
		c.add_child(Cards.attach(why, "rollout_drag"))
	if r.lost != null and r.lost > 0:
		c.add_child(Cards.attach(Kit.row([Sign.of("coins", 20, Look.fill(Look.RED)), Kit.para(Kit.t("ui.delivery.stolen") + ": " + I18n.local(r.lost), 15)], 10), "rollout_stolen/" + own))
	var acts: Array = []
	if Game.can_act():
		var law := int(r.law)
		acts = [
			Cards.attach(Kit.button(Kit.t("ui.delivery.unpriority" if r.priority else "ui.delivery.priority"), func() -> void: _step(p, "expedite", {"law": law, "on": not r.priority})), "action.politics.expedite", "", {"law": law, "on": not r.priority}),
			Panels.act("politics.envoy", {"law": law}, Kit.t("ui.delivery.envoy")),
			Panels.act("politics.rollout_money", {"law": law}, Kit.t("ui.delivery.money")),
			Panels.act("politics.inspect", {"law": law}, Kit.t("ui.delivery.inspect")),
			Cards.attach(Kit.button(Kit.t("ui.delivery.take_back" if r.local else "ui.delivery.entrust"), func() -> void: _step(p, "entrust", {"law": law, "on": not r.local})), "action.politics.entrust", "", {"law": law, "on": not r.local}),
		]
	return p.pick(Kit.card(c), "law:%d" % int(r.law), str(r.title), acts)

static func _hand(who: Dictionary, about: String, topic: String) -> Control:
	var c := Kit.col(0)
	c.add_child(Kit.entity("person:%d" % int(who.id), str(who.name), 15))
	c.add_child(Cards.attach(Kit.text(Poster.capital(about), 13, Look.TEXT_DIM), topic))
	return Kit.row([Posts.face(who, 38), c], 10) if Posts.known(who) else c

static func bodies(p: PanelBase) -> void:
	var g: Variant = await p.get_data("state.bodies")
	if g == null:
		return
	var ink := Book.ink("state")
	var rot := func(x: Variant) -> String: return I18n.percent(1.0 - float(x), 0)
	p.add(Poster.lead(rot.call(g.clean), Kit.t("shell.bodies.lead"), 0, -1, "corruption"))
	p.add(Cards.skip(Kit.para(Kit.t("ui.offices.start", {"n": rot.call(g.clean_start), "to": rot.call(g.clean_ahead)}), 15, Look.TEXT_DIM)))
	if float(g.strike) > 0.0:
		p.add(MajorityPage._alarm(Kit.t("ui.offices.strike", {"n": I18n.percent(float(g.strike), 0)}), "officials_anger"))
	if g.frozen != null:
		p.add(Cards.skip(Kit.para(Kit.t("ui.offices.frozen", {"n": str(int(g.frozen))}), 15)))
	p.add(Poster.facts([
		Poster.fact(I18n.percent(float(g.able), 0), Kit.t("ui.offices.able"), "effectiveness"),
		Poster.fact(I18n.num(float(g.officials)), Kit.t("ui.offices.officials"), "officials"),
		Poster.fact(I18n.percent(float(g.strain), 0), Kit.t("ui.offices.anger"), "officials_anger"),
		Poster.fact(I18n.percent(float(g.tax_gap[1]), 0), Kit.t("ui.offices.gap"), "tax_gap"),
		Poster.fact(I18n.num(float(g.permit_days[1])), Kit.t("ui.offices.permit"), "permit_days"),
		Poster.fact(I18n.percent(float(g.graft), 1), Kit.t("ui.offices.graft"), "graft"),
	], 3))
	if Game.can_act():
		p.offer([Panels.act("state.purge"), Panels.act("state.chiefs"), Panels.act("state.freeze_pay")])
	p.section(Kit.t("shell.bodies.table"))
	var rows: Array = []
	for x in g.desks:
		var id := str(x.id)
		var staffed := float(x.staff) > 0.0
		var name := Kit.row([Sign.of(str(DESKS.get(id, "state")), 18, Look.TEXT), Kit.wide(_name(Poster.capital(str(x.name)), "office_work/" + id if staffed else "bribery/" + id))], 8)
		var none := func() -> Control:
			var l := Kit.text("–", 15, Look.TEXT_DIM)
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			return Cards.skip(l)
		var share := ScaleBar.of([[1.0 - float(x.honest), ink]], 1.0, [], 14.0)
		share.custom_minimum_size.x = 34
		var rotten := Kit.row([Kit.wide(share), _figure(rot.call(x.honest), "bribery/" + id, 40)], 8)
		var check: Control = Cards.skip(Kit.para(Kit.t("ui.offices.checked"), 13, Look.TEXT_DIM)) if x.inquiry != null else Control.new()
		var acts: Array = [Panels.act("state.inquiry", {"body": id}, Kit.t("shell.bodies.check"))] if x.inquiry == null and Game.can_act() else []
		rows.append({"cells": [name, rotten, _figure(I18n.percent(float(x.work), 0), "office_work/" + id) if staffed else none.call(), _figure(I18n.num(float(x.staff)), "office_staff/" + id) if staffed else none.call(), _figure(I18n.percent(float(x.empty), 0), "office_empty/" + id) if staffed else none.call(), check],
			"by": [str(x.name), 1.0 - float(x.honest), float(x.work), float(x.staff), float(x.empty), 0], "wrap": func(line: Control) -> Control: return p.pick(line, "office/" + id, str(x.name), acts)})
	p.add(Ledger.of([{"name": ""}, {"name": Kit.t("ui.offices.head.corruption"), "wide": 82.0, "topic": "corruption"}, {"name": Kit.t("ui.offices.head.work"), "wide": 44.0, "figure": true, "topic": "effectiveness"}, {"name": Kit.t("ui.offices.head.staff"), "wide": 60.0, "figure": true, "topic": "officials"}, {"name": Kit.t("ui.offices.head.empty"), "wide": 70.0, "figure": true, "topic": "officials"}, {"name": "", "wide": 76.0, "sorts": false}], rows, 1))
	p.add(Poster.note(Kit.t("shell.bodies.work")))
	p.section(Kit.t("ui.offices.affairs"))
	if g.affairs.is_empty():
		p.add(Kit.dim(Kit.t("ui.offices.none"), 15))
	for a in g.affairs:
		var words := Kit.col(0)
		words.add_child(Kit.entity(str(a.who), str(a.name), 16))
		words.add_child(Cards.skip(Kit.para("%s · %s · %s" % [a.body, I18n.date(int(a.date)), a.end_text], 13, Look.TEXT_DIM)))
		p.add(Kit.row([Sign.of("case", 24, Look.TEXT_DIM), Kit.wide(words), Cards.skip(Kit.text(I18n.money(float(a.amount)), 16, Look.TEXT, Look.ui_bold))], 12))

static func _name(s: String, topic: String) -> Control:
	var l := Kit.term(s, topic, 15)
	l.clip_text = true
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	return l

static func _figure(s: String, topic: String, wide := 0.0) -> Control:
	var l := Kit.number(s, Look.TEXT, 15, topic)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if wide > 0.0:
		l.custom_minimum_size.x = wide
	return l
