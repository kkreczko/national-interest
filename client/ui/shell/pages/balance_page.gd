class_name BalancePage
extends RefCounted

static func _none(p: PanelBase, key: String) -> void:
	p.add(Kit.para(Kit.t(key), 17))

static func fill(p: PanelBase, tab: String) -> void:
	if tab == "committees":
		await _committees(p)
		return
	var g: Variant = await p.get_data("politics.powers")
	if g == null:
		return
	match tab:
		"president": await _president(p, g)
		"upper": await _upper(p, g)
		"court": _court(p, g)
		"regions": _regions(p, g)

static func _who(who: Dictionary, line: String, side := 52.0, extra: Control = null) -> Control:
	var c := Kit.col(0)
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	c.add_child(Kit.entity(str(who.id), str(who.name), 20 if side > 60.0 else 16))
	c.add_child(Kit.dim(line, 14))
	var r := Kit.row([Posts.face(who, side), Kit.wide(c)], 14)
	if extra != null:
		extra.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		r.add_child(extra)
	return r

static func _president(p: PanelBase, all: Dictionary) -> void:
	var x: Variant = all.president
	if x == null:
		_none(p, "powers.no_president")
		if all.ruler != null:
			p.add(_who(all.ruler, Kit.t("powers.ruler"), 84.0))
		return
	if x.person != null:
		p.add(_who(x.person, str(x.party.name) if x.party != null else Kit.t("powers.independent"), 84.0))
	p.add(Kit.para(Kit.t("powers.leads" if x.leads else "powers.own_camp" if x.own_camp else "powers.cohabitation"), 17, Look.TEXT, Look.ui_medium))
	if not x.leads:
		p.add(Cards.skip(Poster.line(Kit.t("powers.trust"), Pull.of(float(x.trust), 1.0), Kit.signed(float(x.trust)))))
		var feud := Poster.share(Kit.t("powers.feud"), x.feud, Look.fill(Look.RED))
		p.add(Cards.skip(feud))
		p.add(Poster.note(Kit.t("powers.feud.about")))
	p.add(Cards.skip(Poster.facts([
		Poster.fact(str(int(x.signed)), Kit.t("powers.signed")),
		Poster.fact(str(int(x.vetoes)), Kit.t("powers.vetoes")),
		Poster.fact(I18n.date(int(x.next)), Kit.t("powers.next_election")),
	], 3)))
	p.section(Kit.t("shell.president.veto"))
	if not x.veto:
		p.add(Kit.para(Kit.t("powers.no_veto"), 15))
		return
	p.add(Cards.skip(Kit.para(Kit.t("powers.override", {"n": I18n.percent(x.override, 0)}) if x.override <= 1.0 else Kit.t("powers.no_override"), 15)))
	var g: Variant = await p.get_data("politics.parliament")
	if g != null and x.override <= 1.0 and int(g.seats_total) > 0:
		p.add(Poster.apart(Kit.t("shell.president.ours"), ScaleBar.of([[float(g.coalition_seats), Book.ink("state")]], float(g.seats_total), [float(x.override) * float(g.seats_total)], 18.0, Callable(), 2), "%d / %d" % [int(g.coalition_seats), ceili(float(x.override) * float(g.seats_total))], "coalition"))
		p.add(Poster.note(Kit.t("shell.president.mark")))
	p.section(Kit.t("powers.on_desk"))
	var bills: Variant = await p.get_data("politics.bills")
	var any := false
	if bills != null:
		for b in bills:
			if str(b.stage).to_lower() == "debate" and b.government > 0.5:
				any = true
				await _signature(p, b)
	if not any:
		p.add(Kit.dim(Kit.t("powers.desk_empty"), 15))

static func _signature(p: PanelBase, b: Dictionary) -> void:
	var r: Dictionary = await Net.ask("politics.bill", {"bill": int(b.id), "country": Game.me()})
	if not r.ok or not is_instance_valid(p) or not p.is_inside_tree() or r.result.forecast.president == null:
		return
	var s: Dictionary = r.result.forecast.president
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.para(str(b.title), 17, Look.TEXT, Look.ui_bold), Sign.of("plus" if s.signs else "minus", 14, Look.GREEN if s.signs else Look.fill(Look.RED)), Kit.text(Kit.t("powers.will_sign" if s.signs else "powers.will_veto"), 15, Look.TEXT, Look.ui_medium)], 8))
	c.add_child(Kit.dim(str(b.path.step_name), 14))
	c.add_child(Cards.skip(Poster.facts(StatutePage.reasons(s.reasons), 2)))
	p.add(p.pick(Kit.card(c), "bill:%d" % int(b.id), str(b.title), [Panels.act("politics.sign_deal", {"bill": int(b.id)}, Kit.t("powers.make_offer"))] if not s.signs and Game.can_act() else []))

static func _upper(p: PanelBase, all: Dictionary) -> void:
	var h: Variant = all.house
	if h == null:
		_none(p, "powers.no_upper")
		return
	p.add(Cards.skip(Poster.lead(I18n.percent(h.coalition, 0), Kit.t("shell.upper.lead", {"name": h.name}))))
	var power := str(h.power).to_lower()
	p.add(Cards.skip(Kit.para(Kit.t("powers.upper.object" if power == "delay" and int(h.delay) == 0 else "powers.upper." + power, {"n": I18n.percent(h.overturn, 0), "months": int(h.delay)}), 16)))
	if h.needed > 0.5:
		p.add(Cards.skip(Kit.para(Kit.t("powers.upper.needed", {"n": I18n.percent(h.needed, 0)}) + (" " + Kit.t("powers.upper.budget") if h.exempt_budget else ""), 15, Look.TEXT_DIM)))
	var list: Array = h.parties.filter(func(x: Dictionary) -> bool: return x.party != null).map(func(x: Dictionary) -> Dictionary: return x.party.merged({"seats": x.seats}))
	if str(h.basis).to_lower() != "regions":
		var needed := int(floorf(float(h.needed) * float(h.seats))) + (1 if h.needed <= 0.5 else 0)
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.views[0] < b.views[0])
		var c := Chamber.of(list.duplicate(), int(h.seats), needed)
		p.add(Cards.skip(c))
		c.seat(-1, "upper")
	p.add(Cards.skip(Kit.dim(Kit.t("powers.basis." + str(h.basis).to_lower()) + (" " + Kit.t("ui.next_election", {"date": I18n.date(int(h.next))}) if h.next != null else ""), 15)))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.seats) > float(b.seats))
	for x in list:
		p.add(Kit.row([AssemblyPage.block(x), Kit.wide(Kit.term(str(x.name), str(x.ref), 16)), Cards.skip(Kit.text(Kit.t("ui.governing") if x.governing else "", 13, Look.TEXT_DIM)), Cards.skip(Kit.fixed(Kit.number(str(int(x.seats)), Look.TEXT, 18), 44))], 10))

static func _court(p: PanelBase, all: Dictionary) -> void:
	var k: Variant = all.court
	if k == null:
		_none(p, "powers.no_court")
		return
	p.add(Cards.skip(Poster.lead(I18n.percent(k.authority, 0), Kit.t("shell.court.lead", {"name": k.name}))))
	p.add(Poster.note(Kit.t("powers.authority.about")))
	if k.doctrine:
		p.add(Kit.para(Kit.t("powers.doctrine"), 16))
	elif k.reach < 0.5:
		p.add(Kit.para(Kit.t("powers.weak_court"), 16))
	if k.paralysed:
		p.add(Cards.skip(Kit.row([Sign.of("scales", 26, Look.fill(Look.RED)), Kit.para(Kit.t("powers.paralysed"), 15, Look.TEXT, Look.ui_medium)], 12)))
	if not k.cases.is_empty():
		p.section(Kit.t("powers.cases"))
		for x in k.cases:
			p.add(_case(p, x))
	p.section(Kit.t("powers.bench"))
	p.add(Kit.para(Kit.t("powers.appoint." + str(k.appoint).to_lower()), 15, Look.TEXT_DIM))
	p.add(Poster.note(Kit.t("shell.court.ring")))
	var bench := GridContainer.new()
	bench.columns = 3
	bench.add_theme_constant_override("h_separation", 14)
	bench.add_theme_constant_override("v_separation", 12)
	bench.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for j in k.judges:
		bench.add_child(_judge(j))
	p.add(bench)
	if Game.can_act() and str(k.appoint).to_lower() != "commission":
		p.offer([Panels.act("politics.pack_court")])
	var open: int = k.judges.filter(func(j: Dictionary) -> bool: return j.vacant != null).size()
	if open == 0:
		return
	p.section(Kit.t("powers.vacancies", {"n": open}))
	for x in k.candidates:
		var side := Kit.row([Sign.of("plus" if x.accepted else "minus", 12, Look.GREEN if x.accepted else Look.fill(Look.RED)), Kit.text(Kit.t("powers.accepted" if x.accepted else "powers.rejected"), 14)], 7)
		var acts: Array = [Panels.act("politics.nominate_judge", {"person": x.person.id}, Kit.t("powers.nominate"))] if str(k.appoint).to_lower() != "commission" and Game.can_act() else []
		p.add(p.pick(_who(x.person, Kit.t("powers.skill", {"n": I18n.percent(x.competence, 0)}), 48.0, side), str(x.person.id), str(x.person.name), acts))

static func _judge(j: Dictionary) -> Control:
	var c := Kit.col(0)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if j.person == null:
		c.add_child(Kit.para(Kit.t("powers.empty_seat"), 14, Look.TEXT_DIM))
		return Kit.wide(Kit.row([Sign.of("seat", 40, Look.RULE), c], 10))
	var who: Dictionary = j.person
	if j.party != null:
		who = who.merged({"party": j.party})
	var name := Kit.para(str(who.name), 14, Look.TEXT, Look.ui_medium)
	c.add_child(Cards.attach(name, str(who.id)))
	c.add_child(Cards.skip(Kit.para(Kit.t("shell.court.until", {"date": I18n.date(int(j.until))}) if j.until != null else Kit.t("powers.for_life"), 13, Look.TEXT_DIM)))
	return Kit.wide(Kit.row([Posts.token(who, 44.0), c], 10))

static func _case(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(8)
	var state := str(x.state).to_lower()
	c.add_child(Kit.row([Cards.attach(Kit.para(str(x.title), 17, Look.TEXT, Look.ui_bold), "law/%d" % int(x.law)), Cards.skip(Kit.text(Kit.t("powers.case." + state), 14, Look.RED if state in ["struck", "defied"] else Look.TEXT_DIM))], 12))
	c.add_child(Kit.row([Kit.entity(str(x.by), str(x.by_name), 14), Kit.para(", ".join(x.grounds), 14, Look.TEXT_DIM)], 10))
	var list: Array = x.judges if x.judges != null else x.votes
	if not list.is_empty():
		var bad := func(v: Dictionary) -> bool: return bool(v.strikes if v.has("strikes") else v.yes)
		var against: int = list.filter(bad).size()
		c.add_child(Cards.skip(Count.of([["scales", Look.fill(Look.RED), against], ["scales", Look.TEXT, list.size() - against]], 26.0, 32.0, list.size())))
		var box := Kit.col(6)
		c.add_child(Kit.row([Cards.skip(Kit.wide(Kit.para(Kit.t("powers.expected" if x.judges != null else "powers.voted", {"yes": against, "no": list.size() - against}), 15))), Cards.skip(Kit.button(Kit.t("ui.details"), func() -> void:
			if box.get_child_count() > 0:
				Kit.clear(box)
				return
			for v in list:
				box.add_child(_ballot(p, x, v, bad.call(v), state))
			p.turned.emit()))], 10))
		c.add_child(box)
	if state == "pending":
		c.add_child(Kit.dim(Kit.t("powers.ruling_by", {"date": I18n.date(int(x.due))}), 14))
	var moves: Array = []
	if state in ["struck", "defied"] and Game.can_act():
		moves.append(Panels.act("politics.verdict", {"case": int(x.id), "comply": true}, Kit.t("powers.accept_ruling")))
		if state == "struck":
			moves.append(Panels.act("politics.verdict", {"case": int(x.id), "comply": false}, Kit.t("powers.defy_ruling")))
	return p.pick(Kit.card(c), "case:%d" % int(x.id), str(x.title), moves)

static func _ballot(p: PanelBase, x: Dictionary, v: Dictionary, bad: bool, state: String) -> Control:
	var why: String = v.text if v.has("text") else ", ".join(v.reasons.slice(0, 2).map(func(r: Dictionary) -> String: return str(r.text)))
	var line := Kit.row([Sign.of("scales", 18, Look.fill(Look.RED) if bad else Look.TEXT), Kit.entity(str(v.person.id), str(v.person.name), 15), Kit.wide(Kit.para(why, 13, Look.TEXT_DIM))], 9)
	if not bad or state != "pending" or not Game.can_act():
		return line
	return p.pick(line, str(v.person.id), str(v.person.name), [Panels.act("people.deal", {"person": str(v.person.id), "demand": "vote", "matter": "case:%d" % int(x.id)}, Kit.t("powers.persuade"))])

static func _committees(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.committees")
	if g == null:
		return
	var open: int = g.inquiries.filter(func(q: Dictionary) -> bool: return q.open).size()
	p.add(Poster.lead(str(open), I18n.count("shell.committees.lead", open), 0, 0, "inquiry"))
	p.add(Cards.skip(Kit.para(Kit.t("committees.rule.minority" if g.minority else "committees.rule.majority", {"n": int(g.needed), "all": int(g.seats)}) if g.free else Kit.t("committees.rule.quiet"), 15, Look.TEXT_DIM)))
	if Game.can_act():
		_grounds(p, g)
		p.offer([Panels.act("politics.inquiry_open", {}, Kit.t("ui.grounds.other"))])
	for q in g.inquiries:
		p.add(_inquiry(p, q))
	p.section(Kit.t("committees.standing"), "committee")
	if g.panels.is_empty():
		_none(p, "committees.none")
		return
	p.add(Kit.para(Kit.t("committees.standing.about"), 15, Look.TEXT_DIM))
	for x in g.panels:
		p.add(_panel(x))

static func _grounds(p: PanelBase, g: Dictionary) -> void:
	p.section(Kit.t("ui.grounds"), "inquiry")
	if g.grounds.is_empty():
		p.add(Cards.skip(Kit.para(Kit.t("ui.grounds.none"), 15, Look.TEXT_DIM)))
	for x in g.grounds:
		var c := Kit.col(6)
		var words := Kit.col(0)
		words.add_child(Kit.entity(str(x.person.id), str(x.person.name), 17))
		words.add_child(Cards.skip(Kit.para(" · ".join([x.person.office, x.matter].filter(func(s: Variant) -> bool: return s != null)), 13, Look.TEXT_DIM)))
		if x.affair != null:
			words.add_child(trail(x.affair))
		c.add_child(Kit.row([Posts.face(x.person, 52), Kit.wide(words)], 12))
		c.add_child(Poster.line(Kit.t("ui.grounds.votes"), ScaleBar.of([[float(x.votes), Look.TEXT if x.enough else Look.fill(Look.RED)]], float(g.seats), [float(g.needed)], 14.0), "%d / %d" % [int(x.votes), int(g.needed)], "inquiry"))
		c.add_child(Cards.skip(Kit.flow(x["for"].map(func(y: Dictionary) -> Control: return Kit.text(str(y.short) if str(y.short) != "" else str(y.name), 14, Look.TEXT_DIM)), 12)))
		if x.busy:
			c.add_child(Poster.note(Kit.t("ui.grounds.busy")))
		p.add(p.pick(Kit.card(c), str(x.person.id), str(x.person.name), [] if x.busy else [Panels.act("politics.inquiry_open", {"person": x.person.id}, Kit.t("ui.grounds.open"))]))

static func trail(a: Dictionary) -> Control:
	return Cards.skip(Kit.para(Kit.t("ui.grounds.trail", {"body": a.body, "by": a.by, "date": I18n.date(int(a.date)), "sum": I18n.local(float(a.amount)), "end": a.end}), 14, Look.TEXT_DIM))

static func _dots(list: Array, side := 18.0) -> Control:
	var r := Kit.flow([], 5)
	for s in list:
		if s.party == null:
			continue
		for i in int(s.seats):
			var d := Medallion._new(side)
			d._ground = AssemblyPage.tone(s.party)
			d.tooltip_text = str(s.party.name)
			d.mouse_filter = Control.MOUSE_FILTER_PASS
			r.add_child(d)
	return Cards.skip(r)

static func _panel(x: Dictionary) -> Control:
	var c := Kit.col(5)
	c.add_child(Kit.term(str(x.name), "committee", 17, Look.TEXT, Look.ui_bold))
	if x.chair != null:
		c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("committees.chair") + ":", 14, Look.TEXT_DIM)), Kit.entity(str(x.chair.id), str(x.chair.name), 14)], 7))
	c.add_child(_dots(x.seats))
	if int(x.amended) + int(x.delayed) + int(x.buried) > 0:
		c.add_child(Kit.dim(Kit.t("committees.record", {"amended": int(x.amended), "delayed": int(x.delayed), "buried": int(x.buried)}), 13))
	var face: Control = Posts.face(x.chair, 52) if x.chair != null else Sign.of("seat", 46, Look.RULE)
	return Kit.card(Kit.row([Poster.top(face), Kit.wide(c)], 14))

static func _inquiry(p: PanelBase, q: Dictionary) -> Control:
	var c := Kit.col(9)
	var acts: Array = []
	var id := int(q.id)
	var state: String = Kit.t("committees.sitting")
	if not q.open:
		state = Kit.t("committees.finding", {"text": q.finding.text, "yes": int(q.finding.yes), "no": int(q.finding.no)}) if q.finding != null else Kit.t("committees.dissolved")
	c.add_child(Kit.row([Kit.wide(Kit.term(str(q.forum_name), "inquiry", 18, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.text(state, 14, Look.TEXT_DIM))]))
	c.add_child(_who(q.subject, Kit.t("committees.subject") + " · " + str(q.matter)))
	c.add_child(Kit.dim((Kit.t("committees.votes", {"yes": int(q.votes.yes), "no": int(q.votes.no)}) + " · " if q.forum == "parliament" else "") + (Kit.t("committees.until", {"from": I18n.date(int(q.opened)), "to": I18n.date(int(q.due))}) if q.open else Kit.t("committees.ended", {"from": I18n.date(int(q.opened)), "to": I18n.date(int(q.ended))})), 14))
	c.add_child(Cards.skip(Poster.line(Kit.t("committees.proof"), ScaleBar.of([[float(q.proof), Look.fill(Look.RED) if q.proof > q.line else Look.TEXT]], 1.0, [float(q.line)], 14.0), I18n.percent(q.proof, 0))))
	c.add_child(Poster.note(Kit.t("committees.proof.about", {"n": I18n.percent(q.line, 0)})))
	if q.affair != null:
		c.add_child(trail(q.affair))
	if not q.found.is_empty():
		c.add_child(Cards.skip(Kit.text(Kit.t("ui.grounds.found"), 15, Look.TEXT, Look.ui_bold)))
		for x in q.found:
			c.add_child(Kit.entity(str(x.id), str(x.name), 15))
			if x.affair != null:
				c.add_child(trail(x.affair))
	if q.called:
		c.add_child(Kit.para(Kit.t("committees.called"), 16, Look.TEXT, Look.ui_bold))
		if Game.can_act():
			acts.append_array(["truth", "lie", "refuse"].map(func(r: String) -> Control: return Panels.act("politics.inquiry_testify", {"inquiry": id, "reply": r}, Kit.t("choice.reply." + r))))
	if q.demand != null:
		c.add_child(Kit.para(Kit.t("committees.demand", {"date": I18n.date(int(q.demand))}), 16, Look.TEXT, Look.ui_bold))
		if Game.can_act():
			acts.append_array([Panels.act("politics.inquiry_answer", {"inquiry": id, "accept": true}, Kit.t("committees.accept")), Panels.act("politics.inquiry_answer", {"inquiry": id, "accept": false}, Kit.t("committees.reject"))])
	elif q.obeyed != null:
		c.add_child(Kit.dim(Kit.t("committees.obeyed" if q.obeyed else "committees.defied"), 14))
	if q.ruling and q.forum == "parliament" and q.conduct != null:
		c.add_child(Kit.para(Kit.t("committees.conduct.own" if q.chosen else "committees.conduct", {"way": q.conduct_name}), 15))
	if not q.ways.is_empty():
		c.add_child(Kit.para(Kit.t("committees.seen", {"list": ", ".join(q.ways.map(func(x: Dictionary) -> String: return "%s (%s)" % [x.text, I18n.date(int(x.date))]))}), 14, Look.RED))
	if q.open and Game.can_act() and q.forum == "parliament" and q.ruling:
		var ways: Array = ["cooperate", "stall", "withhold", "discredit"].filter(func(k: String) -> bool: return k != q.conduct or not q.chosen).map(func(k: String) -> Control: return Panels.act("politics.inquiry_conduct", {"inquiry": id, "way": k}, Kit.t("choice.way." + k)))
		ways.append(Panels.act("politics.inquiry_fall", {"inquiry": id}, Kit.t("committees.fall")))
		acts.append_array(ways)
	if not q.hearings.is_empty() or int(q.left) > 0:
		c.add_child(Cards.skip(Kit.text(Kit.t("committees.witnesses"), 15, Look.TEXT, Look.ui_bold)))
	for h in q.hearings:
		c.add_child(Kit.row([Kit.wide(Kit.entity(str(h.person.id), str(h.person.name), 14)), Cards.skip(Kit.text(str(h.text), 14, Look.RED if h.caught else Look.TEXT_DIM if h.reply in ["refused", "absent"] else Look.TEXT)), Kit.dim(I18n.date(int(h.date)), 13)]))
	if q.open and int(q.left) > 0:
		c.add_child(Kit.dim(Kit.t("committees.left", {"n": int(q.left)}), 14))
	c.add_child(Cards.skip(Kit.text(Kit.t("committees.members"), 15, Look.TEXT, Look.ui_bold)))
	if not q.seats.is_empty():
		c.add_child(_dots(q.seats))
	for m in q.members:
		var row: Array = [Kit.wide(Kit.entity(str(m.id), str(m.name), 14))]
		if q.chair != null and q.chair.id == m.id:
			row.append(Kit.dim(Kit.t("committees.chair"), 13))
		if m.get("bought", false):
			row.append(Cards.skip(Kit.text(Kit.t("committees.bought"), 13)))
		var buy: Array = [Panels.act("politics.inquiry_bargain", {"inquiry": id, "person": m.id}, Kit.t("committees.buy", {"n": I18n.percent(m.price, 0)}))] if not m.get("bought", false) and m.has("price") and q.forum == "parliament" and Game.can_act() else []
		c.add_child(p.pick(Kit.row(row), "%d/%s" % [id, m.id], str(m.name), buy))
	return p.pick(Kit.card(c), "inquiry:%d" % id, "%s: %s" % [q.forum_name, q.subject.name], acts)

static func _regions(p: PanelBase, all: Dictionary) -> void:
	if all.regions.is_empty():
		_none(p, "powers.unitary")
		return
	var defiant: Array = all.regions.filter(func(r: Dictionary) -> bool: return not r.refuses.is_empty())
	p.add(Cards.skip(Poster.lead("%d / %d" % [defiant.size(), all.regions.size()], Kit.t("shell.regions.lead"))))
	p.add(Kit.para(Kit.t("powers.federal"), 15, Look.TEXT_DIM))
	if all.strain > 0.01:
		p.add(Cards.skip(Poster.share(Kit.t("powers.strain"), all.strain, Look.fill(Look.RED))))
		p.add(Poster.note(Kit.t("powers.strain.about")))
	for r in defiant:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.entity(str(r.region), str(r.name), 18)), MajorityPage._party(r.party)], 10))
		c.add_child(Cards.skip(Kit.para(Kit.t("powers.refuses", {"what": ", ".join(r.refuses.map(func(x: Dictionary) -> String: return "„%s”" % x.title))}), 15)))
		p.add(p.pick(Kit.card(c), str(r.region), str(r.name), [Panels.act("politics.region_deal", {"region": r.region}, Kit.t("powers.pay")), Panels.act("politics.force_region", {"region": r.region}, Kit.t("powers.force"))] if Game.can_act() else []))
	p.section(Kit.t("shell.regions.table"))
	var rows: Array = []
	for r in all.regions:
		var governor: Control = Kit.entity(str(r.person.id), str(r.person.name), 14) if r.person != null else Cards.skip(Kit.text("–", 14, Look.TEXT_DIM))
		MarketPage.whole(governor)
		var pull := Pull.of(float(r.relation), 1.0, 1, NAN, null, 14.0)
		pull.custom_minimum_size.x = 40
		var relation := Kit.row([Kit.wide(pull), Kit.fixed(Kit.number(Kit.signed(float(r.relation)), Look.TEXT, 14), 42)], 8)
		var place := Kit.entity(str(r.region), str(r.name), 15)
		MarketPage.whole(place)
		var when := Cards.skip(Kit.text(I18n.date(int(r.next)), 13, Look.TEXT_DIM))
		rows.append({"cells": [place, MajorityPage._party(r.party), governor, Cards.skip(relation), when], "by": [str(r.name), str(r.party.short), str(r.person.name) if r.person != null else "", float(r.relation), int(r.next)]})
	p.add(Ledger.of([{"name": Kit.t("ui.region")}, {"name": Kit.t("shell.regions.party"), "wide": 54.0}, {"name": Kit.t("shell.regions.governor"), "wide": 138.0}, {"name": Kit.t("ui.relation"), "wide": 92.0}, {"name": Kit.t("shell.regions.vote"), "wide": 98.0}], rows, 3, false))
