extends RefCounted

const VIEWS := ["council", "sanctions", "fund", "court", "membership"]

static func fill(p: PanelBase) -> void:
	var o: Variant = await p.get_data("nations.orgs")
	if o == null:
		return
	var view: String = p.args.get("orgs", "council")
	var bar := Kit.flow([], 6)
	for v in VIEWS:
		bar.add_child(Cards.skip(Kit.button(Kit.t("ui.orgs.view." + v), func() -> void:
			p.args["orgs"] = v
			p.reload(), v == view)))
	p.add(bar)
	match view:
		"council": _council(p, o)
		"sanctions": _sanctions(p, o)
		"fund": _fund(p, o)
		"court": _court(p, o)
		_: _membership(p, o)

static func _names(list: Array, size := 14) -> Control:
	var f := Kit.flow([], 12)
	for c in list:
		var one := Panels.country(int(c), size)
		one.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		f.add_child(one)
	return f

static func _council(p: PanelBase, o: Dictionary) -> void:
	p.add(Cards.attach(Kit.para(Kit.t("ui.orgs.council_about"), 14, Look.TEXT_DIM), "council_seat"))
	var seats := Kit.flow([], 14)
	for s in o.council:
		var c := Kit.col(0)
		c.custom_minimum_size.x = 172
		var name_box := Control.new()
		name_box.clip_contents = true
		name_box.custom_minimum_size = Vector2(172, 22)
		var name_row := Panels.country(int(s.country), 15)
		name_row.size = name_box.custom_minimum_size
		var name_link: Button = name_row.get_child(1)
		name_link.clip_text = true
		name_link.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		name_link.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_box.add_child(name_row)
		name_box.tooltip_text = Game.country_name(int(s.country))
		c.add_child(name_box)
		var note: String = Kit.t("ui.orgs.permanent") if s.permanent else Kit.t("ui.orgs.until", {"date": I18n.date(int(s.until))})
		if s.permanent and int(s.vetoes) > 0:
			note += " · " + Kit.t("ui.orgs.vetoes", {"n": int(s.vetoes)})
		c.add_child(Kit.term(note, "council_seat", 12, Look.AMBER if s.permanent else Look.TEXT_DIM))
		seats.add_child(c)
	p.add(Kit.card(seats))
	if not o.next_council.is_empty():
		p.add(Kit.row([Kit.term(Kit.t("ui.orgs.next_council"), "council_seat", 14, Look.TEXT_DIM), _names(o.next_council)]))
	if Game.can_act():
		var acts := Kit.flow([Panels.act("nations.resolution")], 6)
		if o.me != null and not o.me.permanent and not o.me.on_council and not o.me.running and not o.next_council.has(float(Game.me())):
			acts.add_child(Panels.act("nations.candidacy"))
		p.add(acts)
	var open: Array = o.drafts.filter(func(d: Dictionary) -> bool: return d.stage == "tabled")
	p.section(Kit.t("ui.orgs.drafts"))
	if open.is_empty():
		p.add(Kit.dim(Kit.t("ui.orgs.no_drafts"), 15))
	for d in open:
		p.add(_draft(d))
	p.section(Kit.t("ui.orgs.agenda"))
	if o.agenda.is_empty():
		p.add(Kit.dim(Kit.t("ui.orgs.no_agenda"), 15))
	for x in o.agenda.slice(0, 8):
		p.add(_issue(x))
	var closed: Array = o.drafts.filter(func(d: Dictionary) -> bool: return d.stage != "tabled")
	if not closed.is_empty():
		p.section(Kit.t("ui.orgs.history"))
		for d in closed.slice(0, 12):
			p.add(_draft(d))

static func _issue(x: Dictionary) -> Control:
	var c := Kit.col(6)
	var who := Kit.row([Panels.country(int(x.target)), Kit.wide(Kit.term(x.text, "un_gravity", 15, Look.TEXT_DIM)), Kit.term(Kit.t("ui.orgs.gravity"), "un_gravity", 13, Look.TEXT_DIM), Cards.attach(Kit.bar(x.gravity, Look.RED, 8, 80), "un_gravity")])
	c.add_child(who)
	if x.victim != null:
		c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.victim"), "un_gravity", 13, Look.TEXT_DIM), Panels.country(int(x.victim), 14)], 6))
	var f := Kit.flow([], 6)
	for k in x.options:
		var label: String = "%s · %d" % [(k.scope_text if k.kind == "sanctions" else k.text), int(k.yes)]
		if not k.vetoes.is_empty():
			label += " · " + Kit.t("ui.orgs.veto")
		var b := Panels.act("nations.resolution", {"country": int(x.target), "kind": k.kind, "forum": "council"}.merged({"scope": k.scope} if k.kind == "sanctions" else {}), label)
		b.add_theme_font_size_override("font_size", 13)
		b.add_theme_color_override("font_color", Look.GREEN if k.passes else (Look.RED if not k.vetoes.is_empty() else Look.TEXT_DIM))
		b.tooltip_text = Kit.t("ui.orgs.passes") if k.passes else (Kit.t("ui.orgs.veto_by", {"list": ", ".join(k.vetoes.map(func(v: float) -> String: return Game.country_name(int(v))))}) if not k.vetoes.is_empty() else Kit.t("ui.orgs.too_few"))
		f.add_child(b)
	c.add_child(f)
	return Kit.card(c)

static func _draft(d: Dictionary) -> Control:
	var c := Kit.col(7)
	var open: bool = d.stage == "tabled"
	var colour: Color = Look.GREEN if d.stage == "passed" else (Look.AMBER if open else Look.RED)
	var state: String = Kit.t("ui.orgs.vote_on", {"date": I18n.date(int(d.vote_on))}) if open else Kit.t("ui.orgs.stage." + d.stage) + " · " + I18n.date(int(d.closed))
	c.add_child(Kit.row([Panels.country(int(d.target)), Kit.wide(Kit.term(d.text, "un_draft", 16)), Kit.term(state, "un_draft", 14, colour)]))
	var line: String = Kit.t("ui.orgs.reason", {"matter": d.matter})
	if d.sponsor != null:
		line += " · " + Kit.t("ui.orgs.sponsor", {"country": Game.country_name(int(d.sponsor))})
	if d.assembly:
		line += " · " + Kit.t("ui.orgs.assembly")
	c.add_child(Cards.attach(Kit.para(line, 14, Look.TEXT_DIM), "un_draft"))
	var tally: String = Kit.t("ui.orgs.tally", {"yes": int(d.yes), "no": int(d.no)})
	if open:
		tally = Kit.t("ui.orgs.forecast") + " " + tally
		if d.unknown > 0:
			tally += ", " + Kit.t("ui.orgs.unknown", {"n": int(d.unknown)})
		if d.passes or not d.vetoes.is_empty() or d.unknown == 0:
			tally += " · " + (Kit.t("ui.orgs.passes") if d.passes else (Kit.t("ui.orgs.veto_likely") if not d.vetoes.is_empty() else Kit.t("ui.orgs.too_few")))
	c.add_child(Kit.term(tally, "un_draft", 15, Look.GREEN if d.passes else Look.TEXT))
	if not d.ballots.is_empty():
		c.add_child(_ballots(d.ballots, int(d.id) if open else -1))
	if open and Game.can_act():
		var f := Kit.flow([], 6)
		if d.voting:
			var words := {"yes": 1, "no": -1, "abstain": 0}
			for v in ["yes", "no", "abstain"]:
				var label: String = Kit.t("ui.orgs.cast." + v)
				if v == "no" and d.may_veto:
					label = Kit.t("ui.orgs.cast.veto")
				if d.mine != null and int(d.mine) == int(words[v]):
					label += " ✓"
				f.add_child(Panels.act("nations.vote", {"draft": int(d.id), "vote": v}, label))
			if d.may_veto and d.warned.is_empty():
				f.add_child(Panels.act("nations.veto_threat", {"draft": int(d.id)}))
		f.add_child(Panels.act("nations.lobby", {"draft": int(d.id)}))
		c.add_child(f)
	return Kit.card(c)

static func _ballots(list: Array, draft := -1, topic := "un_draft") -> Control:
	var f := Kit.flow([], 12)
	for b in list:
		var colour := Look.TEXT_DIM
		var word := Kit.t("ui.orgs.unsure")
		if b.vote != null:
			var v := int(b.vote)
			colour = Look.GREEN if v > 0 else (Look.RED if v < 0 else Look.TEXT)
			word = Kit.t("ui.orgs.veto") if b.veto else Kit.t("ui.orgs.word." + ("yes" if v > 0 else ("no" if v < 0 else "abstain")))
		var iso: String = Game.defs.countries[int(b.country)].iso3
		var who: Control = Kit.text(iso, 14)
		if draft >= 0 and int(b.country) != Game.me() and Game.can_act():
			who = Kit.link(iso, func() -> void: Game.open_panel.emit("action", {"action": "nations.lobby", "params": {"draft": draft, "country": int(b.country)}}), 14)
		var cell := Kit.told([Panels.swatch(int(b.country), 20), who, Kit.text(word, 13, colour)], topic, "", 5)
		cell.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		cell.mouse_filter = Control.MOUSE_FILTER_PASS
		var why: Array = b.why.map(func(w: Dictionary) -> String: return "%s %s" % [Kit.signed(w.value), w.text])
		cell.tooltip_text = Game.country_name(int(b.country)) + ("\n" + "\n".join(why) if not why.is_empty() else "\n" + Kit.t("ui.orgs.no_insight"))
		f.add_child(cell)
	return f

static func _sanctions(p: PanelBase, o: Dictionary) -> void:
	p.section(Kit.t("ui.orgs.regimes"))
	if o.regimes.is_empty():
		p.add(Kit.dim(Kit.t("ui.orgs.no_regimes"), 15))
	for r in o.regimes:
		var c := Kit.col(5)
		c.add_child(Kit.row([Panels.country(int(r.target)), Kit.wide(Kit.term(r.scope, "un_sanctions")), Kit.term(Kit.t("ui.orgs.since", {"date": I18n.date(int(r.since))}), "un_sanctions", 13, Look.TEXT_DIM)]))
		c.add_child(Cards.attach(Kit.para(Kit.t("ui.orgs.enforcing", {"n": int(r.enforcing), "date": I18n.date(int(r.review))}), 14, Look.TEXT_DIM), "un_sanctions"))
		if not r.evaders.is_empty():
			c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.evaders"), "un_sanctions", 14, Look.AMBER), _names(r.evaders.map(func(e: Dictionary) -> float: return e.country))]))
		if r.on_us:
			c.add_child(Kit.term(Kit.t("ui.orgs.on_us"), "un_sanctions", 15, Look.RED))
		elif Game.can_act():
			var f := Kit.flow([], 6)
			f.add_child(Panels.act("nations.regime_policy", {"regime": int(r.id), "step": "enforce" if r.evading else "evade"}, Kit.t("ui.orgs.enforce" if r.evading else "ui.orgs.evade")))
			f.add_child(Panels.act("nations.resolution", {"country": int(r.target), "kind": "lift", "forum": "council"}, Kit.t("ui.orgs.propose_lift")))
			c.add_child(f)
		p.add(Kit.card(c))
	if not o.mandates.is_empty():
		p.section(Kit.t("ui.orgs.mandates"))
		for m in o.mandates:
			p.add(Kit.row([Panels.country(int(m.target)), Kit.wide(Kit.term(m.text, "un_mandate")), Kit.term(Kit.t("ui.orgs.valid", {"date": I18n.date(int(m.until))}), "un_mandate", 13, Look.TEXT_DIM)]))
	p.section(Kit.t("ui.orgs.missions"))
	if o.missions.is_empty():
		p.add(Kit.dim(Kit.t("ui.orgs.no_missions"), 15))
	for m in o.missions:
		var c := Kit.col(5)
		c.add_child(Kit.row([Panels.country(int(m.host)), Kit.wide(Kit.term(Kit.t("ui.orgs.waiting") if m.waiting else Kit.t("ui.orgs.troops", {"n": I18n.num(m.troops, 0), "of": I18n.num(m.wanted, 0)}), "peace_mission", 15, Look.AMBER if m.waiting else Look.TEXT)), Kit.term(Kit.t("ui.orgs.since", {"date": I18n.date(int(m.since))}), "peace_mission", 13, Look.TEXT_DIM)]))
		if not m.waiting:
			c.add_child(Kit.meter(Kit.t("ui.orgs.power"), m.power, Look.BLUE, "", "peace_mission"))
			c.add_child(Kit.term(Kit.t("ui.orgs.dead", {"n": int(m.dead)}), "peace_mission", 14, Look.TEXT_DIM))
			c.add_child(_names(m.from.map(func(x: Dictionary) -> float: return x.country), 13))
		if Game.can_act():
			var label: String = Kit.t("ui.orgs.our_troops", {"n": I18n.num(m.ours, 0)}) if m.ours != null else Kit.t("ui.orgs.send_troops")
			c.add_child(Kit.row([Panels.act("nations.peacekeepers", {"mission": int(m.id)}, label)]))
		p.add(Kit.card(c))

static func _usd(x: float) -> String:
	return Kit.t("ui.orgs.usd", {"n": I18n.num(x / 1000.0, 1)}) if x >= 1000.0 else Kit.t("ui.orgs.usd_small", {"n": I18n.num(x, 0)})

static func _fund(p: PanelBase, o: Dictionary) -> void:
	p.add(Cards.attach(Kit.para(Kit.t("ui.orgs.fund_about"), 14, Look.TEXT_DIM), "world_body.fund"))
	if o.trouble != null:
		var c := Kit.col(5)
		c.add_child(Kit.meter(Kit.t("ui.orgs.need"), minf(o.trouble.need, 1.0), Look.RED if o.trouble.need > 0.2 else Look.GREEN, "", "fund_need"))
		c.add_child(Kit.reasons(o.trouble.why, 1.0, "fund_reason"))
		c.add_child(Kit.term(Kit.t("ui.orgs.quota", {"x": I18n.percent(o.trouble.quota, 2)}), "fund_quota", 14, Look.TEXT_DIM))
		if Game.can_act():
			c.add_child(Kit.flow([Panels.act("nations.fund_program"), Panels.act("nations.bank_loan")], 6))
		p.add(Kit.card(c))
	p.section(Kit.t("ui.orgs.programmes"))
	if o.programmes.is_empty():
		p.add(Kit.dim(Kit.t("ui.orgs.no_programmes"), 15))
	for q in o.programmes:
		p.add(_programme(q))
	if not o.loans.is_empty():
		p.section(Kit.t("ui.orgs.loans"))
		for l in o.loans:
			p.add(Kit.row([Panels.country(int(l.country)), Kit.wide(Kit.term(l.sector, "fund_loan")), Kit.term(Kit.t("ui.orgs.drawn", {"x": _usd(l.drawn_usd), "of": _usd(l.total_usd)}), "fund_loan", 14, Look.RED if l.halted else Look.TEXT_DIM)]))
	if not o.disputes.is_empty():
		p.section(Kit.t("ui.orgs.disputes"))
	else:
		p.add(Kit.gap(2))
	if Game.can_act():
		p.add(Kit.flow([Panels.act("nations.trade_case")], 6))
	for d in o.disputes:
		var c := Kit.col(5)
		c.add_child(Kit.row([Panels.country(int(d.from)), Kit.text("→", 15, Look.TEXT_DIM), Panels.country(int(d.to)), Kit.term(Kit.t("ui.orgs.dispute." + d.state), "trade_dispute", 14, Look.AMBER)]))
		c.add_child(Kit.reasons(d.why, 1.0, "trade_dispute"))
		p.add(Kit.card(c))

static func _programme(q: Dictionary) -> Control:
	var c := Kit.col(6)
	var colour: Color = {"active": Look.GREEN, "held": Look.AMBER, "asked": Look.AMBER, "refused": Look.RED, "broken": Look.RED}.get(q.phase, Look.TEXT_DIM)
	c.add_child(Kit.row([Panels.country(int(q.country)), Kit.fill(), Kit.term(Kit.t("ui.orgs.phase." + q.phase), "fund_programme", 15, colour)]))
	c.add_child(Cards.attach(Kit.para(Kit.t("ui.orgs.programme_line", {"total": _usd(q.total_usd), "drawn": _usd(q.drawn_usd), "owed": _usd(q.owed_usd), "paid": int(q.paid), "of": int(q.parts)}), 14, Look.TEXT_DIM), "fund_programme"))
	if q.phase in ["active", "held"]:
		c.add_child(Kit.term(Kit.t("ui.orgs.next_review", {"date": I18n.date(int(q.next))}), "fund_programme", 14, Look.TEXT_DIM))
	for x in q.conditions:
		var mine: bool = int(q.country) == Game.me() and not x.met and q.phase in ["active", "held"] and Game.can_act()
		var r := Kit.row([Kit.text("✓" if x.met else "•", 16, Look.GREEN if x.met else Look.AMBER), Kit.wide(Kit.term(x.text, "fund_programme")), Kit.term(Kit.t("ui.orgs.due", {"date": I18n.date(int(x.due))}), "fund_programme", 13, Look.TEXT_DIM)])
		if mine:
			r.add_child(Panels.act("nations.fund_comply", {"condition": x.key}, Kit.t("ui.orgs.comply")))
		c.add_child(r)
	if not q.ballots.is_empty():
		c.add_child(Kit.term(Kit.t("ui.orgs.creditors", {"x": I18n.percent(q.support, 0)}), "fund_programme", 14, Look.TEXT_DIM))
		c.add_child(_ballots(q.ballots.slice(0, 12), -1, "fund_programme"))
	return Kit.card(c)

static func _court(p: PanelBase, o: Dictionary) -> void:
	p.section(Kit.t("ui.orgs.cases"))
	if Game.can_act():
		p.add(Kit.flow([Panels.act("nations.evidence")], 6))
	if o.cases.is_empty():
		p.add(Kit.dim(Kit.t("ui.orgs.no_cases"), 15))
	for d in o.cases:
		var c := Kit.col(6)
		c.add_child(Kit.row([Panels.country(int(d.country)), Kit.fill(), Kit.term(Kit.t("ui.orgs.trial." + d.stage), "court_case", 15, Look.RED if d.stage == "indicted" else Look.AMBER)]))
		if d.victim != null:
			c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.victim"), "court_case", 13, Look.TEXT_DIM), Panels.country(int(d.victim), 14)], 6))
		c.add_child(Kit.para(d.basis if d.basis != null else Kit.t("ui.orgs.no_basis"), 14, Look.TEXT_DIM if d.basis != null else Look.AMBER))
		c.add_child(Kit.meter(Kit.t("ui.orgs.evidence"), d.evidence, Look.RED if d.evidence > 0.6 else Look.AMBER, Kit.t("ui.orgs.evidence_tip"), "court_case"))
		c.add_child(Kit.reasons(d.facts, 1.0, "court_fact"))
		for s in d.suspects:
			var line: String = Kit.t("ui.orgs.custody." + s.fate)
			if s.fate == "wanted" and s.protected:
				line += " · " + Kit.t("ui.orgs.protected")
			var extra: Control = null
			if int(d.country) == Game.me() and s.fate == "wanted" and not s.protected and Game.can_act():
				extra = Panels.act("nations.surrender_suspect", {"person": s.id}, Kit.t("ui.orgs.surrender"))
			c.add_child(Panels.person_row(s.merged({"position": line}), extra))
		p.add(Kit.card(c))
	p.section(Kit.t("ui.orgs.atom"))
	p.add(Kit.para(Kit.t("ui.orgs.atom_about"), 14, Look.TEXT_DIM))
	var rows: Array = []
	for a in o.atom:
		rows.append([Panels.country(int(a.country)), Kit.text(Kit.t("ui.orgs.access." + a.access), 14, Look.GREEN if a.access == "full" else (Look.AMBER if a.access == "limited" else Look.RED)), I18n.percent(a.doubt, 0), I18n.date(int(a.reported)) if a.reported != null else "—"])
	p.add(Kit.table([Kit.t("ui.country"), Kit.t("ui.orgs.access"), Kit.t("ui.orgs.doubt"), Kit.t("ui.orgs.report")], rows, [], ["", "atom_access", "atom_doubt/{}", "atom_access"], o.atom.map(func(a: Dictionary) -> String: return str(int(a.country)))))
	if not o.outside_atom.is_empty():
		p.add(Kit.row([Kit.term(Kit.t("ui.orgs.outside_atom"), "atom_access", 14, Look.TEXT_DIM), _names(o.outside_atom)]))
	if Game.can_act() and o.me != null and not o.me.permanent:
		p.add(Kit.flow([Panels.act("nations.inspectors")], 6))

static func _membership(p: PanelBase, o: Dictionary) -> void:
	if o.me != null:
		var c := Kit.col(6)
		c.add_child(Kit.meter(Kit.t("ui.orgs.isolation"), o.me.isolation, Look.RED, Kit.t("ui.orgs.isolation_tip"), "isolation_of/%d" % Game.me()))
		c.add_child(Kit.para(Kit.t("ui.orgs.isolation_tip"), 14, Look.TEXT_DIM))
		if o.me.arrears > 0:
			c.add_child(Kit.term(Kit.t("ui.orgs.arrears", {"n": int(o.me.arrears)}), "world_body.un", 14, Look.AMBER))
		if Game.can_act():
			c.add_child(Kit.flow([Panels.act("nations.dues", {"step": "pay" if o.me.withheld or o.me.arrears > 0 else "withhold"}, Kit.t("ui.orgs.pay_dues" if o.me.withheld or o.me.arrears > 0 else "ui.orgs.hold_dues")), Panels.act("nations.observers", {"step": "invite" if o.me.closed_polls else "refuse"}, Kit.t("ui.orgs.invite_observers" if o.me.closed_polls else "ui.orgs.refuse_observers"))], 6))
		p.add(Kit.card(c))
	for b in o.bodies:
		var c := Kit.col(5)
		var state: String = b.mine if b.mine != null else "out"
		var topic := "world_body." + str(b.id)
		c.add_child(Kit.row([Kit.wide(Kit.term(b.name, topic, 18, Look.TEXT, Look.ui_bold)), Kit.term(Kit.t("ui.orgs.standing." + state), topic, 14, Look.GREEN if state == "member" else (Look.RED if state == "suspended" else Look.TEXT_DIM))]))
		c.add_child(Kit.para(b.about, 14, Look.TEXT_DIM))
		var line: String = Kit.t("ui.orgs.members", {"n": int(b.members)})
		c.add_child(Kit.term(line, topic, 14, Look.TEXT_DIM))
		if b.head != null:
			c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.head"), topic, 14, Look.TEXT_DIM), Kit.entity(b.head.id, b.head.name, 14), Panels.country(int(b.head.country), 14)], 8))
		if not b.suspended.is_empty():
			c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.suspended"), topic, 14, Look.TEXT_DIM), _names(b.suspended)]))
		if Game.can_act():
			var step := "join" if state == "out" else "leave"
			c.add_child(Kit.row([Panels.act("nations.org", {"body": b.id, "step": step}, Kit.t("ui.orgs." + step))]))
		p.add(Kit.card(c))
	if not o.isolation.is_empty():
		p.section(Kit.t("ui.orgs.isolated"))
		for x in o.isolation:
			p.add(Kit.row([Kit.wide(Panels.country(int(x.country))), Cards.attach(Kit.bar(x.value, Look.RED, 8, 140), "isolation_of/%d" % int(x.country)), Kit.fixed(Kit.number(I18n.percent(x.value, 0), Look.TEXT, 16, "isolation_of/%d" % int(x.country)), 46)]))
