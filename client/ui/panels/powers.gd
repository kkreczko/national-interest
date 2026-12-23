extends PanelBase

var _case := -1

func title() -> String:
	return Kit.t("panel.powers")

func tabs() -> Array:
	return ["president", "upper", "court", "regions"]

func fill(t: String) -> void:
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
