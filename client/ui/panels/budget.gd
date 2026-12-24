extends PanelBase

var _money := {"code": "USD", "per_unit": 1.0}

func title() -> String:
	return Kit.t("panel.budget")

func tabs() -> Array:
	return ["revenue", "taxes", "spending", "bank", "currency", "build"]

func fill(t: String) -> void:
	match t:
		"revenue": await _budget()
		"taxes", "spending": await _policies(t)
		"build": await _build()
		"bank": await _bank()
		"currency": await _currency()

func _cash(x: float) -> String:
	return I18n.money(x * float(_money.per_unit), _money.code)

func _budget() -> void:
	var x: Variant = await get_data("economy.budget")
	if x == null:
		return
	_money = x.get("money", _money)
	var stats: Array = [
		Kit.stat(Kit.t("eco.balance"), _cash(x.balance), Look.score(signf(x.balance) * 0.7)),
		Kit.stat(Kit.t("eco.of_gdp"), Kit.signed(x.balance_gdp) + "%", Look.score(x.balance_gdp * 25)),
		Kit.stat(Kit.t("eco.debt"), _cash(x.debt)), Kit.stat(Kit.t("eco.debt_gdp"), I18n.percent(x.debt_gdp, 0), Look.score(-(x.debt_gdp - 0.6))),
		Kit.stat(Kit.t("eco.yield"), I18n.percent(x.yield)), Kit.stat(Kit.t("eco.interest"), _cash(x.interest_year)),
		Kit.stat(Kit.t("eco.collection"), I18n.percent(x.collection, 0), Look.score(x.collection * 2 - 1.5), Kit.t("eco.collection.about")),
		Kit.stat(Kit.t("eco.funding"), I18n.percent(x.funding, 0), Look.score(x.funding * 2 - 1.5), Kit.t("eco.funding.about")),
	]
	if x.has("cash"):
		stats.push_front(Kit.stat(Kit.t("top.treasury"), _cash(x.cash), Look.score(signf(x.cash) * 0.7)))
	add(Kit.flow(stats, 26))
	for side in [["revenue", Look.GREEN], ["spending", Look.RED]]:
		section("%s: %s" % [Kit.t("eco." + side[0] + ".all"), _cash(x[side[0] + "_total"])])
		var list: Array = x[side[0]].filter(func(r: Dictionary) -> bool: return absf(r.year) > 1e-6)
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.year > b.year)
		var top := 1e-9
		for r in list:
			top = maxf(top, r.year)
		for r in list:
			add(Kit.row([Kit.wide(Kit.text(r.name, 15)), Kit.bar(r.year / top, side[1], 9, 190), Kit.fixed(Kit.number(_cash(r.year)), 120), Kit.fixed(Kit.number(I18n.percent(r.share)), 56)]))

func _policies(domain: String) -> void:
	var names := {"taxes": "taxes", "spending": "spending"}
	add(Kit.para(Kit.t("eco.law_needed")))
	add(Kit.button(Kit.t("eco.change_" + domain), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": names[domain]}), true))
	var x: Variant = await get_data("politics.policies")
	if x == null:
		return
	for p in x:
		if p.domain == names[domain]:
			add(Kit.row([Kit.wide(Kit.text(p.name, 15)), Kit.number(str(p.shown))]))

func _build() -> void:
	add(Panels.act("economy.project", {}, Kit.t("eco.new_project")))
	var x: Variant = await get_data("economy.projects")
	if x == null:
		return
	_money = x.get("money", _money)
	for part in ["active", "finished"]:
		section(Kit.t("eco.projects." + part))
		if x[part].is_empty():
			add(Kit.dim(Kit.t("ui.none")))
		for p in x[part].slice(0, 20):
			var c := Kit.col(5)
			var place: Variant = p.region
			c.add_child(Kit.row([Kit.wide(Kit.text(p.name, 17, Look.TEXT, Look.ui_bold)), Kit.entity("region:%d" % int(str(place.id if place is Dictionary else place).trim_prefix("region:")), Game.region_name(int(str(place.id if place is Dictionary else place).trim_prefix("region:"))))]))
			c.add_child(Kit.row([Kit.bar(p.progress, Look.GREEN, 10, 260), Kit.number(I18n.percent(p.progress, 0)), Kit.fill(), Kit.text("%s / %s" % [_cash(p.spent), _cash(p.cost)], 15, Look.TEXT_DIM)]))
			var line := Kit.row([])
			if p.get("contractor") is Dictionary and p.contractor.get("name") != null:
				line.add_child(Kit.wide(Kit.text(Kit.t("eco.contractor") + ": " + str(p.contractor.name), 14, Look.TEXT_DIM)))
			else:
				line.add_child(Kit.fill())
			if part == "active":
				line.add_child(Kit.text(Kit.t("eco.months_left", {"n": I18n.num(p.months_left, 0)}), 14, Look.TEXT_DIM))
				line.add_child(Panels.act("economy.cancel_project", {"project": p.index}))
			elif p.get("cancelled", false):
				line.add_child(Kit.text(Kit.t("eco.cancelled"), 14, Look.RED))
			c.add_child(line)
			add(Kit.card(c))

func _usd(x: float) -> String:
	return I18n.money(x, "USD")

func _chart(h: Dictionary, keys: Array) -> void:
	var lines := {}
	for k in keys:
		if h.get(k, []).size() > 1:
			lines[Kit.t("money." + k)] = h[k].map(func(v: float) -> float: return v * 100.0) if k in ["policy_rate", "inflation"] else h[k]
	if lines.is_empty():
		return
	var l := LineChart.new()
	l.custom_minimum_size.y = 150
	add(l)
	l.show_series(lines, Game.date() - lines.values()[0].size())

func _bank() -> void:
	var x: Variant = await get_data("economy.monetary")
	if x == null:
		return
	_money = x.get("money", _money)
	var b: Dictionary = x.bank
	add(Kit.para(Kit.t("money.bank.about"), 15, Look.TEXT_DIM))
	var stats: Array = [Kit.stat(Kit.t("eco.rate"), I18n.percent(b.policy_rate, 2))]
	if b.next_rate > 0:
		stats.append(Kit.stat(Kit.t("money.next_rate"), I18n.percent(b.next_rate, 2)))
	stats.append_array([Kit.stat(Kit.t("eco.target"), I18n.percent(b.target)), Kit.stat(Kit.t("metric.inflation"), I18n.percent(b.inflation), Look.score(-absf(b.inflation - b.target) * 15 + 0.3)), Kit.stat(Kit.t("eco.expected"), I18n.percent(b.expected_inflation), Look.score(-(b.expected_inflation - b.target) * 12))])
	add(Kit.flow(stats, 26))
	if b.ordered:
		add(Kit.para(Kit.t("money.ordered"), 15, Look.AMBER))
	if b.promise != null:
		add(Kit.para(Kit.t("money.promise." + str(b.promise.direction), {"date": I18n.date(int(b.promise.until))}), 15))
	if not b.reasons.is_empty():
		section(Kit.t("money.why_rate"))
		add(Kit.reasons(b.reasons))
	_chart(x.history, ["policy_rate", "inflation"])
	section(Kit.t("money.governor"))
	if b.governor != null:
		var p := {"id": b.governor.id, "name": b.governor.name, "position": b.governor.stance_name}
		if b.governor.has("face"):
			p.merge(b.governor)
			p.position = b.governor.stance_name
		add(Kit.row([Kit.wide(Kit.entity(str(b.governor.id) if str(b.governor.id).begins_with("person:") else "person:%d" % int(b.governor.id), b.governor.name)), Kit.text(b.governor.stance_name, 15, Look.TEXT_DIM)]))
		add(Kit.meter(Kit.t("money.loyalty"), clampf(b.governor.loyalty, 0, 1), Look.BLUE, Kit.t("money.loyalty.about")))
	else:
		add(Kit.dim(Kit.t("money.no_governor")))
	add(Kit.meter(Kit.t("eco.independence"), b.real_independence, Look.BLUE, Kit.t("money.independence.about")))
	add(Kit.meter(Kit.t("money.credibility"), b.credibility, Look.GREEN, Kit.t("money.credibility.about")))
	if b.pressure > 0.01:
		add(Kit.meter(Kit.t("money.pressure"), b.pressure, Look.RED))
	add(Kit.flow([Panels.act("economy.set_rate"), Panels.act("economy.pressure_bank"), Panels.act("economy.rate_promise"), Panels.act("politics.appoint", {"office": "central_bank"}, Kit.t("money.new_governor"))], 6))
	var s: Dictionary = x.balance_sheet
	section(Kit.t("money.balance_sheet"))
	add(Kit.flow([Kit.stat(Kit.t("money.bonds_held"), _cash(s.bonds)), Kit.stat(Kit.t("eco.of_gdp"), I18n.percent(s.bonds_gdp)), Kit.stat(Kit.t("money.printed"), _cash(s.printed), Look.RED if s.printed > 0 else Look.TEXT), Kit.stat(Kit.t("money.requirement"), I18n.percent(s.reserve_requirement))], 26))
	if s.program_months > 0:
		add(Kit.para(Kit.t("money.program", {"n": I18n.percent(absf(s.program_gdp)), "months": int(s.program_months)}), 15))
	add(Kit.flow([Panels.act("economy.bond_program"), Panels.act("economy.print_money"), Panels.act("economy.rescue_bank"), Panels.act("economy.deposit_freeze")], 6))

func _currency() -> void:
	var x: Variant = await get_data("economy.monetary")
	if x == null:
		return
	_money = x.get("money", _money)
	var r: Dictionary = x.regime
	var c: Dictionary = x.currency
	add(Kit.flow([Kit.stat("1 USD", I18n.num(c.per_usd, 2) + " " + str(c.code)), Kit.stat(Kit.t("eco.weaker"), Kit.signed(c.change) + "%", Look.score(-c.change * 4)), Kit.stat(Kit.t("money.regime"), str(r.name) + (" (%s)" % r.anchor if r.anchor != null else ""))], 26))
	add(Kit.para(r.about, 15, Look.TEXT_DIM))
	if r.moving != null:
		add(Kit.para(Kit.t("money.moving", {"to": r.moving.name, "date": I18n.date(int(r.moving.ready))}), 15, Look.AMBER))
	if r.pressure > 0.01:
		add(Kit.meter(Kit.t("money.attack"), r.pressure, Look.RED, Kit.t("money.attack.about")))
	if absf(r.overvalued) > 0.02:
		add(Kit.para(Kit.t("money.overvalued" if r.overvalued > 0 else "money.undervalued", {"n": I18n.percent(absf(r.overvalued), 0)}), 15, Look.AMBER))
	if r.members.size() > 1:
		var f := Kit.flow([], 10)
		for m in r.members:
			f.add_child(Panels.country(int(m), 14) if not m is Dictionary else Kit.text(str(m.get("name", "")), 14))
		add(f)
	var course: Array = x.history.get("fx", [])
	if not course.is_empty():
		var unit: float = c.per_usd / maxf(course[-1], 1e-9)
		_chart({"fx": course.map(func(q: float) -> float: return q * unit)}, ["fx"])
	var v: Dictionary = x.reserves
	section(Kit.t("eco.fx_reserves"))
	add(Kit.flow([Kit.stat(Kit.t("money.total"), _usd(v.usd)), Kit.stat(Kit.t("money.months"), I18n.num(v.months, 1), Look.score((v.months - 3.0) * 0.25)), Kit.stat(Kit.t("money.frozen"), _usd(v.frozen_usd), Look.RED if v.frozen_usd > 0 else Look.TEXT)], 26))
	for a in v.assets:
		if a.share > 0.001:
			add(Kit.row([Kit.wide(Kit.text(a.name, 15, Look.RED if a.frozen else Look.TEXT)), Kit.bar(a.share, Look.AMBER, 9, 160), Kit.fixed(Kit.number(_usd(a.usd)), 110), Kit.fixed(Kit.number(I18n.percent(a.share, 0)), 50)]))
	if v.intervention_usd != null:
		add(Kit.para(Kit.t("money.intervening", {"n": _usd(absf(v.intervention_usd.monthly)), "months": int(v.intervention_usd.months)}), 15))
	for s in v.swaps:
		add(Kit.row([Kit.wide(Kit.text(Kit.t("money.swap", {"who": s.name}), 15)), Kit.number(_usd(s.usd))]))
	if v.imf != null:
		add(Kit.para(Kit.t("money.imf", {"n": _usd(v.imf.owed_usd), "limit": I18n.percent(v.imf.deficit_limit)}), 15, Look.TEXT if v.imf.ok else Look.RED))
	add(Kit.flow([Panels.act("economy.intervene"), Panels.act("economy.reserve_mix"), Panels.act("economy.swap_line"), Panels.act("economy.imf_loan"), Panels.act("economy.redenominate")], 6))
	section(Kit.t("money.other_regimes"))
	for g in x.regimes:
		var k := Kit.col(4)
		var preset := {"regime": g.regime}
		if g.anchor != null:
			preset.anchor = g.anchor
		var go := Panels.act("economy.currency_regime", preset, Kit.t("money.choose"))
		if g.error != null:
			go.disabled = true
		k.add_child(Kit.row([Kit.wide(Kit.text(str(g.name) + (" (%s)" % g.anchor if g.anchor != null else ""), 16, Look.TEXT, Look.ui_bold)), Kit.dim(Kit.t("money.takes", {"n": int(g.months)}), 13), go]))
		k.add_child(Kit.dim(g.about, 14))
		for h in g.hurdles:
			k.add_child(Kit.para(I18n.error(str(h)), 14, Look.RED))
		if g.error != null and g.hurdles.is_empty():
			k.add_child(Kit.para(I18n.error(str(g.error)), 14, Look.RED))
		add(Kit.card(k))
