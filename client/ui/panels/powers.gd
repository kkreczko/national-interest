extends PanelBase

var _case := -1

func title() -> String:
	return Kit.t("panel.powers")

func tabs() -> Array:
	return ["president", "upper", "committees", "court", "regions"]

func fill(t: String) -> void:
	if t == "committees":
		await _committees()
		return
	var p: Variant = await get_data("politics.powers")
	if p == null:
		return
	match t:
		"president": await _president(p)
		"upper": await _upper(p)
		"court": _court(p)
		"regions": _regions(p)

func _none(key: String) -> void:
	add(Kit.para(Kit.t(key), 16, Look.TEXT_DIM))

func _who(p: Dictionary, line: String, extra: Control = null) -> Control:
	var x := p.duplicate()
	x["position"] = line
	return Panels.person_row(x, extra)

func _president(all: Dictionary) -> void:
	var p: Variant = all.president
	if p == null:
		_none("powers.no_president")
		if all.ruler != null:
			add(Kit.card(_who(all.ruler, Kit.t("powers.ruler"))))
		return
	if p.person != null:
		add(Kit.card(_who(p.person, p.party.name if p.party != null else Kit.t("powers.independent"))))
	if p.leads:
		add(Kit.para(Kit.t("powers.leads"), 16))
	elif p.own_camp:
		add(Kit.para(Kit.t("powers.own_camp"), 16))
	else:
		add(Kit.para(Kit.t("powers.cohabitation"), 16))
	if p.veto:
		add(Kit.para(Kit.t("powers.override", {"n": I18n.percent(p.override, 0)}) if p.override <= 1.0 else Kit.t("powers.no_override"), 15, Look.TEXT_DIM))
	else:
		add(Kit.para(Kit.t("powers.no_veto"), 15, Look.TEXT_DIM))
	if not p.leads:
		var t := Kit.signed_bar(p.trust, 160)
		add(Kit.row([Kit.wide(Kit.text(Kit.t("powers.trust"))), t]))
		add(Kit.meter(Kit.t("powers.feud"), p.feud, Look.RED, Kit.t("powers.feud.about")))
	add(Kit.flow([Kit.stat(Kit.t("powers.signed"), str(int(p.signed))), Kit.stat(Kit.t("powers.vetoes"), str(int(p.vetoes)), Look.RED if int(p.vetoes) > 0 else Look.TEXT), Kit.stat(Kit.t("powers.next_election"), I18n.date(int(p.next)))], 24))
	if not p.veto:
		return
	section(Kit.t("powers.on_desk"))
	var bills: Variant = await get_data("politics.bills")
	var any := false
	if bills != null:
		for b in bills:
			if str(b.stage).to_lower() == "debate" and b.government > 0.5:
				any = true
				await _signature(b)
	if not any:
		_none("powers.desk_empty")

func _signature(b: Dictionary) -> void:
	var r: Dictionary = await Net.ask("politics.bill", {"bill": int(b.id), "country": Game.me()})
	if not r.ok or not is_inside_tree() or r.result.forecast.president == null:
		return
	var s: Dictionary = r.result.forecast.president
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.para(b.title, 16, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("powers.will_sign" if s.signs else "powers.will_veto"), 15, Look.GREEN if s.signs else Look.RED)]))
	c.add_child(Kit.dim(b.path.step_name, 14))
	c.add_child(Kit.reasons(s.reasons))
	if not s.signs and Game.can_act():
		c.add_child(Kit.flow([Panels.act("politics.sign_deal", {"bill": int(b.id)}, Kit.t("powers.make_offer"))], 6))
	add(Kit.card(c))

func _upper(all: Dictionary) -> void:
	var h: Variant = all.house
	if h == null:
		_none("powers.no_upper")
		return
	add(Kit.heading(h.name))
	add(Kit.para(Kit.t("powers.upper.object" if str(h.power).to_lower() == "delay" and int(h.delay) == 0 else "powers.upper." + str(h.power).to_lower(), {"n": I18n.percent(h.overturn, 0), "months": int(h.delay)}), 16))
	if h.needed > 0.5:
		add(Kit.para(Kit.t("powers.upper.needed", {"n": I18n.percent(h.needed, 0)}) + (" " + Kit.t("powers.upper.budget") if h.exempt_budget else ""), 15, Look.TEXT_DIM))
	add(Kit.dim(Kit.t("powers.basis." + str(h.basis).to_lower()), 15))
	if str(h.basis).to_lower() != "regions":
		var m: Variant = await get_data("politics.members", {"chamber": "upper"})
		if m != null:
			var dome := Hemicycle.new()
			dome.show_members(m.members, h.parties.map(func(x: Dictionary) -> Dictionary: return x.party))
			add(dome)
	for x in h.parties:
		if x.party != null:
			var tag := Kit.fixed(Panels.party_tag(x.party), 90)
			add(Kit.row([tag, Kit.wide(Kit.text(x.party.name, 15)), Kit.text(Kit.t("ui.governing") if x.party.governing else "", 13, Look.GREEN), Kit.number(str(int(x.seats)))]))
	if h.next != null:
		add(Kit.dim(Kit.t("ui.next_election", {"date": I18n.date(int(h.next))}), 15))

func _court(all: Dictionary) -> void:
	var k: Variant = all.court
	if k == null:
		_none("powers.no_court")
		return
	add(Kit.heading(k.name))
	if k.doctrine:
		add(Kit.para(Kit.t("powers.doctrine"), 16))
	elif k.reach < 0.5:
		add(Kit.para(Kit.t("powers.weak_court"), 16))
	add(Kit.meter(Kit.t("powers.authority"), k.authority, Look.BLUE, Kit.t("powers.authority.about")))
	add(Kit.dim(Kit.t("powers.appoint." + str(k.appoint).to_lower()), 15))
	if k.paralysed:
		add(Kit.para(Kit.t("powers.paralysed"), 15, Look.RED))
	var open: int = k.judges.filter(func(j: Dictionary) -> bool: return j.vacant != null).size()
	if open > 0:
		section(Kit.t("powers.vacancies", {"n": open}))
		for x in k.candidates:
			var side := Kit.col(2)
			side.add_child(Kit.text(Kit.t("powers.accepted" if x.accepted else "powers.rejected"), 13, Look.GREEN if x.accepted else Look.RED))
			if str(k.appoint).to_lower() != "commission":
				side.add_child(Panels.act("politics.nominate_judge", {"person": x.person.id}, Kit.t("powers.nominate")))
			add(_who(x.person, Kit.t("powers.skill", {"n": I18n.percent(x.competence, 0)}), side))
	if not k.cases.is_empty():
		section(Kit.t("powers.cases"))
		for x in k.cases:
			add(Kit.card(_one_case(x)))
	section(Kit.t("powers.bench"))
	for j in k.judges:
		if j.person == null:
			add(Kit.dim(Kit.t("powers.empty_seat"), 15))
			continue
		var line: String = Kit.t("powers.until", {"date": I18n.date(int(j.until))}) if j.until != null else Kit.t("powers.for_life")
		if j.party != null:
			line = Kit.t("powers.named_by", {"party": j.party.short if str(j.party.short) != "" else j.party.name}) + " · " + line
		add(_who(j.person, line))
	if Game.can_act() and str(k.appoint).to_lower() != "commission":
		add(Kit.flow([Panels.act("politics.pack_court")], 6))

func _one_case(x: Dictionary) -> Control:
	var c := Kit.col(6)
	var state := str(x.state).to_lower()
	c.add_child(Kit.row([Kit.para(x.title, 16, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("powers.case." + state), 14, {"pending": Look.AMBER, "upheld": Look.GREEN, "struck": Look.RED, "defied": Look.RED}.get(state, Look.TEXT_DIM))]))
	c.add_child(Kit.row([Kit.entity(x.by, x.by_name, 14), Kit.para(", ".join(x.grounds), 14, Look.TEXT_DIM)]))
	if state == "pending":
		c.add_child(Kit.dim(Kit.t("powers.ruling_by", {"date": I18n.date(int(x.due))}), 14))
	if state == "struck" and Game.can_act():
		c.add_child(Kit.flow([Panels.act("politics.verdict", {"case": int(x.id), "comply": true}, Kit.t("powers.accept_ruling")), Panels.act("politics.verdict", {"case": int(x.id), "comply": false}, Kit.t("powers.defy_ruling"))], 6))
	if state == "defied" and Game.can_act():
		c.add_child(Kit.flow([Panels.act("politics.verdict", {"case": int(x.id), "comply": true}, Kit.t("powers.accept_ruling"))], 6))
	var box := Kit.col(4)
	var list: Array = x.judges if x.judges != null else x.votes
	if not list.is_empty():
		var against: int = list.filter(func(v: Dictionary) -> bool: return v.strikes if v.has("strikes") else v.yes).size()
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("powers.expected" if x.judges != null else "powers.voted", {"yes": against, "no": list.size() - against}), 15)), Kit.button(Kit.t("ui.details"), func() -> void: _open_case(x, list, box))]))
	c.add_child(box)
	if _case == int(x.id):
		_open_case(x, list, box)
	return c

func _open_case(x: Dictionary, list: Array, box: VBoxContainer) -> void:
	if box.get_child_count() > 0:
		Kit.clear(box)
		_case = -1
		return
	_case = int(x.id)
	for v in list:
		var bad: bool = v.strikes if v.has("strikes") else v.yes
		var why: String = v.text if v.has("text") else ", ".join(v.reasons.slice(0, 2).map(func(r: Dictionary) -> String: return str(r.text)))
		box.add_child(Kit.row([Kit.wide(Kit.entity(str(v.person.id), v.person.name, 14)), Kit.wide(Kit.para(why, 13, Look.TEXT_DIM)), Kit.text(Kit.t("powers.against" if bad else "powers.for"), 13, Look.RED if bad else Look.GREEN)]))
		if bad and str(x.state).to_lower() == "pending" and Game.can_act():
			box.add_child(Kit.flow([Panels.act("people.deal", {"person": str(v.person.id), "demand": "vote", "matter": "case:%d" % int(x.id)}, Kit.t("powers.persuade"))], 6))

func _committees() -> void:
	var d: Variant = await get_data("politics.committees")
	if d == null:
		return
	section(Kit.t("committees.inquiries"))
	add(Kit.para(Kit.t("committees.rule.minority" if d.minority else "committees.rule.majority", {"n": int(d.needed), "all": int(d.seats)}) if d.free else Kit.t("committees.rule.quiet"), 15, Look.TEXT_DIM))
	if Game.can_act():
		add(Kit.flow([Panels.act("politics.inquiry_open")], 6))
	if d.inquiries.is_empty():
		_none("committees.no_inquiry")
	for q in d.inquiries:
		add(Kit.card(_inquiry(q)))
	section(Kit.t("committees.standing"))
	if d.panels.is_empty():
		_none("committees.none")
		return
	add(Kit.para(Kit.t("committees.standing.about"), 15, Look.TEXT_DIM))
	for x in d.panels:
		add(Kit.card(_panel(x)))

func _seats(list: Array) -> Control:
	return Kit.flow(list.filter(func(s: Dictionary) -> bool: return s.party != null).map(func(s: Dictionary) -> Control: return Kit.row([Panels.party_tag(s.party), Kit.number(str(int(s.seats)))])), 10)

func _panel(x: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.wide(Kit.term(x.name, "committee", 16, Look.TEXT, Look.ui_bold)), Kit.dim(Kit.t("committees.record", {"amended": int(x.amended), "delayed": int(x.delayed), "buried": int(x.buried)}), 13)]))
	if x.chair != null:
		c.add_child(_who(x.chair, Kit.t("committees.chair")))
	c.add_child(_seats(x.seats))
	return c

func _inquiry(q: Dictionary) -> Control:
	var c := Kit.col(8)
	var id := int(q.id)
	var state: String = Kit.t("committees.sitting")
	if not q.open:
		state = Kit.t("committees.finding", {"text": q.finding.text, "yes": int(q.finding.yes), "no": int(q.finding.no)}) if q.finding != null else Kit.t("committees.dissolved")
	c.add_child(Kit.row([Kit.wide(Kit.term(q.forum_name, "inquiry", 17, Look.TEXT, Look.ui_bold)), Kit.text(state, 14, Look.AMBER if q.open else Look.TEXT_DIM)]))
	c.add_child(_who(q.subject, Kit.t("committees.subject") + " · " + q.matter))
	if q.forum == "parliament":
		c.add_child(Kit.dim(Kit.t("committees.votes", {"yes": int(q.votes.yes), "no": int(q.votes.no)}), 14))
	c.add_child(Kit.dim(Kit.t("committees.until", {"from": I18n.date(int(q.opened)), "to": I18n.date(int(q.due))}) if q.open else Kit.t("committees.ended", {"from": I18n.date(int(q.opened)), "to": I18n.date(int(q.ended))}), 14))
	c.add_child(Kit.meter(Kit.t("committees.proof"), q.proof, Look.AMBER if q.proof > q.line else Look.BLUE, Kit.t("committees.proof.about", {"n": I18n.percent(q.line, 0)})))
	if q.called:
		c.add_child(Kit.para(Kit.t("committees.called"), 16, Look.AMBER))
		if Game.can_act():
			c.add_child(Kit.flow(["truth", "lie", "refuse"].map(func(r: String) -> Control: return Panels.act("politics.inquiry_testify", {"inquiry": id, "reply": r}, Kit.t("choice.reply." + r))), 6))
	if q.demand != null:
		c.add_child(Kit.para(Kit.t("committees.demand", {"date": I18n.date(int(q.demand))}), 16, Look.AMBER))
		if Game.can_act():
			c.add_child(Kit.flow([Panels.act("politics.inquiry_answer", {"inquiry": id, "accept": true}, Kit.t("committees.accept")), Panels.act("politics.inquiry_answer", {"inquiry": id, "accept": false}, Kit.t("committees.reject"))], 6))
	elif q.obeyed != null:
		c.add_child(Kit.dim(Kit.t("committees.obeyed" if q.obeyed else "committees.defied"), 14))
	if q.ruling and q.forum == "parliament" and q.conduct != null:
		c.add_child(Kit.para(Kit.t("committees.conduct.own" if q.chosen else "committees.conduct", {"way": q.conduct_name}), 15))
	if not q.ways.is_empty():
		c.add_child(Kit.para(Kit.t("committees.seen", {"list": ", ".join(q.ways.map(func(x: Dictionary) -> String: return "%s (%s)" % [x.text, I18n.date(int(x.date))]))}), 14, Look.RED))
	if q.open and Game.can_act() and q.forum == "parliament":
		var ways: Array = []
		if q.ruling:
			ways = ["cooperate", "stall", "withhold", "discredit"].filter(func(k: String) -> bool: return k != q.conduct or not q.chosen).map(func(k: String) -> Control: return Panels.act("politics.inquiry_conduct", {"inquiry": id, "way": k}, Kit.t("choice.way." + k)))
			ways.append(Panels.act("politics.inquiry_fall", {"inquiry": id}, Kit.t("committees.fall")))
		c.add_child(Kit.flow(ways, 6))
	if not q.hearings.is_empty() or int(q.left) > 0:
		c.add_child(Kit.text(Kit.t("committees.witnesses"), 15, Look.TEXT, Look.ui_bold))
	for h in q.hearings:
		c.add_child(Kit.row([Kit.wide(Kit.entity(str(h.person.id), h.person.name, 14)), Kit.text(h.text, 14, {"refused": Look.AMBER, "absent": Look.AMBER, "called": Look.BLUE}.get(h.reply, Look.RED if h.caught else Look.TEXT)), Kit.dim(I18n.date(int(h.date)), 13)]))
	if q.open and int(q.left) > 0:
		c.add_child(Kit.dim(Kit.t("committees.left", {"n": int(q.left)}), 14))
	c.add_child(Kit.text(Kit.t("committees.members"), 15, Look.TEXT, Look.ui_bold))
	if not q.seats.is_empty():
		c.add_child(_seats(q.seats))
	for m in q.members:
		var side: Control = null
		if m.get("bought", false):
			side = Kit.text(Kit.t("committees.bought"), 13, Look.GREEN)
		elif m.has("price") and q.forum == "parliament" and Game.can_act():
			side = Panels.act("politics.inquiry_bargain", {"inquiry": id, "person": m.id}, Kit.t("committees.buy", {"n": I18n.percent(m.price, 0)}))
		var row: Array = [Kit.wide(Kit.entity(str(m.id), m.name, 14))]
		if q.chair != null and q.chair.id == m.id:
			row.append(Kit.dim(Kit.t("committees.chair"), 13))
		if side != null:
			row.append(side)
		c.add_child(Kit.row(row))
	return c

func _regions(all: Dictionary) -> void:
	if all.regions.is_empty():
		_none("powers.unitary")
		return
	add(Kit.para(Kit.t("powers.federal"), 15, Look.TEXT_DIM))
	if all.strain > 0.01:
		add(Kit.meter(Kit.t("powers.strain"), all.strain, Look.RED, Kit.t("powers.strain.about")))
	var list: Array = all.regions.duplicate()
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.relation < b.relation if a.refuses.is_empty() == b.refuses.is_empty() else not a.refuses.is_empty())
	for r in list:
		var c := Kit.col(4)
		var bar := Kit.signed_bar(r.relation, 90)
		bar.tooltip_text = Kit.t("ui.relation")
		c.add_child(Kit.row([Kit.wide(Kit.entity(r.region, r.name)), Panels.party_tag(r.party), bar]))
		if r.person != null:
			c.add_child(Kit.row([Portrait.of(r.person, 38), Kit.wide(Kit.entity(str(r.person.id), r.person.name, 14)), Kit.dim(Kit.t("powers.vote_on", {"date": I18n.date(int(r.next))}), 13)]))
		if not r.refuses.is_empty():
			c.add_child(Kit.para(Kit.t("powers.refuses", {"what": ", ".join(r.refuses.map(func(x: Dictionary) -> String: return "„%s”" % x.title))}), 14, Look.RED))
			c.add_child(Kit.flow([Panels.act("politics.region_deal", {"region": r.region}, Kit.t("powers.pay")), Panels.act("politics.force_region", {"region": r.region}, Kit.t("powers.force"))], 6))
		if r.forced != null:
			c.add_child(Kit.dim(Kit.t("powers.forced", {"date": I18n.date(int(r.forced))}), 13))
		add(Kit.card(c))
