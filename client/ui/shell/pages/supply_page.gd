class_name SupplyPage
extends RefCounted

const FUELS := {"gas": "natural_gas", "oil": "crude_oil"}

static func energy(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.energy")
	if x == null:
		return
	var ink := Book.ink("economy")
	p.add(Poster.lead(I18n.percent(x.security, 0), Kit.t("shell.energy.lead"), Trend.way("economy/energy", 0.005), 1, "energy_security"))
	var e: Dictionary = x.electricity
	p.section(Kit.t("eco.electricity"))
	p.add(Poster.note(Kit.t("shell.energy.bolt")))
	for s in e.sources:
		if s.twh > 0.01:
			p.add(Poster.apart(Poster.capital(str(s.name)), Count.exact([["bolt", ink, float(s.share) * 100.0]], 17.0, 13.0), I18n.percent(s.share, 0), "power.source/" + str(s.id)))
	p.add(Kit.gap(2))
	p.add(Poster.facts([
		_twh(e.demand_twh, "eco.demand", "power.demand", 0), _twh(e.output_twh, "eco.output", "power.output", 0), _twh(e.imports_twh, "eco.imports", "power.imports", 1), _twh(e.exports_twh, "eco.exports", "power.exports", 1),
	], 4))
	p.add(_state("electricity", e))
	for fuel: String in FUELS:
		var g: Dictionary = x[fuel]
		var good: String = FUELS[fuel]
		p.section(Kit.t("eco." + fuel))
		var facts: Array = [Poster.fact(I18n.percent(g.import_share, 0), Poster.capital(Kit.t("eco.imported")), "good.import_share/" + good)]
		if g.has("demand_twh"):
			facts.append(_twh(g.demand_twh, "eco.demand", "power.gas_demand", 0))
		p.add(Poster.facts(facts, 4))
		p.add(_state(good, g))
		for s in g.get("suppliers", []).slice(0, 8):
			var topic := "good.from_share/%s:%d" % [good, p._number(s)]
			var name := Kit.row([MarketPage.cut(p._nation(s))], 8)
			if float(s.get("lng", 0.0)) > 0.0:
				name.add_child(Kit.term("LNG", "supplier", 13, Look.TEXT_DIM))
			if float(s.get("open", 1.0)) <= 0.0:
				name.add_child(Kit.term(Kit.t("eco.closed"), "supplier", 13, Look.RED))
			p.add(Kit.row([Kit.wide(name), Kit.fixed(MarketPage.bar(float(s.share), topic, I18n.percent(s.share, 0), "", Look.fill(Look.RED) if float(s.get("relation", 0.0)) < -20.0 else ink, 260.0), 260)], 12))
	p.section(Kit.t("eco.reserves"))
	for r in x.reserves:
		var most := maxf(maxf(float(r.planned), float(r.weeks)), 1.0)
		var line := Poster.apart(Poster.capital(str(r.name)), ScaleBar.of([[float(r.weeks), ink]], most, [float(r.planned)] if r.planned > 0.0 else [], 14.0), "%s / %s" % [I18n.num(r.weeks, 1), I18n.num(r.planned, 1)], "good.reserve/" + str(r.id))
		p.add(Kit.row([Kit.wide(line), Panels.act("economy.reserve", {"good": r.id}, Kit.t("shell.energy.store"))], 10) if Game.can_act() else line)
	p.add(Poster.note(Kit.t("shell.energy.weeks")))

static func _twh(v: float, key: String, topic: String, digits: int) -> Control:
	return Poster.fact(I18n.num(v, digits if absf(v) >= 10.0 else 1) + " TWh", Poster.capital(Kit.t(key)), topic)

static func _state(good: String, g: Dictionary) -> Control:
	var f := Kit.flow([Cards.attach(Kit.text(Kit.t("shell.energy.price", {"n": Kit.signed(g.price_change) + "%"}), 15), "good.price_year/" + good)], 18)
	if g.shortage > 0.005:
		f.add_child(Cards.attach(Kit.text(Kit.t("shell.energy.short", {"n": I18n.percent(g.shortage, 0)}), 15, Look.RED), "good.shortage/" + good))
	return f

static func finance(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.finance")
	if x == null:
		return
	p._take(x)
	var ink := Book.ink("economy")
	var b: Dictionary = x.bonds
	p.add(Poster.lead(I18n.percent(b.yield), Kit.t("shell.finance.lead"), Trend.way("economy/finance", 0.0005), -1, "bond_yield"))
	p.add(Why.of("bond_yield", "", ink))
	p.section(Kit.t("shell.finance.holders"), "debt")
	p.add(Poster.note(Kit.t("shell.finance.coin")))
	for h in b.holders:
		p.add(Poster.line(Poster.capital(str(h.name)), Count.exact([["coin", ink, float(h.get("share", 0.0)) * 100.0]], 15.0, 17.0), I18n.percent(h.get("share", 0.0), 0), "holder/" + str(h.id)))
	p.add(Kit.gap(2))
	p.add(Poster.facts([
		Poster.fact(p._cash(b.debt), Poster.capital(Kit.t("eco.debt")), "debt"), Poster.fact(I18n.percent(b.debt_gdp, 0), Poster.capital(Kit.t("eco.debt_gdp")), "debt_gdp"), Poster.fact(I18n.percent(b.funding, 0), Poster.capital(Kit.t("eco.funding")), "funding"),
	], 3))
	_interest(p, b, ink)
	_sides(p, x.balances, ink)
	var m: Dictionary = x.currency
	p.section(Kit.t("shell.finance.currency"))
	p.add(Poster.facts([
		Poster.fact(p._usd(m.capital_inflow_usd), Poster.capital(Kit.t("eco.capital_flow")), "capital_inflow"), Poster.fact(I18n.num(m.per_usd, 2) + " " + str(m.code), Kit.t("shell.finance.dollar"), "fx"), Poster.fact(p._usd(x.central_bank.reserves_usd), Poster.capital(Kit.t("eco.fx_reserves")), "reserves"),
	], 3))
	var k: Dictionary = x.banks
	p.section(Kit.t("eco.banks"))
	p.add(Poster.share(Poster.capital(Kit.t("eco.bank_health")), clampf(k.health / 2.0, 0, 1), Look.TEXT if k.health > 1 else Look.fill(Look.RED), "bank_health"))
	p.add(Poster.share(Poster.capital(Kit.t("eco.panic")), k.panic, Look.fill(Look.RED), "panic"))
	p.add(Poster.facts([
		Poster.fact(p._cash(k.loans), Poster.capital(Kit.t("eco.loans")), "loans"), Poster.fact(p._cash(k.deposits), Poster.capital(Kit.t("eco.deposits")), "deposits"), Poster.fact(I18n.percent(k.bad_share), Poster.capital(Kit.t("eco.bad_loans")), "bad_loans"), Poster.fact(I18n.percent(k.loan_rate), Poster.capital(Kit.t("eco.loan_rate")), "loan_rate"),
	], 2))
	if Game.can_act():
		p.add(BankPage.moves(["economy.rescue_bank", "economy.print_money"], x.closed))
	p.section(Kit.t("eco.stocks"))
	p.add(Poster.facts([
		Poster.fact(I18n.num(x.stocks.index * (100.0 if x.stocks.index < 20 else 1.0), 0), Poster.capital(Kit.t("eco.index")), "stock_index"), Poster.fact(p._cash(x.stocks.value), Poster.capital(Kit.t("eco.value")), "stock_value"),
	], 2))
	var top: float = x.stocks.top.reduce(func(n: float, f: Dictionary) -> float: return maxf(n, float(f.get("value", 0.0))), 1e-9)
	for f in x.stocks.top.slice(0, 8):
		var id := IndustryPage._firm_id(f)
		p.add(Kit.row([MarketPage.cut(p._go("firms", "firm", id, f.name, id)), Cards.attach(Kit.fixed(ScaleBar.of([[float(f.get("value", 0.0)) / top, ink]], 1.0, [], 12.0), 150), "firm.value", id), Kit.fixed(MarketPage.figure(p._cash(f.get("value", 0.0)), "firm.value", id), 118)], 12))
	p.add(Poster.actions([Cards.attach(Kit.button(Kit.t("ui.exchange.open"), func() -> void: Game.open_panel.emit("exchange", {})), "stock_index")]))

static func _interest(p: PanelBase, b: Dictionary, ink: Color) -> void:
	var all: float = b.holders.reduce(func(n: float, h: Dictionary) -> float: return n + float(h.interest), 0.0)
	if all <= 0.0:
		return
	p.section(Kit.t("shell.finance.interest"), "interest")
	for h in b.holders:
		p.add(Poster.apart(Poster.capital(str(h.name)), ScaleBar.of([[float(h.interest) / all, ink]], 1.0, [], 14.0), p._cash(h.interest), "holder/" + str(h.id)))
	if float(b.returned) > 0.0:
		p.add(Poster.note(Kit.t("shell.finance.returned", {"n": p._cash(b.returned)})))

static func _share(v: float) -> String:
	return ("−" if v < -0.0005 else "+" if v >= 0.0005 else "") + I18n.percent(absf(v), 1)

static func _sides(p: PanelBase, x: Dictionary, ink: Color) -> void:
	if int(x.months) < 1:
		return
	p.section(Kit.t("shell.finance.sides"), "sector_balance/state")
	p.add(Poster.note(Kit.t("shell.finance.sides_note")))
	var tones := {"state": Look.RED, "private": ink, "abroad": Look.TEXT}
	var by := {}
	for i: Dictionary in x.sides:
		by[str(i.id)] = i
	if x.history.state.size() > 1:
		var lines: Array = []
		for k: String in tones:
			lines.append({"name": Poster.capital(str(by[k].name)), "values": x.history[k], "tone": tones[k], "main": k == "state"})
		p.add(Cards.attach(Lines.of(lines, int(x.since), _share, true), "sector_balance/state"))
	p.add(Poster.facts(tones.keys().map(func(k: String) -> Control: return Poster.fact(_share(float(by[k].share)), Poster.capital(str(by[k].name)), "sector_balance/" + k)), 3))
	p.add(Poster.note(Kit.t("shell.finance.sides_private")))
	p.add(Poster.facts(["homes", "firms", "banks", "central"].map(func(k: String) -> Control: return Poster.fact(_share(float(by[k].share)), Poster.capital(str(by[k].name)), "sector_balance/" + k)), 4))

static func home_year(x: Dictionary) -> float:
	if x.history.price.size() > 12:
		return x.year_change
	var all := 0.0
	var year := 0.0
	for r in x.regions:
		year += float(r.price_change) * float(r.flats)
		all += float(r.flats)
	return year / maxf(all, 1e-9)

static func housing(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.housing")
	if x == null:
		return
	p._take(x)
	var ink := Book.ink("economy")
	var year := home_year(x)
	p.add(Poster.lead(I18n.num(x.price_income, 1), Kit.t("shell.home.lead"), 0, 0, "home.income"))
	p.add(Poster.facts([
		Poster.fact(p._home(x.price), Poster.capital(Kit.t("home.price")), "home.price"), Poster.fact(Kit.signed(year) + "%", Poster.capital(Kit.t("home.year")), "home.year"), Poster.fact(I18n.percent(x.owners, 0), Poster.capital(Kit.t("home.owners")), "home.owners"),
	], 3))
	p.section(Kit.t("shell.home.works"))
	var works := Poster.counted([[Kit.t("shell.home.building"), "house", ink, x.building, "home.building"], [Kit.t("shell.home.started"), "house", Look.TEXT_DIM, x.started_month, ""], [Kit.t("shell.home.finished"), "house", Look.TEXT, x.finished_month, "home.finished"]], 20, Poster.short, 1.0, true)
	Cards.tell(works[1], "own.home.started", {"name": Kit.t("shell.home.started"), "about": Kit.t("shell.home.started.about"), "unit": "people", "value": {"now": x.started_month}, "facts": []})
	for c: Control in works:
		p.add(c)
	if x.history.price.size() > 1:
		p.section(Poster.capital(Kit.t("home.price")), "home.price")
		p.add(Cards.attach(Lines.of([{"name": Kit.t("shell.home.price"), "values": x.history.price, "tone": ink, "main": true}, {"name": Kit.t("shell.home.real"), "values": x.history.real_price, "tone": Look.TEXT_DIM}], Game.date() - x.history.price.size() + 1, func(v: float) -> String: return I18n.percent(v, 0), false), "home.price"))
		p.add(Poster.note(Kit.t("eco.price.about")))
	var m: Dictionary = x.mortgages
	p.section(Kit.t("home.mortgages"))
	p.add(Poster.facts([
		Poster.fact(p._cash(m.debt), Poster.capital(Kit.t("eco.debt")), "home.mortgages"), Poster.fact(I18n.percent(m.debt_gdp, 0), Poster.capital(Kit.t("home.of_gdp")), "home.mortgages_gdp"), Poster.fact(I18n.percent(m.average_rate), Poster.capital(Kit.t("home.rate")), "home.rate"),
		Poster.fact(p._cash(m.new_month), Poster.capital(Kit.t("home.new")), "home.new"), Poster.fact(I18n.percent(m.default_rate), Poster.capital(Kit.t("home.default")), "home.default"), Poster.fact(I18n.percent(m.fixed_share, 0), Poster.capital(Kit.t("home.fixed")), "home.fixed"),
	], 3))
	p.section(Kit.t("home.tools"))
	p.add(Poster.facts(x.tools.map(func(t: Dictionary) -> Control: return Poster.fact(str(t.get("shown", I18n.percent(t.value, 1))), Poster.capital(str(t.name)), "policy." + str(t.id))), 3))
	var moves: Array = [Cards.skip(Kit.button(Kit.t("home.change"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "finance"})))]
	if Game.can_act():
		moves.append(Panels.act("economy.project", {"kind": "housing"}))
	p.add(Poster.actions(moves))
	p.section(Kit.t("shell.home.regions"))
	var rows: Array = []
	for r in x.regions:
		var at := "region:%s" % str(r.id).trim_prefix("region:")
		rows.append({"cells": [MarketPage.whole(Kit.entity(at, r.name)), MarketPage.figure(p._home(r.price), "home.price", at), MarketPage.figure(Kit.signed(r.price_change) + "%", "home.year", at), MarketPage.figure(I18n.num(r.price_income, 1), "home.income", at), MarketPage.figure(I18n.num(r.building, 1), "home.building", at)], "by": [str(r.name), float(r.price), float(r.price_change), float(r.price_income), float(r.building)]})
	p.add(Ledger.of([{"name": Kit.t("eco.region")}, {"name": Kit.t("home.price"), "wide": 112.0, "figure": true, "topic": "home.price"}, {"name": Kit.t("home.year"), "wide": 80.0, "figure": true, "topic": "home.year"}, {"name": Kit.t("home.income"), "wide": 80.0, "figure": true, "topic": "home.income"}, {"name": Kit.t("home.building"), "wide": 80.0, "figure": true, "topic": "home.building"}], rows, 1))

static func regions(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.regions")
	if x == null:
		return
	if x.regions.is_empty():
		return
	p.add(Cards.attach(Kit.para(Kit.t("eco.logistics.about"), 16, Look.TEXT, Look.ui_medium), "region.eff", "region:%d" % int(str(x.regions[0].id).trim_prefix("region:"))))
	var kinds := ["transport", "power", "digital", "housing"]
	var moves: Array = kinds.map(func(l: String) -> Control: return Cards.attach(Kit.button(Kit.t("layer." + l), func() -> void: Game.show_layer(l)), "region." + l))
	p.add(Poster.note(Kit.t("ui.on_map")))
	p.add(Poster.actions(moves))
	if Game.can_act():
		p.add(Poster.actions([Panels.act("economy.project")]))
	var rows: Array = []
	for r in x.regions:
		var at := "region:%s" % str(r.id).trim_prefix("region:")
		var cells: Array = [MarketPage.whole(Kit.entity(at, r.name))]
		var by: Array = [str(r.name)]
		for k: String in kinds:
			var same: bool = k != "digital" and I18n.percent(r[k], 0) == I18n.percent(1.0, 0)
			cells.append(MarketPage.none() if same else MarketPage.figure(I18n.percent(r[k], 0), "region." + k, at, Look.RED if r[k] < 0.7 else Look.TEXT))
			by.append(float(r[k]))
		cells.append(MarketPage.figure(I18n.percent(r.unemployment, 0), "unemployment", at))
		cells.append(MarketPage.figure(I18n.percent(r.damage, 0), "region.damage", at, Look.RED) if r.damage > 0.005 else MarketPage.none())
		by.append_array([float(r.unemployment), float(r.damage)])
		rows.append({"cells": cells, "by": by})
	var heads: Array = [{"name": Kit.t("eco.region")}]
	for k: String in kinds:
		heads.append({"name": Kit.t("layer." + k), "wide": 82.0, "figure": true, "topic": "region." + k})
	heads.append_array([{"name": Kit.t("eco.jobless"), "wide": 104.0, "figure": true, "topic": "unemployment"}, {"name": Kit.t("layer.damage"), "wide": 80.0, "figure": true, "topic": "region.damage"}])
	p.add(Ledger.of(heads, rows, 1, false))
	p.add(Poster.note(Kit.t("shell.logistics.same")))
	await _works(p)

static func _works(p: PanelBase) -> void:
	var u: Variant = await p.get_data("economy.upkeep")
	if u == null:
		return
	var ink := Book.ink("economy")
	p.section(Kit.t("eco.works"))
	p.add(Poster.note(Kit.t("eco.works.about")))
	p.add(Poster.facts([
		Poster.fact(I18n.percent(float(u.paid) / maxf(float(u.need), 1e-9), 0), Poster.capital(Kit.t("eco.works.cover")), "works.paid"),
		Poster.fact(I18n.percent(float(u.backlog), 1), Poster.capital(Kit.t("eco.works.backlog")), "works.backlog"),
		Poster.fact(I18n.percent(float(u.freight), 0), Poster.capital(Kit.t("eco.works.freight")), "works.freight"),
		Poster.fact(I18n.num(float(u.dark_hours)), Poster.capital(Kit.t("eco.works.dark")), "works.dark"),
		Poster.fact(I18n.num(float(u.breakdowns_year)), Poster.capital(Kit.t("eco.works.breakdowns")), "works.breakdowns"),
	], 3))
	var rows: Array = []
	for w in u.works:
		var id := str(w.id)
		var parts := ScaleBar.of([[float(w.good), ink], [float(w.fair), Look.TEXT_DIM], [float(w.poor), Look.fill(Look.RED)]], 1.0, [], 14.0)
		rows.append({"cells": [Kit.term(Poster.capital(str(w.name)), "works.condition/" + id, 15), Cards.attach(parts, "works.poor/" + id), MarketPage.figure(I18n.percent(w.condition, 0), "works.condition/" + id), Cards.skip(MarketPage.figure(I18n.percent(w.condition_start, 0), "")), MarketPage.figure(I18n.percent(w.ahead, 0), "works.ahead/" + id, "", Look.RED if w.ahead < w.condition - 0.02 else Look.TEXT), MarketPage.figure(I18n.percent(w.backlog, 1), "works.backlog/" + id)],
			"by": [str(w.name), float(w.good), float(w.condition), float(w.condition_start), float(w.ahead), float(w.backlog)]})
	p.add(Ledger.of([{"name": Kit.t("shell.works.name")}, {"name": Kit.t("shell.works.parts"), "wide": 170.0, "topic": "works.poor"}, {"name": Kit.t("eco.works.now"), "wide": 76.0, "figure": true, "topic": "works.condition"}, {"name": Kit.t("eco.works.start"), "wide": 72.0, "figure": true, "topic": "works.condition"}, {"name": Kit.t("eco.works.ahead"), "wide": 72.0, "figure": true, "topic": "works.ahead"}, {"name": Kit.t("eco.works.backlog"), "wide": 76.0, "figure": true, "topic": "works.backlog"}], rows, 2, false))
	p.add(Kit.row([Kit.wide(Cards.attach(Kit.dim(Kit.t("eco.works.share", {"n": I18n.percent(float(u.share), 0)}), 14), "policy.upkeep_share")), Cards.skip(Kit.button(Kit.t("home.change"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "spending"})))], 10))
	if u.breakdowns.is_empty():
		return
	p.section(Kit.t("eco.works.last"))
	for b in u.breakdowns:
		var at := "region:%s" % str(b.region).trim_prefix("region:")
		p.add(Kit.row([Cards.skip(Kit.fixed(Kit.dim(I18n.date(int(b.date)), 14), 120)), MarketPage.cut(Kit.entity(at, str(b.name), 15)), Kit.term(str(b.kind_name), "works.condition/" + str(b.kind), 14, Look.TEXT_DIM), Cards.skip(Kit.text(Kit.t("eco.works.dead", {"n": I18n.num(float(b.dead))}) if float(b.dead) > 0.0 else "", 14, Look.RED))], 10))

static func shadow(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.shadow")
	if x == null:
		return
	p._take(x)
	p.add(Poster.lead(I18n.percent(x.share, 0), Kit.t("shell.shadow.lead"), Trend.way("economy/shadow", 0.005), -1, "shadow_share"))
	if x.get("estimate", false):
		p.add(Cards.attach(Kit.dim(Kit.t("eco.estimate"), 14), "shadow_share"))
	p.add(Poster.line(Poster.capital(Kit.t("eco.undeclared")), Count.exact([["worker", Look.TEXT, float(x.undeclared_work) * 20.0], ["worker", Look.RULE, floorf(20.0 - float(x.undeclared_work) * 20.0 + 0.06)]], 24.0, 16.0), I18n.percent(x.undeclared_work, 0), "undeclared"))
	p.add(Poster.note(Kit.t("shell.shadow.twenty")))
	p.add(Poster.facts([Poster.fact(p._cash(x.lost_taxes), Poster.capital(Kit.t("eco.lost_taxes")), "lost_taxes"), Poster.fact(I18n.percent(x.organized, 0), Poster.capital(Kit.t("eco.organized")), "organized")], 2))
	p.section(Kit.t("work.eyebrow"))
	p.add(Poster.facts([
		Poster.fact(I18n.percent(x.informal_work, 0), Poster.capital(Kit.t("work.informal")), "informal_work"), Poster.fact(I18n.percent(x.own_farms, 0), Poster.capital(Kit.t("work.farms")), "own_farms"), Poster.fact(I18n.percent(x.own_trade, 0), Poster.capital(Kit.t("work.trade")), "own_trade"), Poster.fact(p._cash(x.unrecorded), Poster.capital(Kit.t("work.unrecorded")), "unrecorded"),
	], 4))
	if not x.gangs.is_empty():
		p.section(Kit.t("eco.gangs"))
	for g in x.gangs:
		var own := "gang:%s" % str(g.id).trim_prefix("gang:")
		var c := Kit.col(7)
		c.add_child(Kit.term(g.name, own, 18, Look.TEXT, Look.ui_bold))
		c.add_child(Kit.term(Poster.capital(", ".join(g.goods.map(func(y: Variant) -> String: return y.name if y is Dictionary else str(y)))), "black_market", 14, Look.TEXT_DIM))
		for k: Array in [["influence", Look.TEXT], ["power", Look.TEXT], ["heat", Look.TEXT]]:
			c.add_child(Cards.about(Poster.share(Poster.capital(Kit.t("eco." + k[0])), g[k[0]], k[1], "gang.%s/%d" % [k[0], Game.me()]), own))
		p.add(Kit.card(c))
	if x.has("markets"):
		p.section(Kit.t("eco.drugs"))
		var rows: Array = []
		for m in x.markets:
			var id := str(m.id)
			rows.append({"cells": [MarketPage.cut(MarketPage.good_link(p, m)), MarketPage.figure(p._cash(m.street_value), "street_value/" + id), MarketPage.figure(p._cash(m.exports), "drug_exports/" + id) if m.exports > 0.0 else MarketPage.none(), MarketPage.figure(p._cash(m.imports), "drug_imports/" + id) if m.imports > 0.0 else MarketPage.none()], "by": [str(m.name), float(m.street_value), float(m.exports), float(m.imports)]})
		p.add(Ledger.of([{"name": Kit.t("eco.good")}, {"name": Kit.t("eco.street"), "wide": 112.0, "figure": true, "topic": "street_value"}, {"name": Kit.t("eco.exports"), "wide": 104.0, "figure": true, "topic": "drug_exports"}, {"name": Kit.t("eco.imports"), "wide": 104.0, "figure": true, "topic": "drug_imports"}], rows, 1))

static func crypto(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.crypto")
	if x == null:
		return
	var ink := Book.ink("economy")
	if Game.can_act():
		var moves: Array = [Panels.act("economy.crypto_mine"), Panels.act("economy.crypto_trade")]
		if not Game.action_def("people.steal_crypto").is_empty():
			moves.append(Panels.act("people.steal_crypto"))
		p.add(Poster.actions(moves))
	for m in x.coins:
		var code := str(m.code)
		var c := Kit.col(9)
		c.add_child(Kit.row([Kit.wide(Kit.term("%s  %s" % [m.name, code], "coin.price/" + code, 18, Look.TEXT, Look.ui_bold)), Kit.number(I18n.num(m.price, 2) + " USD", Look.TEXT, 19, "coin.price/" + code), Kit.fixed(MarketPage.change(m.month_change, "coin.change/" + code, 1) if m.month_change != null else MarketPage.none(), 66)], 10))
		if m.history.size() > 1:
			c.add_child(Cards.attach(Lines.of([{"values": m.history, "tone": ink, "main": true}], Game.date() - m.history.size() + 1, func(v: float) -> String: return I18n.num(v, 2 if v < 100.0 else 0), false, Lines.SMALL), "coin.price/" + code))
		c.add_child(Poster.facts([
			Poster.fact(p._usd(m.market_usd), Poster.capital(Kit.t("eco.market_value")), "coin.market/" + code), Poster.fact(I18n.percent(m.trust, 0), Poster.capital(Kit.t("eco.trust")), "coin.trust/" + code), Poster.fact(I18n.percent(m.privacy, 0), Poster.capital(Kit.t("eco.privacy")), "coin.privacy/" + code), Poster.fact(p._usd(m.ours.usd) if m.get("ours") != null and m.ours.usd > 0.0 else "–", Poster.capital(Kit.t("eco.ours")), "coin.ours/" + code),
		], 4))
		for h in m.holders.slice(0, 5):
			c.add_child(Kit.row([MarketPage.cut(p._nation(h)), Kit.fixed(MarketPage.figure(p._usd(h.get("usd", 0.0)), "coin.holder/%s:%s" % [code, h.id]), 110)], 10))
		p.add(Kit.card(c))
	p.section(Kit.t("eco.miners"))
	for h in x.miners.slice(0, 10):
		var topic := "coin.miner/%d" % p._number(h)
		p.add(Kit.row([MarketPage.cut(p._nation(h)), Cards.attach(Kit.fixed(ScaleBar.of([[float(h.share), ink]], 1.0, [], 12.0), 180), topic), Kit.fixed(MarketPage.figure(I18n.num(h.twh, 1) + " TWh", topic), 90)], 12))
