class_name BankPage
extends RefCounted

static func rate(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.monetary")
	if x == null:
		return
	await Posts.learn()
	p._money = x.get("money", p._money)
	var b: Dictionary = x.bank
	var ink := Book.ink("economy")
	var two := func(v: float) -> String: return I18n.percent(v, 2)
	p.add(Poster.lead(two.call(b.policy_rate), Kit.t("shell.bank.lead"), 0, 0, "policy_rate"))
	var facts: Array = [
		Poster.fact(I18n.percent(b.inflation), Poster.capital(Kit.t("metric.inflation")), "inflation"),
		Poster.fact(I18n.percent(b.target), Poster.capital(Kit.t("eco.target")), "inflation_target"),
		Poster.fact(I18n.percent(b.expected_inflation), Poster.capital(Kit.t("eco.expected")), "expected_inflation"),
	]
	if b.next_rate > 0:
		facts.append(Poster.fact(two.call(b.next_rate), Kit.t("money.next_rate"), "next_rate"))
	p.add(Poster.facts(facts, 4))
	if b.ordered:
		p.add(MajorityPage._alarm(Kit.t("money.ordered"), "real_independence"))
	if b.promise != null:
		p.add(Cards.attach(Kit.para(Kit.t("money.promise." + str(b.promise.direction), {"date": I18n.date(int(b.promise.until))}), 15), "rate_promise"))
	var h: Dictionary = x.history
	if h.get("policy_rate", []).size() > 1:
		var lines := [{"name": Kit.t("shell.bank.rate"), "values": h.policy_rate, "tone": ink, "main": true}, {"name": Poster.capital(Kit.t("money.inflation")), "values": h.inflation, "tone": Look.TEXT_DIM}]
		p.add(Cards.attach(Lines.of(lines, Game.date() - h.policy_rate.size() + 1, func(v: float) -> String: return I18n.percent(v)), "policy_rate"))
	if not b.reasons.is_empty():
		p.section(Kit.t("shell.bank.why"), "policy_rate")
		p.add(Why.of("policy_rate", "", ink))
	p.section(Kit.t("money.governor"), "governor")
	if b.governor != null:
		var who: Dictionary = b.governor
		var words := Kit.col(4)
		words.add_child(Kit.entity(str(who.id) if str(who.id).begins_with("person:") else "person:%d" % int(who.id), who.name, 18))
		words.add_child(Kit.term(Poster.capital(str(who.stance_name)), "stance." + str(who.stance), 15, Look.TEXT_DIM))
		if who.get("loyalty") != null:
			words.add_child(Poster.share(Kit.t("money.loyalty"), clampf(who.loyalty, 0, 1), Look.TEXT, "governor_loyalty"))
		p.add(Kit.row([Posts.plate(who, 84), Kit.wide(words)], 14) if Posts.known(who) else words)
	else:
		p.add(Kit.dim(Kit.t("money.no_governor")))
	p.add(Poster.share(Poster.capital(Kit.t("eco.independence")), b.real_independence, Look.TEXT, "real_independence"))
	p.add(Poster.share(Kit.t("money.credibility"), b.credibility, Look.TEXT, "credibility"))
	if b.pressure > 0.01:
		p.add(Poster.share(Kit.t("money.pressure"), b.pressure, Look.fill(Look.RED), "bank_pressure"))
	if Game.can_act():
		p.add(moves(["economy.set_rate", "economy.pressure_bank", "economy.rate_promise"], x.closed, [Panels.act("politics.appoint", {"office": "central_bank_governor"}, Kit.t("money.new_governor"))]))
	var s: Dictionary = x.balance_sheet
	p.section(Kit.t("money.balance_sheet"))
	p.add(Poster.facts([
		Poster.fact(p._cash(s.bonds), Kit.t("money.bonds_held"), "bank_bonds"),
		Poster.fact(I18n.percent(s.bonds_gdp), Poster.capital(Kit.t("cards.share_gdp")), "bank_bonds_gdp"),
		Poster.fact(p._cash(s.printed if absf(s.printed) >= 0.001 else 0.0), Kit.t("money.printed"), "printed"),
		Poster.fact(I18n.percent(s.reserve_requirement), Kit.t("money.requirement"), "reserve_requirement"),
	], 2))
	if s.program_months > 0:
		p.add(Cards.attach(Kit.para(Kit.t("money.program", {"n": I18n.percent(absf(s.program_gdp)), "months": int(s.program_months)}), 15), "bond_buying"))
	if Game.can_act():
		p.add(moves(["economy.bond_program", "economy.print_money", "economy.rescue_bank", "economy.deposit_freeze"], x.closed))

static func moves(ids: Array, closed: Dictionary, more: Array = []) -> Control:
	var c := Kit.col(8)
	var open: Array = []
	var why := {}
	for id: String in ids:
		if closed.has(id):
			why.get_or_add(str(closed[id]), []).append(id)
		else:
			open.append(Panels.act(id))
	open.append_array(more)
	if not open.is_empty():
		c.add_child(Poster.actions(open))
	for reason: String in why:
		var names := ", ".join(why[reason].map(func(id: String) -> String: return Game.action_text(id)))
		c.add_child(Cards.attach(Kit.para(Kit.t("shell.closed", {"what": names, "why": reason}), 14, Look.TEXT_DIM), "action." + str(why[reason][0])))
	return c

static func currency(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.monetary")
	if x == null:
		return
	p._money = x.get("money", p._money)
	var r: Dictionary = x.regime
	var c: Dictionary = x.currency
	var ink := Book.ink("economy")
	var change := float(c.change)
	var dollar := str(c.code) == "USD"
	p.add(Poster.lead(str(c.code), Kit.t("shell.currency.dollar"), 0, 0, "fx") if dollar else Poster.lead(I18n.num(c.per_usd, 2) + " " + str(c.code), Kit.t("shell.currency.same" if absf(change) < 0.0005 else "shell.currency.weaker" if change > 0.0 else "shell.currency.stronger", {"n": I18n.percent(absf(change))}), 0, 0, "fx"))
	var course: Array = x.history.get("fx", [])
	if course.size() > 1 and not dollar:
		var unit: float = c.per_usd / maxf(course[-1], 1e-9)
		p.add(Cards.attach(Lines.of([{"values": course.map(func(q: float) -> float: return q * unit), "tone": ink, "main": true}], Game.date() - course.size() + 1, func(v: float) -> String: return I18n.num(v, 2), false), "fx"))
	p.section(Kit.t("money.regime"), "fx_regime")
	p.add(Kit.term(_named(r), "fx_regime/" + str(r.id), 17, Look.TEXT, Look.ui_bold))
	p.add(Cards.attach(Kit.para(r.about, 15, Look.TEXT_DIM), "fx_regime/" + str(r.id)))
	if r.moving != null:
		p.add(Cards.attach(Kit.para(Kit.t("money.moving", {"to": r.moving.name, "date": I18n.date(int(r.moving.ready))}), 15, Look.TEXT, Look.ui_bold), "fx_regime"))
	if r.pressure > 0.01:
		p.add(Poster.share(Kit.t("money.attack"), r.pressure, Look.fill(Look.RED), "fx_attack"))
	if absf(r.overvalued) > 0.02:
		p.add(Cards.attach(Kit.para(Kit.t("money.overvalued" if r.overvalued > 0 else "money.undervalued", {"n": I18n.percent(absf(r.overvalued), 0)}), 15), "overvalued"))
	if r.members.size() > 1:
		var f := Kit.flow([], 10)
		for m in r.members:
			f.add_child(Panels.country(int(m), 14) if not m is Dictionary else Kit.entity(str(m.id), str(m.name), 14))
		p.add(f)
	var v: Dictionary = x.reserves
	p.section(Poster.capital(Kit.t("eco.fx_reserves")), "reserves")
	p.add(Poster.facts([
		Poster.fact(p._usd(v.usd), Kit.t("money.total"), "reserves"),
		Poster.fact(I18n.num(v.months, 1), Kit.t("money.months"), "reserves_months"),
		Poster.fact(p._usd(absf(v.frozen_usd)), Kit.t("money.frozen"), "reserves_frozen"),
	], 3))
	for a in v.assets:
		if a.share > 0.001:
			p.add(Poster.line(Poster.capital(str(a.name)), Poster.level(float(a.share), ink if not a.frozen else Look.fill(Look.RED)), p._usd(a.usd), "asset/" + str(a.id)))
	if v.intervention_usd != null:
		p.add(Cards.attach(Kit.para(Kit.t("money.intervening", {"n": p._usd(absf(v.intervention_usd.monthly)), "months": int(v.intervention_usd.months)}), 15), "intervention"))
	for s in v.swaps:
		p.add(Cards.attach(Kit.row([Kit.wide(Kit.text(Kit.t("money.swap", {"who": s.name}), 15)), Kit.number(p._usd(s.usd))]), "swap"))
	for k in v.credits:
		p.add(Cards.attach(Kit.para(Kit.t("money.credit." + str(k.kind), {"n": p._usd(k.owed_usd), "rate": I18n.percent(k.rate)}), 15, Look.TEXT if k.missed == 0 else Look.RED), "official_credit"))
	if Game.can_act():
		p.add(moves(["economy.intervene", "economy.reserve_mix", "economy.swap_line", "economy.redenominate"], x.closed))
	p.section(Kit.t("money.other_regimes"), "fx_regime")
	var last := ""
	for g in x.regimes:
		var topic := "fx_regime/" + str(g.regime)
		if str(g.regime) != last:
			last = str(g.regime)
			var head := Kit.col(1)
			head.add_child(Kit.term(Poster.capital(str(g.name)), topic, 16, Look.TEXT, Look.ui_bold))
			head.add_child(Kit.dim(str(g.about), 14))
			p.add(head)
		p.add(_way(g, topic))

static func _named(r: Dictionary) -> String:
	return Poster.capital(str(r.name)) + (" (%s)" % r.anchor if r.get("anchor") != null else "")

static func _way(g: Dictionary, topic: String) -> Control:
	var c := Kit.col(2)
	var preset := {"regime": g.regime}
	if g.anchor != null:
		preset.anchor = g.anchor
	var words := Kit.para(("%s · " % g.anchor if g.anchor != null else "") + Kit.t("money.takes", {"n": int(g.months)}), 14)
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var row := Kit.row([Kit.wide(Cards.attach(words, topic))], 12)
	if Game.can_act():
		var go := Panels.act("economy.currency_regime", preset, Kit.t("money.choose"))
		go.disabled = go.disabled or g.error != null
		row.add_child(go)
	c.add_child(row)
	for h in (g.hurdles if not g.hurdles.is_empty() else [g.error] if g.error != null else []):
		c.add_child(Cards.attach(Kit.para(I18n.error(str(h)), 14, Look.RED), topic))
	return c
