extends PanelBase

var _draft := {}
var _knobs := {}
var _domain := ""
var _go: Button

func title() -> String:
	return Kit.t("panel.law")

func tabs() -> Array:
	return ["parliament", "parties", "new_law", "programme", "policies", "bills", "laws", "elections"]

func fill(t: String) -> void:
	match t:
		"parliament": await _parliament()
		"parties": await _parties()
		"new_law": _new_law()
		"programme": add(Programme.new())
		"policies": await _policies()
		"bills": await _bills()
		"laws": await _laws()
		"elections": await _elections()

func _parliament() -> void:
	var p: Variant = await get_data("politics.parliament")
	if p == null:
		return
	add(Kit.dim("%s · %s %d · %s %d" % [p.name, Kit.t("ui.majority"), int(p.majority), Kit.t("ui.constitutional"), int(p.constitutional)], 15))
	var h := Hemicycle.new()
	h.show_parties(p.parties)
	add(h)
	_people(h, p.parties)
	for x in p.parties:
		var c := Kit.col(6)
		var top := Kit.row([Kit.fixed(Panels.party_tag(x), 62), Kit.wide(Kit.text(x.name, 15, Look.TEXT, Look.ui_bold)), Kit.number(str(int(x.seats)), Look.TEXT, 20), Kit.fixed(Kit.number(I18n.percent(x.polls, 0), Look.TEXT_DIM), 42)])
		c.add_child(top)
		var more := Kit.row([Kit.text(x.leader.name, 14, Look.TEXT_DIM) if x.leader.id == null else Kit.entity("person:%d" % int(x.leader.id), x.leader.name, 14), Kit.fill()])
		if x.governing:
			more.add_child(Kit.text(Kit.t("ui.governing"), 14, Look.GREEN))
		else:
			var rel := Kit.signed_bar(x.relation, 80)
			rel.tooltip_text = Kit.t("ui.relation")
			more.add_child(rel)
			if x.has("join_will") and Game.can_act():
				more.add_child(Panels.act("politics.coalition", {"party": x.ref, "join": true}, Kit.t("ui.invite")))
		c.add_child(more)
		c.add_child(Kit.dim(", ".join(x.voters.map(func(v: Dictionary) -> String: return "%s %s" % [v.name, I18n.percent(v.share, 0)])), 13))
		c.add_child(Compass.of(x.views))
		add(Kit.card(c))

func _people(h: Hemicycle, parties: Array, bill := -1, chamber := "lower") -> void:
	var ask := {"chamber": chamber, "country": Game.me()}
	if bill >= 0:
		ask["bill"] = bill
	var m: Dictionary = await Net.ask("politics.members", ask)
	if m.ok and m.result.complete and is_instance_valid(h) and h.is_inside_tree():
		h.show_members(m.result.members, parties)

func _parties() -> void:
	var g: Variant = await get_data("politics.pressure")
	if g != null:
		section(Kit.t("party.room"))
		add(Kit.para(Kit.t("party.room.rising" if g.rising else "party.room.calm"), 16))
		add(Kit.meter(Kit.t("party.unmet"), clampf(g.value, 0, 1), Look.RED if g.rising else Look.AMBER, Kit.t("party.unmet.about")))
		add(Kit.reasons(g.parts))
		for x in g.groups.slice(0, 4):
			add(Kit.meter(x.name, clampf(x.unmet, 0, 1), Look.AMBER, Kit.t("party.unmet.group")))
		var where: Array = []
		if g.issue != null:
			where.append(Kit.t("party.about", {"issue": g.issue.name}))
		if g.region != null:
			where.append(Kit.t("party.strongest", {"region": g.region.name}))
		if not where.is_empty():
			add(Kit.para(" ".join(where), 15, Look.TEXT_DIM))
		if not g.founders.is_empty():
			section(Kit.t("party.founders"))
			for x in g.founders:
				var id := int(str(x.person.id).trim_prefix("person:")) if x.person.get("id") != null else -1
				add(Kit.row([Kit.wide(Kit.entity("person:%d" % id, x.person.name) if id >= 0 else Kit.text(x.person.name)), Kit.bar(x.readiness, Look.RED if x.ready else Look.AMBER, 9, 160), Kit.fixed(Kit.text(Kit.t("party.ready") if x.ready else Kit.t("party.hesitates"), 14, Look.TEXT_DIM), 110)]))
		for part in [["waiting", "politics.register"], ["underground", "politics.legalize"]]:
			if not g[part[0]].is_empty():
				section(Kit.t("party." + part[0]))
				for x in g[part[0]]:
					add(Kit.row([Kit.wide(Panels.party_tag(x)), Kit.wide(Kit.text(x.name, 15)), Panels.act(part[1], {"party": x.ref})]))
	if Game.can_act():
		section(Kit.t("party.moves"))
		add(Kit.flow(["found_party", "campaign", "programme", "party_leader", "rename_party", "poach"].map(func(a: String) -> Control: return Panels.act("politics." + a)), 6))
	var list: Variant = await get_data("politics.parties")
	if list == null:
		return
	section(Kit.t("party.scene"))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.polls > b.polls)
	for x in list:
		if not x.banned:
			add(Kit.card(_party(x)))

func _party(x: Dictionary) -> Control:
	var c := Kit.col(6)
	var delta: float = x.polls - x.trend[0] if x.trend.size() > 1 else 0.0
	c.add_child(Kit.row([Kit.fixed(Panels.party_tag(x), 62), Kit.wide(Kit.text(x.name, 16, Look.TEXT, Look.ui_bold)), Kit.number(I18n.percent(x.polls), Look.TEXT, 20), Kit.fixed(Kit.number(Kit.signed(delta) + "%", Look.score(delta * 20)), 62)]))
	var from: String = x.origin.name
	if x.founded != null and int(x.founded) > 0:
		from += ", " + I18n.date(int(x.founded))
	if x.origin.get("founder") != null:
		from += ", " + str(x.origin.founder.name)
	if not x.origin.get("from", []).is_empty():
		from += " (" + ", ".join(x.origin.from.map(func(y: Dictionary) -> String: return str(y.name))) + ")"
	c.add_child(Kit.para(from, 14, Look.TEXT_DIM))
	if x.trend.size() > 2:
		var l := LineChart.new()
		l.custom_minimum_size.y = 90
		c.add_child(l)
		l.show_series({Kit.t("party.support"): x.trend}, Game.date() - x.trend.size(), true)
	if not x.owns.is_empty():
		c.add_child(Kit.row([Kit.text(Kit.t("party.known_for"), 14, Look.TEXT_DIM), Kit.wide(Kit.para(", ".join(x.owns.map(func(y: Dictionary) -> String: return str(y.name))), 14))]))
	if not x.drivers.is_empty():
		c.add_child(Kit.reasons(x.drivers))
	for b in x.backers:
		c.add_child(Kit.row([Kit.text(Kit.t("party.backer"), 14, Look.TEXT_DIM), Kit.wide(Kit.entity(str(b.ref), str(b.name), 14)), Kit.text(Kit.t("party.secret") if b.hidden else "", 13, Look.RED), Kit.bar(b.strength, Look.AMBER, 8, 80)]))
	if x.get("scandal", 0.0) > 0.05:
		c.add_child(Kit.meter(Kit.t("party.scandal"), clampf(x.scandal, 0, 1), Look.RED))
	if x.get("split_risk") != null and x.split_risk > 0.1:
		c.add_child(Kit.meter(Kit.t("party.split_risk"), x.split_risk, Look.RED))
	if Game.can_act() and not x.leads:
		var moves: Array = ["merge", "provoke_split"]
		if x.pending != null:
			moves.append("register")
		c.add_child(Kit.flow(moves.map(func(a: String) -> Control: return Panels.act("politics." + a, {"party": x.ref})), 6))
	return c

func _new_law() -> void:
	add(Kit.dim(Kit.t("ui.law.about"), 15))
	var text := TextEdit.new()
	text.custom_minimum_size.y = 130
	text.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	text.placeholder_text = Kit.t("ui.law.placeholder")
	text.text = _draft.get("text", "")
	add(text)
	var out := Kit.col(10)
	_go = Kit.button(Kit.t("ui.law.interpret"), func() -> void: _interpret(text.text, out), true)
	add(Kit.row([Cards.skip(_go)]))
	add(out)
	if _draft.has("ops"):
		_show_draft(out)
	elif args.has("text"):
		text.text = args.text
		_interpret(text.text, out)

func _interpret(text: String, out: VBoxContainer) -> void:
	if text.strip_edges() == "" or _go.disabled:
		return
	_go.disabled = true
	Kit.clear(out)
	out.add_child(Kit.dim(Kit.t("ui.law.reading"), 15))
	var r: Dictionary = await Net.ask("law.translate", {"text": text, "country": Game.me()})
	var note := ""
	if not r.ok:
		note = Kit.t("ui.law.simple")
		r = await Net.ask("politics.draft", {"text": text, "country": Game.me()})
	if not is_instance_valid(out) or not out.is_inside_tree():
		return
	_go.disabled = false
	Kit.clear(out)
	if not r.ok:
		out.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	if str(r.result.get("by", "")) == "rules":
		note = Kit.t("ui.law.simple")
		if r.result.get("note") != null:
			note = Kit.t("ui.law.model_failed", {"why": I18n.error(str(r.result.note))})
	_draft = {"actions": r.result.get("actions", []), "text": text, "title": r.result.title, "ops": r.result.ops, "changes": r.result.get("described", r.result.get("changes", [])), "unsupported": r.result.unsupported, "unread": r.result.get("unread", []), "note": note, "explanation": r.result.get("explanation", "")}
	_show_draft(out)

func _show_draft(out: VBoxContainer) -> void:
	if Look.look == "d":
		DraftPage.read(self, out)
		return
	if _draft.get("note", "") != "":
		out.add_child(Kit.dim(_draft.note))
	if _draft.get("explanation", "") != "":
		out.add_child(Kit.para(_draft.explanation, 15))
	for u in _draft.get("unsupported", []):
		out.add_child(Kit.para(Kit.t("ui.law.unsupported", {"what": str(u)}), 15, Look.AMBER))
	if not _draft.get("unread", []).is_empty():
		out.add_child(Kit.para(Kit.t("ui.law.unread", {"what": ", ".join(PackedStringArray(_draft.unread))}), 14, Look.TEXT_DIM))
	var steps: Array = _draft.get("actions", [])
	if _draft.ops.is_empty() and steps.is_empty():
		out.add_child(Kit.para(Kit.t("ui.law.nothing"), 15, Look.AMBER))
		return
	if not steps.is_empty():
		out.add_child(Kit.heading(Kit.t("ui.law.decisions")))
		out.add_child(Kit.dim(Kit.t("ui.law.decisions.about"), 14))
		for a in steps:
			out.add_child(Programme.step(a))
	if _draft.ops.is_empty():
		return
	out.add_child(LawVote.create(_draft))

func _policies() -> void:
	var list: Variant = await get_data("politics.policies")
	if list == null:
		return
	add(Kit.dim(Kit.t("ui.policies.about"), 15))
	var changed := Kit.col(8)
	add(changed)
	var domains := {}
	for p in list:
		if not domains.has(p.domain):
			domains[p.domain] = p.domain_name
	if _domain == "":
		_domain = args.get("domain", domains.keys()[0])
	var pick := Kit.flow([], 4)
	for d in domains:
		var b := Kit.button(domains[d], func() -> void:
			_domain = d
			reload())
		b.toggle_mode = true
		b.set_pressed_no_signal(d == _domain)
		pick.add_child(b)
	add(pick)
	for p in list:
		if p.domain == _domain:
			add(_knob(p, changed))
	_changed_card(changed)

func _knob(p: Dictionary, changed: VBoxContainer) -> Control:
	var now: float = _knobs.get(p.id, {"value": p.value}).value
	var pct: bool = p.unit in ["share", "gdp", "rate", "percent", "level"]
	var k := 100.0 if pct else 1.0
	var c := Kit.col(2)
	var shown := Kit.number(I18n.num(now * k, _digits(p, k)) + ("%" if pct else ""))
	c.add_child(Kit.row([Kit.wide(Kit.text(p.name)), Kit.text(Kit.t("ui.now") + " " + str(p.shown), 13, Look.TEXT_DIM), shown]))
	var s := HSlider.new()
	s.min_value = p.min * k
	s.max_value = p.max * k
	s.step = 1.0 if p.unit == "bool" else maxf((p.max - p.min) * k / 400.0, 0.0001)
	s.value = now * k
	s.editable = Game.can_act() and Game.sees(Game.me())
	s.value_changed.connect(func(v: float) -> void:
		shown.text = I18n.num(v, _digits(p, k)) + ("%" if pct else "")
		_knobs[p.id] = {"value": v / k, "name": p.name}
		if absf(v / k - p.value) < (p.max - p.min) / 500.0:
			_knobs.erase(p.id))
	s.drag_ended.connect(func(_c: bool) -> void: _changed_card(changed))
	c.add_child(s)
	return c

func _digits(p: Dictionary, k: float) -> int:
	var span: float = (p.max - p.min) * k
	return 2 if span <= 5 else (1 if span <= 100 else 0)

func _changed_card(box: VBoxContainer) -> void:
	Kit.clear(box)
	if _knobs.is_empty():
		return
	var ops: Array = []
	for id in _knobs:
		ops.append({"op": "set_policy", "policy": id, "value": _knobs[id].value})
	var names: Array = _knobs.values().map(func(x: Dictionary) -> String: return x.name)
	box.add_child(LawVote.create({"title": Kit.t("ui.law.change_title", {"what": ", ".join(names.slice(0, 3))}), "ops": ops, "text": ""}))
	box.add_child(Kit.button(Kit.t("ui.law.reset"), func() -> void:
		_knobs.clear()
		reload()))

func _bills() -> void:
	var list: Variant = await get_data("politics.bills")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_bills"), 15))
	for b in list.slice(0, 40):
		add(Kit.card(_bill(b)))

func _bill(b: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.para(b.title, 17, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("stage." + str(b.stage).to_snake_case()), 14, Look.AMBER if str(b.stage).to_lower() == "debate" else Look.TEXT_DIM)]))
	c.add_child(Kit.row([Kit.entity(b.proposer.ref, b.proposer.name, 14), Kit.dim(I18n.date(int(b.introduced)) + (" → " + I18n.date(int(b.vote_on)) if b.vote_on != null else ""), 14)]))
	for x in b.changes:
		c.add_child(Kit.para("• " + str(x), 15))
	if b.path.waiting:
		c.add_child(Kit.para(b.path.step_name, 15, Look.AMBER))
	var note: Variant = b.path.get("reading")
	if note != null:
		c.add_child(Kit.para(Kit.t("committees.reading." + str(note.advice), {"panel": note.name, "yes": int(note.yes), "no": int(note.all) - int(note.yes)}), 15, Look.TEXT_DIM if note.advice == "passed" else Look.AMBER))
	if b.path.upper != null:
		c.add_child(Kit.text(Kit.t("powers.upper_result", {"yes": int(b.path.upper.yes), "needed": int(b.path.upper.needed)}), 15, Look.TEXT_DIM))
	if b.has("result"):
		c.add_child(Kit.text(Kit.t("ui.vote_result", {"yes": int(b.result.yes), "no": int(b.result.no), "needed": int(b.result.needed)}), 15, Look.TEXT_DIM))
	if b.has("chance"):
		var detail := Kit.col(8)
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.vote_forecast", {"yes": int(b.yes), "needed": int(b.needed)}), 15)), Kit.number(I18n.percent(b.chance, 0), Look.score(b.chance * 2 - 1))]))
		c.add_child(Kit.flow([
			Kit.button(Kit.t("ui.details"), func() -> void: _bill_details(int(b.id), detail)),
			Panels.act("politics.negotiate", {"bill": int(b.id)}, Kit.t("ui.negotiate")),
			Panels.act("politics.position", {"bill": int(b.id)}, Kit.t("ui.position")),
			Panels.act("politics.withdraw", {"bill": int(b.id)}, Kit.t("ui.withdraw")),
		], 6))
		c.add_child(detail)
	return c

func _bill_details(id: int, box: VBoxContainer) -> void:
	if box.get_child_count() > 0:
		Kit.clear(box)
		return
	var r: Dictionary = await Net.ask("politics.bill", {"bill": id, "country": Game.me()})
	if r.ok and is_instance_valid(box):
		var h := Hemicycle.new()
		var step := str(r.result.path.step).to_lower()
		var upper: bool = r.result.forecast.upper != null and step == "upper"
		h.show_parties([])
		box.add_child(h)
		box.add_child(Kit.dim(Kit.t("powers.seats_help"), 13))
		_people(h, r.result.forecast.parties.map(func(p: Dictionary) -> Dictionary: return p.party), id, "upper" if upper else "lower")
		box.add_child(LawVote.forecast_view(r.result.forecast, id))
		if Game.can_act():
			var hard: Array = r.result.forecast.parties.filter(func(p: Dictionary) -> bool: return not p["for"] and int(p.seats) > 0)
			if not hard.is_empty():
				box.add_child(Kit.text(Kit.t("ui.persuade"), 15, Look.TEXT_DIM))
				box.add_child(Kit.flow(hard.map(func(p: Dictionary) -> Control: return Kit.button(p.party.short, func() -> void: _offer(id, p.party))), 6))
		box.add_child(LawVote.exposure_view(r.result.exposure))

func _offer(bill: int, party: Dictionary) -> void:
	var r: Dictionary = await Net.ask("politics.offer", {"bill": bill, "party": party.ref, "country": Game.me()})
	if not r.ok:
		Game.notice.emit(r.error, true)
	elif r.result == null:
		Game.notice.emit(Kit.t("ui.no_offer", {"party": party.name}), true)
	else:
		Game.open_panel.emit("action", {"action": "politics.negotiate", "params": r.result.params})

func _laws() -> void:
	var list: Variant = await get_data("politics.laws")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_laws"), 15))
	for l in list.slice(0, 60):
		var c := Kit.col(4)
		c.add_child(Kit.row([Kit.para(l.title, 16, Look.TEXT_DIM if l.repealed else Look.TEXT), Kit.text(I18n.date(int(l.date)), 14, Look.TEXT_DIM)]))
		for x in l.changes:
			c.add_child(Kit.para("• " + str(x), 14, Look.TEXT_DIM))
		if l.reversible and Game.can_act():
			c.add_child(Kit.row([Panels.act("politics.repeal", {"law": int(l.id)}, Kit.t("ui.repeal"))]))
		add(Kit.card(c))

func _elections() -> void:
	var e: Variant = await get_data("politics.elections")
	if e == null:
		return
	if e.next != null:
		add(Kit.para(Kit.t("ui.next_election", {"date": I18n.date(int(e.next))}), 17))
	var polls: Array = e.polls.filter(func(x: Dictionary) -> bool: return x.polls > 0.004)
	polls.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.polls > b.polls)
	for x in polls:
		add(Kit.row([Kit.wide(Panels.party_tag(x.party)), Kit.bar(x.polls * 2, Color(str(x.party.color)), 10, 180), Kit.number(I18n.percent(x.polls)), Kit.number(Kit.signed(x.polls - x.vote), Look.score(signf(x.polls - x.vote)))]))
	section(Kit.t("ui.past_elections"))
	for x in e.past:
		add(Kit.row([Kit.wide(Kit.text("%s, %s" % [x.kind_name, I18n.date(int(x.date))])), Panels.party_tag(x.winner) if x.winner != null else Kit.fill(), Kit.number(Kit.t("ui.turnout") + " " + I18n.percent(x.turnout, 0))]))
