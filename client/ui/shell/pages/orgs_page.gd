class_name OrgsPage
extends RefCounted

const VIEWS := ["council", "sanctions", "fund", "court", "membership"]
const SEATS := 15.0
const NAME := 232.0
const VOTES := {1: "for", -1: "against", 0: "abstain"}

static func fill(p: PanelBase) -> void:
	var o: Variant = await p.get_data("nations.orgs")
	if o == null:
		return
	var view: String = p.args.get("orgs", "council")
	var bar := Kit.flow([], 6)
	for v: String in VIEWS:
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

static func _fold(shut: String, open: Callable, now := false) -> Control:
	var box := Kit.col(6)
	if now:
		box.add_child(open.call())
		return box
	box.add_child(Cards.skip(Kit.link(shut, func() -> void:
		Kit.clear(box)
		box.add_child(open.call()), 14)))
	return box

static func _council(p: PanelBase, o: Dictionary) -> void:
	p.add(Poster.note(Kit.t("ui.orgs.council_about")))
	var seats := GridContainer.new()
	seats.columns = 3
	seats.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	seats.add_theme_constant_override("h_separation", 16)
	seats.add_theme_constant_override("v_separation", 8)
	var order: Array = o.council.filter(func(s: Dictionary) -> bool: return s.permanent) + o.council.filter(func(s: Dictionary) -> bool: return not s.permanent)
	for s in order:
		var c := Kit.col(-3)
		c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		c.add_child(ForeignPage.whole(int(s.country)))
		var words: String = Kit.t("ui.orgs.permanent") if s.permanent else Kit.t("ui.orgs.until", {"date": I18n.date(int(s.until))})
		if s.permanent and int(s.vetoes) > 0:
			words += ", " + Kit.t("ui.orgs.vetoes", {"n": int(s.vetoes)})
		c.add_child(Kit.term(words, "council_seat", 13, Look.TEXT if s.permanent else Look.TEXT_DIM))
		seats.add_child(c)
	p.add(seats)
	if not o.next_council.is_empty():
		p.add(Kit.row([Poster.top(Kit.term(Kit.t("ui.orgs.next_council"), "council_seat", 14, Look.TEXT_DIM)), Kit.wide(ForeignPage.names(o.next_council))], 12))
	if Game.can_act():
		var acts: Array = [Panels.act("nations.resolution")]
		if o.me != null and not o.me.permanent and not o.me.on_council and not o.me.running and not o.next_council.has(float(Game.me())):
			acts.append(Panels.act("nations.candidacy"))
		p.offer(acts)
	p.section(Kit.t("ui.orgs.drafts"))
	var open: Array = o.drafts.filter(func(d: Dictionary) -> bool: return d.stage == "tabled")
	if open.is_empty():
		p.add(Poster.note(Kit.t("ui.orgs.no_drafts")))
	for d in open:
		p.add(_draft(p, d))
	p.section(Kit.t("ui.orgs.agenda"))
	if o.agenda.is_empty():
		p.add(Poster.note(Kit.t("ui.orgs.no_agenda")))
	else:
		p.add(Poster.note(Kit.t("shell.orgs.agenda")))
	for i in mini(8, o.agenda.size()):
		p.add(_issue(p, o.agenda[i], i == 0))
	var closed: Array = o.drafts.filter(func(d: Dictionary) -> bool: return d.stage != "tabled")
	if closed.is_empty():
		return
	p.section(Kit.t("ui.orgs.history"))
	for d in closed.slice(0, 12):
		p.add(_draft(p, d))

static func _issue(p: PanelBase, x: Dictionary, now: bool) -> Control:
	var c := Kit.col(4)
	c.add_child(Kit.row([Poster.hold(ForeignPage.whole(int(x.target)), NAME), Kit.wide(Kit.term(Poster.capital(str(x.text)), "un_gravity", 15)), Cards.attach(Poster.hold(ScaleBar.of([[float(x.gravity), Look.fill(Look.RED)]], 1.0, [], 12.0), 130), "un_gravity")], 10))
	if x.victim != null:
		c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.victim"), "un_gravity", 13, Look.TEXT_DIM), ForeignPage._who(int(x.victim), 14)], 8))
	c.add_child(_fold(Kit.t("shell.orgs.options"), func() -> Control: return _options(p, x), now))
	c.add_child(Kit.line())
	return c

static func _options(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(5)
	var list: Array = x.options.duplicate()
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.yes > b.yes if a.passes == b.passes else a.passes)
	for k in list:
		var preset: Dictionary = {"country": int(x.target), "kind": k.kind, "forum": "council"}.merged({"scope": k.scope} if k.kind == "sanctions" else {})
		var tone: Color = Look.GREEN if k.passes else Look.TEXT_DIM
		var end := Kit.row([], 4)
		end.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		for v in k.vetoes:
			end.add_child(Panels.swatch(int(v), 20))
		var told: String = Kit.t("ui.orgs.passes") if k.passes else Kit.t("ui.orgs.veto") if not k.vetoes.is_empty() else Kit.t("ui.orgs.too_few")
		var r := Kit.row([Kit.wide(Cards.attach(Kit.para(Poster.capital(str(k.scope_text if k.kind == "sanctions" else k.text)), 15), "un_draft")), Cards.attach(Poster.hold(ScaleBar.of([[float(k.yes), tone]], SEATS, [9.0], 12.0, Callable(), 3), 110), "un_draft"), Kit.fixed(Cards.attach(Kit.number(str(int(k.yes)), Look.TEXT, 15), "un_draft"), 24), Kit.fixed(Kit.row([Kit.term(told, "un_draft", 13, tone if k.passes else Look.RED if not k.vetoes.is_empty() else Look.TEXT_DIM), end], 6), 168)], 10)
		c.add_child(p.pick(r, "option:%d/%s/%s" % [int(x.target), k.kind, k.get("scope", "")], "%s: %s" % [Game.country_name(int(x.target)), k.scope_text if k.kind == "sanctions" else k.text], [Panels.act("nations.resolution", preset, Kit.t("shell.orgs.table"))] if Game.can_act() else []))
	return c

static func _draft(p: PanelBase, d: Dictionary) -> Control:
	var c := Kit.col(6)
	var open: bool = d.stage == "tabled"
	var passed: bool = d.stage == "passed"
	var state: String = Kit.t("ui.orgs.vote_on", {"date": I18n.date(int(d.vote_on))}) if open else Kit.t("ui.orgs.stage." + d.stage) + ", " + I18n.date(int(d.closed))
	c.add_child(Kit.row([Poster.hold(ForeignPage.whole(int(d.target)), NAME), Kit.wide(Cards.attach(Kit.para(Poster.capital(str(d.text)), 16, Look.TEXT, Look.ui_bold), "un_draft")), Kit.term(state, "un_draft", 14, Look.TEXT if open else Look.GREEN if passed else Look.RED)], 10))
	var line: String = Kit.t("ui.orgs.reason", {"matter": d.matter})
	if d.sponsor != null:
		line += ", " + Kit.t("ui.orgs.sponsor", {"country": Game.country_name(int(d.sponsor))})
	if d.assembly:
		line += ", " + Kit.t("ui.orgs.assembly")
	c.add_child(Cards.attach(Kit.para(line, 14, Look.TEXT_DIM), "un_draft"))
	var all := SEATS if not d.assembly else maxf(float(d.yes) + float(d.no) + float(d.unknown), 1.0)
	var tally: String = Kit.t("ui.orgs.tally", {"yes": int(d.yes), "no": int(d.no)})
	if open:
		tally = Kit.t("ui.orgs.forecast") + " " + tally
		if d.unknown > 0:
			tally += ", " + Kit.t("ui.orgs.unknown", {"n": int(d.unknown)})
		if d.passes or not d.vetoes.is_empty() or d.unknown == 0:
			tally += ", " + Kit.t("ui.orgs.passes" if d.passes else "ui.orgs.veto_likely" if not d.vetoes.is_empty() else "ui.orgs.too_few")
	var rest := maxf(0.0, all - float(d.yes) - float(d.no))
	c.add_child(Cards.attach(Kit.row([Poster.hold(ScaleBar.of([[float(d.yes), Look.TEXT], [rest, Look.NIGHT_RULE], [float(d.no), Look.fill(Look.RED)]], all, [float(d.needed)] if d.needed != null else [], 14.0, Callable(), 1), 230), Kit.para(tally, 14)], 12), "un_draft"))
	if not d.ballots.is_empty():
		c.add_child(_fold(Kit.t("shell.orgs.ballots"), func() -> Control: return _ballots(d.ballots), open))
	var acts: Array = []
	if open and Game.can_act():
		if d.voting:
			var words := {"yes": 1, "no": -1, "abstain": 0}
			for v: String in words:
				var label: String = Kit.t("ui.orgs.cast.veto" if v == "no" and d.may_veto else "ui.orgs.cast." + v)
				var b := Panels.act("nations.vote", {"draft": int(d.id), "vote": v}, label)
				if d.mine == null or int(d.mine) != int(words[v]):
					acts.append(b)
			if d.may_veto and d.warned.is_empty():
				acts.append(Panels.act("nations.veto_threat", {"draft": int(d.id)}))
		acts.append(Panels.act("nations.lobby", {"draft": int(d.id)}))
	return p.pick(c, "draft:%d" % int(d.id), str(d.text), acts)

static func _ballots(list: Array, topic := "un_draft") -> Control:
	var c := Kit.col(5)
	for v: Variant in [1, 0, -1, null]:
		var some: Array = list.filter(func(b: Dictionary) -> bool: return b.vote == null if v == null else b.vote != null and int(b.vote) == v)
		if some.is_empty():
			continue
		var f := Kit.flow([], 12)
		for b in some:
			f.add_child(_ballot(b, topic))
		var name := Kit.term(Kit.t("shell.orgs.vote." + ("unknown" if v == null else VOTES[v]), {"n": some.size()}), topic, 14, Look.TEXT_DIM)
		c.add_child(Kit.row([Poster.top(Kit.fixed(name, 120)), Kit.wide(f)], 10))
	return c

static func _ballot(b: Dictionary, topic: String) -> Control:
	var c := int(b.country)
	var iso: String = Game.defs.countries[c].iso3
	var tone: Color = Look.RED if b.veto else Look.TEXT
	var who: Control = Kit.text(iso, 14, tone)
	var cell := Kit.told([Panels.swatch(c, 20), who] + ([Kit.text(Kit.t("ui.orgs.veto"), 13, Look.RED)] if b.veto else []), topic, "", 5)
	cell.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	cell.mouse_filter = Control.MOUSE_FILTER_PASS
	var why: Array = b.why.map(func(w: Dictionary) -> String: return "%s %s" % [Kit.signed(w.value), w.text])
	cell.tooltip_text = Game.country_name(c) + "\n" + ("\n".join(why) if not why.is_empty() else Kit.t("ui.orgs.no_insight"))
	return cell

static func _sanctions(p: PanelBase, o: Dictionary) -> void:
	p.section(Kit.t("ui.orgs.regimes"))
	if o.regimes.is_empty():
		p.add(Poster.note(Kit.t("ui.orgs.no_regimes")))
	var all := float(Game.defs.countries.size())
	for r in o.regimes:
		var c := Kit.col(5)
		var head := Kit.row([Poster.hold(ForeignPage.whole(int(r.target)), NAME), Kit.wide(Cards.attach(Kit.para(Poster.capital(str(r.scope)), 16, Look.TEXT, Look.ui_bold), "un_sanctions")), Kit.term(Kit.t("ui.orgs.since", {"date": I18n.date(int(r.since))}), "un_sanctions", 13, Look.TEXT_DIM)], 10)
		c.add_child(head)
		c.add_child(Cards.attach(Kit.row([Poster.hold(ScaleBar.of([[float(r.enforcing), Book.ink("world")]], all, [], 12.0), 170), Kit.para(Kit.t("ui.orgs.enforcing", {"n": int(r.enforcing), "date": I18n.date(int(r.review))}), 14, Look.TEXT_DIM)], 12), "un_sanctions"))
		if not r.evaders.is_empty():
			c.add_child(Kit.row([Poster.top(Kit.term(Kit.t("ui.orgs.evaders"), "un_sanctions", 14, Look.RED)), Kit.wide(ForeignPage.members(r.evaders.map(func(e: Dictionary) -> float: return e.country)))], 10))
		if r.on_us:
			c.add_child(Kit.term(Kit.t("ui.orgs.on_us"), "un_sanctions", 15, Look.RED))
		var acts: Array = []
		if Game.can_act() and not r.on_us:
			acts = [Panels.act("nations.regime_policy", {"regime": int(r.id), "step": "enforce" if r.evading else "evade"}, Kit.t("ui.orgs.enforce" if r.evading else "ui.orgs.evade")), Panels.act("nations.resolution", {"country": int(r.target), "kind": "lift", "forum": "council"}, Kit.t("ui.orgs.propose_lift"))]
		p.add(p.pick(c, "regime:%d" % int(r.id), "%s: %s" % [Game.country_name(int(r.target)), r.scope], acts))
	if not o.mandates.is_empty():
		p.section(Kit.t("ui.orgs.mandates"))
		for m in o.mandates:
			p.add(Kit.row([Poster.hold(ForeignPage.whole(int(m.target)), NAME), Kit.wide(Kit.term(Poster.capital(str(m.text)), "un_mandate")), Kit.term(Kit.t("ui.orgs.valid", {"date": I18n.date(int(m.until))}), "un_mandate", 13, Look.TEXT_DIM)], 10))
	p.section(Kit.t("ui.orgs.missions"))
	if o.missions.is_empty():
		p.add(Poster.note(Kit.t("ui.orgs.no_missions")))
		return
	p.add(Poster.note(Kit.t("shell.orgs.soldier")))
	for m in o.missions:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(ForeignPage._who(int(m.host), 16)), Kit.term(Kit.t("ui.orgs.since", {"date": I18n.date(int(m.since))}), "peace_mission", 13, Look.TEXT_DIM)], 10))
		var men := float(m.troops) / 1000.0
		var parts: Array = [["soldier", Look.TEXT, men]]
		if float(m.wanted) >= float(m.troops) + 1000.0:
			parts.append(["soldier", Look.NIGHT_RULE, floorf(float(m.wanted) / 1000.0 - men)])
		c.add_child(Cards.attach(Kit.row([Kit.wide(Count.of(parts, 22.0)), Kit.text(Kit.t("ui.orgs.waiting") if m.waiting else Kit.t("ui.orgs.troops", {"n": I18n.num(m.troops, 0), "of": I18n.num(m.wanted, 0)}), 15, Look.RED if m.waiting else Look.TEXT)], 12), "peace_mission"))
		if not m.waiting:
			c.add_child(Poster.share(Poster.capital(Kit.t("ui.orgs.power")), float(m.power), Book.ink("world"), "peace_mission"))
			c.add_child(Kit.row([Poster.top(Kit.term(Kit.t("ui.orgs.dead", {"n": int(m.dead)}), "peace_mission", 14, Look.TEXT_DIM)), Kit.wide(ForeignPage.members(m.from.map(func(x: Dictionary) -> float: return x.country)))], 16))
		p.add(p.pick(c, "mission:%d" % int(m.id), Game.country_name(int(m.host)), [Panels.act("nations.peacekeepers", {"mission": int(m.id)}, Kit.t("ui.orgs.our_troops", {"n": I18n.num(m.ours, 0)}) if m.ours != null else Kit.t("ui.orgs.send_troops"))] if Game.can_act() else []))

static func _reasons(list: Array, topic: String) -> Control:
	var c := Kit.col(3)
	for w in list:
		var r := Poster.reason(Poster.capital(str(w.text)), float(w.value))
		if r != null:
			c.add_child(Cards.attach(r, topic))
	return c

static func _proofs(list: Array, topic: String) -> Control:
	var c := Kit.col(3)
	for w in list:
		var signs := Poster.hold(Count.of([["plus" if float(w.value) > 0.0 else "minus", Look.TEXT, Poster.weigh(float(w.value))]], 13.0, 16.0, 3), 48.0)
		c.add_child(Cards.attach(Kit.row([signs, Kit.para(Poster.capital(str(w.text)), 15)], 8), topic))
	return c

static func _fund(p: PanelBase, o: Dictionary) -> void:
	p.add(Poster.note(Kit.t("ui.orgs.fund_about")))
	if o.trouble != null:
		p.add(Poster.share(Poster.capital(Kit.t("ui.orgs.need")), clampf(o.trouble.need, 0.0, 1.0), Look.fill(Look.RED) if o.trouble.need > 0.2 else Look.TEXT, "fund_need"))
		if not o.trouble.why.is_empty():
			p.add(_reasons(o.trouble.why.map(func(w: Dictionary) -> Dictionary: return {"text": w.text, "value": -float(w.value)}), "fund_reason"))
		p.add(Cards.attach(Kit.para(Kit.t("ui.orgs.quota", {"x": I18n.percent(o.trouble.quota, 2)}), 15), "fund_quota"))
		if Game.can_act():
			p.offer([Panels.act("nations.fund_program"), Panels.act("nations.bank_loan")])
	p.section(Kit.t("ui.orgs.programmes"))
	if o.programmes.is_empty():
		p.add(Poster.note(Kit.t("ui.orgs.no_programmes")))
	for q in o.programmes:
		p.add(_programme(p, q))
	if not o.loans.is_empty():
		p.section(Kit.t("ui.orgs.loans"))
		for l in o.loans:
			p.add(Kit.row([Poster.hold(ForeignPage.whole(int(l.country)), NAME), Kit.wide(Kit.term(Poster.capital(str(l.sector)), "fund_loan")), Cards.attach(Poster.hold(ScaleBar.of([[float(l.drawn_usd), Look.fill(Look.RED) if l.halted else Book.ink("world")]], maxf(float(l.total_usd), 1.0), [], 12.0), 100), "fund_loan"), Kit.term(Kit.t("ui.orgs.drawn", {"x": _usd(l.drawn_usd), "of": _usd(l.total_usd)}), "fund_loan", 14, Look.RED if l.halted else Look.TEXT_DIM)], 10))
	p.section(Kit.t("ui.orgs.disputes"))
	if o.disputes.is_empty():
		p.add(Poster.note(Kit.t("shell.orgs.no_disputes")))
	for d in o.disputes:
		var c := Kit.col(5)
		c.add_child(Kit.row([ForeignPage._who(int(d.from)), Sign.of("onward", 13, Look.TEXT_DIM), ForeignPage._who(int(d.to)), Kit.term(Kit.t("ui.orgs.dispute." + d.state), "trade_dispute", 14, Look.TEXT_DIM)], 10))
		c.add_child(_proofs(d.why, "trade_dispute"))
		c.add_child(Kit.line())
		p.add(c)
	if Game.can_act():
		p.offer([Panels.act("nations.trade_case")])

static func _programme(p: PanelBase, q: Dictionary) -> Control:
	var c := Kit.col(7)
	var bad: bool = q.phase in ["refused", "broken", "held"]
	c.add_child(Kit.row([Kit.wide(ForeignPage._who(int(q.country), 17)), Kit.term(Poster.capital(Kit.t("ui.orgs.phase." + q.phase)), "fund_programme", 15, Look.RED if bad else Look.TEXT)], 10))
	c.add_child(Cards.attach(Kit.row([Poster.hold(Count.of([["coins", Look.TEXT, float(q.paid)], ["coins", Look.NIGHT_RULE, float(q.parts) - float(q.paid)]], 20.0), 210), Kit.para(Kit.t("ui.orgs.programme_line", {"total": _usd(q.total_usd), "drawn": _usd(q.drawn_usd), "owed": _usd(q.owed_usd), "paid": int(q.paid), "of": int(q.parts)}), 14, Look.TEXT_DIM)], 12), "fund_programme"))
	if q.phase in ["active", "held"]:
		c.add_child(Kit.term(Kit.t("ui.orgs.next_review", {"date": I18n.date(int(q.next))}), "fund_programme", 14, Look.TEXT_DIM))
	for x in q.conditions:
		var r := Kit.row([Sign.of("plus" if x.met else "minus", 13, Look.GREEN if x.met else Look.RED), Kit.wide(Cards.attach(Kit.para(Poster.capital(str(x.text)), 15), "fund_programme")), Kit.term(Kit.t("shell.orgs.met") if x.met else Kit.t("ui.orgs.due", {"date": I18n.date(int(x.due))}), "fund_programme", 13, Look.TEXT_DIM)], 10)
		var due: bool = int(q.country) == Game.me() and not x.met and q.phase in ["active", "held"] and Game.can_act()
		c.add_child(p.pick(r, "condition:%s" % x.key, str(x.text), [Panels.act("nations.fund_comply", {"condition": x.key}, Kit.t("ui.orgs.comply"))] if due else []))
	if not q.ballots.is_empty():
		c.add_child(Poster.share(Kit.t("shell.orgs.creditors"), float(q.support), Look.TEXT, "fund_programme"))
		c.add_child(_fold(Kit.t("shell.orgs.ballots"), func() -> Control: return _ballots(q.ballots, "fund_programme")))
	c.add_child(Kit.line())
	return c

static func _court(p: PanelBase, o: Dictionary) -> void:
	p.section(Kit.t("ui.orgs.cases"))
	if o.cases.is_empty():
		p.add(Poster.note(Kit.t("ui.orgs.no_cases")))
	for d in o.cases:
		var c := Kit.col(7)
		c.add_child(Kit.row([Kit.wide(ForeignPage._who(int(d.country), 17)), Kit.term(Poster.capital(Kit.t("ui.orgs.trial." + d.stage)), "court_case", 15, Look.RED if d.stage == "indicted" else Look.TEXT)], 10))
		if d.victim != null:
			c.add_child(Kit.row([Kit.term(Kit.t("ui.orgs.victim"), "court_case", 14, Look.TEXT_DIM), ForeignPage._who(int(d.victim))], 8))
		c.add_child(Cards.attach(Kit.para(Poster.capital(str(d.basis)) if d.basis != null else Kit.t("ui.orgs.no_basis"), 14, Look.TEXT_DIM if d.basis != null else Look.RED), "court_case"))
		c.add_child(Poster.line(Poster.capital(Kit.t("ui.orgs.evidence")), ScaleBar.of([[float(d.evidence), Book.ink("world")]], 1.0, [0.25, 0.6], 14.0), I18n.percent(d.evidence, 0), "court_case"))
		c.add_child(Poster.note(Kit.t("shell.orgs.evidence")))
		c.add_child(_proofs(d.facts, "court_fact"))
		for s in d.suspects:
			var line: String = Kit.t("ui.orgs.custody." + s.fate)
			if s.fate == "wanted" and s.protected:
				line += ", " + Kit.t("ui.orgs.protected")
			var ours: bool = int(d.country) == Game.me() and s.fate == "wanted" and not s.protected and Game.can_act()
			c.add_child(p.pick(Panels.person_row(s.merged({"position": line})), str(s.id), str(s.name), [Panels.act("nations.surrender_suspect", {"person": s.id}, Kit.t("ui.orgs.surrender"))] if ours else []))
		c.add_child(Kit.line())
		p.add(c)
	if Game.can_act():
		p.offer([Panels.act("nations.evidence")])
	p.section(Kit.t("ui.orgs.atom"))
	p.add(Poster.note(Kit.t("ui.orgs.atom_about")))
	var rows: Array = []
	for a in o.atom:
		var at := "atom_doubt/%d" % int(a.country)
		rows.append({"cells": [ForeignPage._who(int(a.country)), Kit.term(Kit.t("ui.orgs.access." + a.access), "atom_access", 15, Look.TEXT if a.access == "full" else Look.RED), Cards.attach(ScaleBar.of([[float(a.doubt), Look.fill(Look.RED)]], 1.0, [], 12.0), at), MarketPage.figure(I18n.percent(a.doubt, 0), at), Kit.term(I18n.date(int(a.reported)) if a.reported != null else "–", "atom_access", 14, Look.TEXT_DIM)],
			"by": [Game.country_name(int(a.country)), str(a.access), float(a.doubt), float(a.doubt), float(a.reported) if a.reported != null else 0.0]})
	if not rows.is_empty():
		p.add(Ledger.of([{"name": Kit.t("ui.country")}, {"name": Kit.t("ui.orgs.access"), "wide": 96.0, "topic": "atom_access"}, {"name": Kit.t("ui.orgs.doubt"), "wide": 110.0, "topic": "atom_doubt"}, {"name": "", "wide": 44.0, "figure": true, "sorts": false}, {"name": Kit.t("ui.orgs.report"), "wide": 128.0, "topic": "atom_access"}], rows, 2))
	if not o.outside_atom.is_empty():
		p.add(Kit.row([Poster.top(Kit.term(Kit.t("ui.orgs.outside_atom"), "atom_access", 14, Look.TEXT_DIM)), Kit.wide(ForeignPage.names(o.outside_atom))], 12))
	if Game.can_act() and o.me != null and not o.me.permanent:
		p.offer([Panels.act("nations.inspectors")])

static func _membership(p: PanelBase, o: Dictionary) -> void:
	if o.me != null:
		p.add(Poster.share(Poster.capital(Kit.t("ui.orgs.isolation")), float(o.me.isolation), Look.fill(Look.RED), "isolation_of/%d" % Game.me()))
		p.add(Poster.note(Kit.t("ui.orgs.isolation_tip")))
		if o.me.arrears > 0:
			p.add(Kit.term(Kit.t("ui.orgs.arrears", {"n": int(o.me.arrears)}), "world_body.un", 15, Look.RED))
		if Game.can_act():
			var owes: bool = o.me.withheld or o.me.arrears > 0
			p.offer([Panels.act("nations.dues", {"step": "pay" if owes else "withhold"}, Kit.t("ui.orgs.pay_dues" if owes else "ui.orgs.hold_dues")), Panels.act("nations.observers", {"step": "invite" if o.me.closed_polls else "refuse"}, Kit.t("ui.orgs.invite_observers" if o.me.closed_polls else "ui.orgs.refuse_observers"))])
	var all := float(Game.defs.countries.size())
	for b in o.bodies:
		var state: String = b.mine if b.mine != null else "out"
		var topic := "world_body." + str(b.id)
		p.section(str(b.name), topic)
		p.add(Poster.note(str(b.about)))
		var words := Kit.t("ui.orgs.members", {"n": int(b.members)})
		var r := Kit.row([Kit.fixed(Cards.attach(ScaleBar.of([[float(b.members), Book.ink("world")]], maxf(all, float(b.members)), [], 12.0), topic), 170), Kit.wide(Kit.term(words, topic, 15)), Kit.term(Poster.capital(Kit.t("ui.orgs.standing." + state)), topic, 14, Look.GREEN if state == "member" else Look.RED if state == "suspended" else Look.TEXT_DIM)], 12)
		var step := "join" if state == "out" else "leave"
		p.add(p.pick(r, "body:%s" % b.id, str(b.name), [Panels.act("nations.org", {"body": b.id, "step": step}, Kit.t("ui.orgs." + step))] if Game.can_act() else []))
		if b.head != null:
			p.add(Kit.row([Kit.term(Kit.t("ui.orgs.head"), topic, 14, Look.TEXT_DIM), Kit.entity(b.head.id, b.head.name, 15), ForeignPage._who(int(b.head.country), 14)], 10))
		if not b.suspended.is_empty():
			p.add(Kit.row([Poster.top(Kit.term(Kit.t("ui.orgs.suspended"), topic, 14, Look.RED)), Kit.wide(ForeignPage.names(b.suspended))], 10))
	if o.isolation.is_empty():
		return
	p.section(Kit.t("ui.orgs.isolated"))
	for x in o.isolation:
		var at := "isolation_of/%d" % int(x.country)
		p.add(Kit.row([Kit.wide(ForeignPage._who(int(x.country))), Cards.attach(Poster.hold(ScaleBar.of([[float(x.value), Look.fill(Look.RED)]], 1.0, [], 12.0), 260), at), Kit.fixed(MarketPage.figure(I18n.percent(x.value, 0), at), 52)], 12))

static func _usd(x: float) -> String:
	return Kit.t("ui.orgs.usd", {"n": I18n.num(x / 1000.0, 1)}) if x >= 1000.0 else Kit.t("ui.orgs.usd_small", {"n": I18n.num(x, 0)})
