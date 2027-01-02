class_name BudgetPage
extends RefCounted

const SMALL := 0.024
const RATES := {
	"social_contributions": ["social_contributions"], "vat": ["vat", "vat_food"], "income_tax": ["income_tax_low", "income_tax_mid", "income_tax_high"], "corporate_tax": ["corporate_tax", "windfall_tax"],
	"property_tax": ["property_tax", "wealth_tax"], "excise": ["excise_fuel", "excise_alcohol_tobacco"], "capital_gains_tax": ["capital_gains_tax"], "royalties": ["resource_royalty"], "audit_fines": ["audit_large", "audit_small"],
	"bank_levy": ["bank_levy"], "carbon_tax": ["carbon_tax"], "education": ["spend_education"], "health": ["spend_health"], "infrastructure": ["spend_infrastructure"], "research": ["spend_research"], "military": ["spend_military"],
	"police": ["spend_police"], "intelligence": ["spend_intelligence"], "administration": ["spend_administration"], "culture": ["spend_culture"], "housing": ["spend_housing"], "foreign_aid": ["spend_foreign_aid"],
}
const SIGNS := {
	"social_contributions": "people", "vat": "price", "income_tax": "worker", "fees": "stamp", "dividends": "factory", "corporate_tax": "owner", "property_tax": "house", "excise": "bolt", "capital_gains_tax": "growth", "customs": "gate",
	"royalties": "tools", "audit_fines": "paper", "bank_levy": "coins", "carbon_tax": "fire", "seizures": "chain", "loan_income": "coin", "central_bank_profit": "coin", "pensions": "pensioner", "other_transfers": "hand", "health": "ambulance", "administration": "official",
	"military": "soldier", "education": "student", "infrastructure": "road", "police": "siren", "bond_interest_home": "coins", "bond_interest": "globe", "subsidies": "wagon", "children": "child", "culture": "mask", "research": "drop",
	"social": "bowl", "housing": "house", "unemployment": "jobless", "foreign_aid": "globe", "projects": "tools", "intelligence": "eye", "prisons": "prisoner", "refugees": "refugee", "disability": "heart",
}
const MOVES := ["deficit", "cash", "currency", "assets", "assumed", "relief", "rest", "late"]

static func _stream(p: PanelBase, r: Dictionary, tone: Color) -> Dictionary:
	var topic := "budget." + str(r.id)
	var out := {"name": Poster.capital(str(r.name)), "value": float(r.year), "words": p._cash(r.year), "topic": topic, "tone": tone}
	if r.get("year_ago") != null and float(r.year_ago) > 1e-6:
		out.change = float(r.year) / float(r.year_ago) - 1.0
	var parts: Array = [] if r.get("parts") == null else r.parts.filter(func(i: Dictionary) -> bool: return float(i.year) > 1e-6)
	if parts.size() > 1:
		out.parts = parts.map(func(i: Dictionary) -> Dictionary: return {"name": Poster.capital(str(i.name)), "value": float(i.year), "words": p._cash(i.year), "topic": topic, "tone": tone})
	return out

static func _heap(p: PanelBase, list: Array, id: String, name: String, about: String, tone: Color) -> Dictionary:
	var all: float = list.reduce(func(n: float, r: Dictionary) -> float: return n + float(r.year), 0.0)
	return {"name": name, "value": all, "words": p._cash(all), "tone": tone, "topic": "own.budget." + id, "parts": list.map(func(r: Dictionary) -> Dictionary: return _stream(p, r, tone)),
		"card": {"name": name, "about": about, "unit": "money", "money": p._money, "value": {"now": all}, "parts": list.map(func(r: Dictionary) -> Dictionary: return {"name": Poster.capital(str(r.name)), "value": float(r.year), "topic": "budget." + str(r.id)})}}

static func _streams(p: PanelBase, side: String, list: Array, total: float, tone: Color) -> Array:
	var rows: Array = list.filter(func(r: Dictionary) -> bool: return float(r.year) > 1e-6)
	rows.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.year > b.year)
	var interest: Array = rows.filter(func(r: Dictionary) -> bool: return str(r.id).begins_with("bond_interest"))
	var small: Array = rows.filter(func(r: Dictionary) -> bool: return not r in interest and float(r.year) / total < SMALL)
	var out: Array = rows.filter(func(r: Dictionary) -> bool: return not r in interest and not r in small).map(func(r: Dictionary) -> Dictionary: return _stream(p, r, tone))
	if interest.size() > 1:
		out.append(_heap(p, interest, "interest", Kit.t("shell.flow.interest"), Kit.t("shell.flow.interest.about"), tone))
	elif interest.size() == 1:
		out.append(_stream(p, interest[0], tone))
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.value > b.value)
	if small.size() > 1:
		out.append(_heap(p, small, "small." + side, Kit.t("shell.flow.rest"), Kit.t("shell.flow.rest.about"), tone.lerp(Look.SHEET, 0.4)))
	elif small.size() == 1:
		out.append(_stream(p, small[0], tone))
	return out

static func flow(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.budget")
	if x == null:
		return
	p._money = x.get("money", p._money)
	var ink := Book.ink("economy")
	var gone := float(x.balance)
	p.add(Poster.lead(p._cash(absf(gone)), Kit.t("shell.budget.short" if gone < 0.0 else "shell.budget.over", {"n": I18n.percent(absf(x.balance_gdp))}), 0, 0, "balance"))
	var most := maxf(float(x.revenue_total), float(x.spending_total))
	var from := _streams(p, "revenue", x.revenue, most, ink)
	var to := _streams(p, "spending", x.spending, most, Look.TEXT_DIM)
	if gone < 0.0:
		from.append({"name": Kit.t("shell.flow.missing"), "value": -gone, "words": "− " + str(p._cash(-gone)), "topic": "balance", "tone": Look.fill(Look.RED), "ink": Look.RED})
	else:
		to.append({"name": Kit.t("shell.flow.left"), "value": gone, "words": "+ " + str(p._cash(gone)), "topic": "balance", "tone": Look.fill(Look.GREEN), "ink": Look.GREEN})
	p.add(Kit.row([Kit.wide(Kit.term(Kit.t("eco.revenue.all") + " " + str(p._cash(x.revenue_total)), "revenue", 16, Look.TEXT, Look.ui_bold)), Kit.term(Kit.t("eco.spending.all") + " " + str(p._cash(x.spending_total)), "spending", 16, Look.TEXT, Look.ui_bold)], 12))
	p.add(Export.coin(Flow.of(from, to), p._money))
	p.add(Poster.note(Kit.t("shell.flow.reading")))
	p.section(Poster.capital(Kit.t("eco.debt")), "debt")
	p.add(Poster.facts([
		Poster.fact(p._cash(x.debt), Kit.t("eco.debt"), "debt"),
		Poster.fact(I18n.percent(x.debt_gdp, 0), Kit.t("eco.debt_gdp"), "debt_gdp"),
		Poster.fact(p._cash(x.interest_year), Kit.t("eco.interest"), "interest"),
		Poster.fact(I18n.percent(x.yield), Kit.t("eco.yield"), "bond_yield"),
		Poster.fact(I18n.percent(x.collection, 0), Kit.t("eco.collection"), "collection"),
		Poster.fact(I18n.percent(x.funding, 0), Kit.t("eco.funding"), "funding"),
	], 3))
	_procedure(p, x.get("procedure"))
	_debt(p, x, ink)

static func _procedure(p: PanelBase, x: Variant) -> void:
	if x == null:
		return
	p.section(Kit.t("eco.procedure"), "balance_gdp")
	p.add(Poster.note(Kit.t("eco.procedure.ask", {"limit": I18n.percent(x.limit), "year": floori(float(x.due) / 12.0), "pace": I18n.percent(x.pace)})))
	var facts := [
		Poster.fact(I18n.percent(x.asked), Kit.t("eco.procedure.asked"), "procedure_path"),
		Poster.fact(I18n.percent(x.gap), Kit.t("eco.procedure.gap"), "procedure_gap"),
	]
	if x.euro:
		facts.append(Poster.fact(p._cash(x.fine), Kit.t("eco.procedure.fine"), "procedure_fine"))
	if float(x.funds) > 0.0:
		facts.append(Poster.fact(p._cash(x.funds), Kit.t("eco.procedure.funds"), "procedure_funds"))
	p.add(Poster.facts(facts, 3))
	var words := [Kit.t("eco.procedure.bad", {"n": I18n.percent(x.over)}) if x.strayed else Kit.t("eco.procedure.good")]
	if x.fined:
		words.append(Kit.t("eco.procedure.fined"))
	elif x.notice:
		words.append(Kit.t("eco.procedure.notice"))
	if x.holds != null:
		words.append(Kit.t("eco.procedure.held", {"date": I18n.date(int(x.holds))}))
	if x.next != null:
		words.append(Kit.t("eco.procedure.next", {"date": I18n.date(int(x.next))}))
	words.append(Kit.t("eco.procedure.reading"))
	p.add(Poster.note(" ".join(words)))

static func _debt(p: PanelBase, x: Dictionary, ink: Color) -> void:
	var w: Variant = x.get("debt_window")
	if w == null or int(w.months) < 1:
		return
	var steps: Array = [{"name": Kit.t("shell.debt.before", {"date": I18n.date(int(w.since))}), "value": float(w.start), "whole": true, "tone": Look.TEXT_DIM}]
	var now := float(w.start)
	for k: String in MOVES:
		var v := float(w[k]) * (-1.0 if k == "relief" else 1.0)
		now += v
		if absf(v) > absf(float(w.start)) * 0.0002:
			steps.append({"name": Kit.t("shell.debt." + k), "value": v})
	steps.append({"name": Kit.t("shell.debt.now"), "value": now, "whole": true, "tone": ink})
	var fall := Export.coin(Fall.of(steps, func(v: float) -> String: return p._cash(v).replace(" " + str(p._money.code), "")), p._money)
	var words := [Kit.t("shell.debt.reading")]
	if int(w.months) < 12:
		words.push_front(Kit.t("shell.debt.since", {"date": I18n.date(int(w.since)), "n": I18n.count("shell.months", int(w.months), {"n": int(w.months)})}))
	if fall._low > 0.0:
		words.append(Kit.t("shell.debt.cut"))
	p.section(Kit.t("shell.debt.year" if int(w.months) >= 12 else "shell.debt.moves"), "debt")
	p.add(Cards.attach(fall, "debt"))
	p.add(Poster.note(" ".join(words)))

static func hundred(p: PanelBase, side: String) -> void:
	var x: Variant = await p.get_data("economy.budget")
	var list: Variant = await p.get_data("politics.policies")
	if x == null or list == null:
		return
	p._money = x.get("money", p._money)
	var by := {}
	for i in list:
		by[str(i.id)] = i
	var income := side == "revenue"
	var ink := Book.ink("economy")
	var total := float(x[side + "_total"])
	p.add(Poster.lead(I18n.percent(total / maxf(float(x.gdp), 1e-9), 0), Kit.t("shell.budget.taken" if income else "shell.budget.given", {"n": p._cash(total)}), 0, 0, side))
	if Game.can_act():
		var domain := "tax" if income else "spending"
		p.offer([Cards.skip(Kit.button(Kit.t("eco.change_taxes" if income else "eco.change_spending"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": domain}), true))])
	p.section(Kit.t("shell.budget.hundred" if income else "shell.budget.hundred_out"), side)
	p.add(Poster.note(Kit.t("shell.budget.coin")))
	var rows: Array = x[side].filter(func(r: Dictionary) -> bool: return float(r.year) > 1e-6)
	rows.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.year > b.year)
	var shown := {}
	var small: Array = []
	for r: Dictionary in rows:
		var coins := float(r.year) / total * 100.0
		if coins < 0.25:
			small.append(r)
			continue
		var c := Kit.col(3)
		c.add_child(Poster.line(Poster.capital(str(r.name)), Count.exact([["coin", ink if income else Look.TEXT, coins]], 15.0, 17.0), p._cash(r.year), "budget." + str(r.id)))
		var rates := _rates(RATES.get(str(r.id), []), by, shown)
		if rates != null:
			var pad := MarginContainer.new()
			pad.add_theme_constant_override("margin_left", int(Poster.LABEL) + 12)
			pad.add_child(rates)
			c.add_child(pad)
		p.add(Poster.marked(str(SIGNS.get(str(r.id), "coins")), c, 24.0))
	if not small.is_empty():
		p.section(Kit.t("shell.budget.crumbs"))
		p.add(Poster.facts(small.map(func(r: Dictionary) -> Control: return Poster.fact(p._cash(r.year), Poster.capital(str(r.name)), "budget." + str(r.id))), 3))
	var idle: Array = list.filter(func(i: Dictionary) -> bool: return i.domain == ("tax" if income else "spending") and not shown.has(str(i.id)))
	if not idle.is_empty():
		p.section(Kit.t("shell.budget.other_rates"))
		p.add(Poster.facts(idle.map(func(i: Dictionary) -> Control: return Poster.fact(str(i.shown), Poster.capital(str(i.name)), "policy." + str(i.id))), 3))

static func _rates(ids: Array, by: Dictionary, shown: Dictionary) -> Control:
	var f := Kit.flow([], 14)
	for id: String in ids:
		if by.has(id):
			var name := str(by[id].name)
			shown[id] = true
			var words: String = name.get_slice(": ", 1) + " " + str(by[id].shown) if name.contains(": ") or ids.size() > 1 else Kit.t("shell.budget.plan" if id.begins_with("spend_") else "shell.budget.rate", {"n": by[id].shown})
			f.add_child(Cards.attach(Kit.text(Poster.capital(words), 13, Look.TEXT_DIM), "policy." + id))
	return f if f.get_child_count() > 0 else null

static func build(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.projects")
	if x == null:
		return
	p._money = x.get("money", p._money)
	var left: float = x.active.reduce(func(n: float, i: Dictionary) -> float: return n + maxf(float(i.cost) - float(i.spent), 0.0), 0.0)
	p.add(Cards.skip(Poster.lead(p._cash(left), Kit.t("shell.build.lead", {"n": x.active.size()}))) if not x.active.is_empty() else Cards.skip(Kit.para(Kit.t("shell.build.none"), 18, Look.TEXT, Look.ui_medium)))
	if Game.can_act():
		p.offer([Panels.act("economy.project", {}, Kit.t("eco.new_project"))])
	for part: String in ["active", "finished"]:
		if x[part].is_empty():
			continue
		p.section(Kit.t("eco.projects." + part))
		for i: Dictionary in x[part].slice(0, 20):
			p.add(_site(p, i, part == "active"))

static func _site(p: PanelBase, i: Dictionary, live: bool) -> Control:
	var id := str(int(i.index))
	var place := int(str(i.region.id if i.region is Dictionary else i.region).trim_prefix("region:"))
	var c := Kit.col(7)
	c.add_child(Kit.row([Kit.wide(Kit.term(Poster.capital(str(i.name)), "project." + str(i.kind), 18, Look.TEXT, Look.ui_bold)), Kit.entity("region:%d" % place, Game.region_name(place), 15)]))
	c.add_child(Poster.line(Kit.t("shell.build.done"), Poster.level(float(i.progress), Book.ink("economy")), I18n.percent(i.progress, 0), "project.progress/" + id))
	c.add_child(Poster.line(Kit.t("shell.build.paid"), Poster.level(float(i.spent) / maxf(float(i.cost), 1e-9), Look.TEXT_DIM), "%s / %s" % [p._cash(i.spent), p._cash(i.cost)], "project.cost/" + id))
	var foot := Kit.flow([], 16)
	if i.get("contractor") is Dictionary and i.contractor.get("name") != null:
		foot.add_child(Kit.term(Kit.t("eco.contractor") + ": " + str(i.contractor.name), str(i.contractor.id), 14, Look.TEXT_DIM))
	if live:
		foot.add_child(Kit.term(Poster.capital(Kit.t("eco.months_left", {"n": I18n.num(i.months_left, 0)})), "project.progress/" + id, 14, Look.TEXT_DIM))
	elif i.get("cancelled", false):
		foot.add_child(Kit.text(Poster.capital(Kit.t("eco.cancelled")), 14, Look.RED))
	c.add_child(foot)
	return p.pick(Kit.card(c), "project:%s" % id, "%s, %s" % [i.name, Game.region_name(place)], [Panels.act("economy.cancel_project", {"project": i.index})] if live and Game.can_act() else [])
