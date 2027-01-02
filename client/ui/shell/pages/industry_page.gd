class_name IndustryPage
extends RefCounted

const COSTS := ["revenue", "subsidy", "inputs", "energy", "wages", "tax", "audit", "interest", "carbon", "other"]

static func _workers(v: float) -> String:
	return CardBody.show(v, "people", {})

static func list(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.industries")
	if x == null:
		return
	p._take(x)
	var live: Array = x.industries.filter(func(i: Dictionary) -> bool: return i.output > 0)
	var slack: Array = live.filter(func(i: Dictionary) -> bool: return i.supplied < 0.9)
	p.add(Cards.skip(Poster.facts([
		Poster.fact(str(live.size()), Kit.t("shell.industries.all")),
		Poster.fact(str(live.filter(func(i: Dictionary) -> bool: return i.profit < 0).size()), Kit.t("shell.industries.loss")),
		Poster.fact(str(slack.size()), Kit.t("shell.industries.short")),
	], 3)))
	p.add(Poster.note(Kit.t("eco.industries.about")))
	var rows: Array = []
	for i in live:
		var id := str(i.id)
		rows.append({"cells": [MarketPage.cut(p._go("industry", "industry", i.id, Poster.capital(str(i.name)), "industry.output/" + id)), MarketPage.figure(p._cash(i.output), "industry.output/" + id), MarketPage.change(i.output_change, "industry.change/" + id, 1), MarketPage.figure(I18n.percent(i.margin, 0), "industry.margin/" + id, "", Look.RED if i.margin < 0.0 else Look.TEXT), MarketPage.figure(I18n.percent(i.load, 0), "industry.load/" + id), MarketPage.figure(I18n.percent(i.supplied, 0), "industry.supplied/" + id, "", Look.RED if i.supplied < 0.9 else Look.TEXT), MarketPage.figure(_workers(i.workers), "industry.workers/" + id)],
			"by": [str(i.name), float(i.output), float(i.output_change), float(i.margin), float(i.load), float(i.supplied), float(i.workers)]})
	p.add(Ledger.of([{"name": Kit.t("eco.industry")}, {"name": Kit.t("eco.output"), "wide": 96.0, "figure": true, "topic": "industry.output"}, {"name": Kit.t("eco.year"), "wide": 56.0, "figure": true, "topic": "industry.change"}, {"name": Kit.t("eco.margin"), "wide": 44.0, "figure": true, "topic": "industry.margin"}, {"name": Kit.t("eco.load"), "wide": 62.0, "figure": true, "topic": "industry.load"}, {"name": Kit.t("eco.supplied"), "wide": 58.0, "figure": true, "topic": "industry.supplied"}, {"name": Kit.t("eco.workers"), "wide": 74.0, "figure": true, "topic": "industry.workers"}], rows, 1))

static func one(p: PanelBase) -> void:
	var i: Variant = await p.get_data("economy.industry", {"industry": p.args.industry})
	if i == null:
		return
	MarketPage.coin(p, i)
	var id := str(i.id)
	MarketPage.back(p, Poster.capital(str(i.name)))
	p.add(Poster.lead(p._cash(i.output), Kit.t("shell.industry.lead"), 0, 0, "industry.output/" + id))
	p.add(Poster.facts([
		Poster.fact(p._cash(i.profit), Poster.capital(Kit.t("eco.profit")), "industry.profit/" + id),
		Poster.fact(_workers(i.workers), Poster.capital(Kit.t("eco.workers")), "industry.workers/" + id),
		Poster.fact(I18n.percent(i.concentration, 0), Poster.capital(Kit.t("eco.concentration")), "industry.concentration/" + id),
	], 3))
	p.add(Poster.share(Poster.capital(Kit.t("eco.load")), i.load, Book.ink("economy"), "industry.load/" + id))
	p.add(Poster.line(Poster.capital(Kit.t("eco.margin")), Pull.of(float(i.margin), maxf(Pull.most([i.margin]), 0.2)), I18n.percent(i.margin), "industry.margin/" + id))
	p.add(Poster.actions([GoodsPage.chain_button(p, {"industry": id})]))
	p.section(Kit.t("eco.inputs"))
	for x in i.inputs.slice(0, 12):
		var bit := "industry.input/%s:%s" % [id, x.id]
		p.add(Kit.row([MarketPage.cut(MarketPage.good_link(p, x)), Kit.fixed(MarketPage.bar(float(x.share), bit, I18n.percent(x.share, 0), "", null, 180.0), 180), Kit.fixed(MarketPage.change(x.price_change, "good.price_year/" + str(x.id), -1), 62), Kit.fixed(MarketPage.figure(I18n.percent(x.shortage, 0), "good.shortage/" + str(x.id), "", Look.RED) if x.shortage > 0.005 else MarketPage.none(), 44)], 10))
	p.section(Kit.t("eco.where"))
	var top: float = i.regions.reduce(func(n: float, r: Dictionary) -> float: return maxf(n, float(r.output)), 1e-9)
	for r in i.regions.slice(0, 10):
		var at := "region:%s" % str(r.id).trim_prefix("region:")
		p.add(Kit.row([MarketPage.cut(Kit.entity(at, r.name)), Cards.attach(Kit.fixed(ScaleBar.of([[float(r.output) / top, Book.ink("economy")]], 1.0, [], 12.0), 120), "industry.regional/" + id, at), Kit.fixed(MarketPage.figure(p._cash(r.output), "industry.regional/" + id, at), 104), Kit.fixed(MarketPage.figure(I18n.num(r.workers, 1) + " " + Kit.t("unit.thousand"), "industry.regional_workers/" + id, at), 84)], 10))
	p.section(Kit.t("tab.firms"))
	p.add(firm_table(p, i.firm_list))

static func _firm_id(f: Dictionary) -> String:
	return str(f.id) if str(f.id).begins_with("firm:") else "firm:%s" % f.id

static func firm_table(p: PanelBase, list_of: Array) -> Control:
	var rows: Array = []
	for f in list_of:
		var id := _firm_id(f)
		var words := MarketPage.named(p._go("firms", "firm", id, f.name, id), ", ".join([f.get("industry_name", ""), f.get("ownership_name", "")].filter(func(s: Variant) -> bool: return str(s) != "")), id)
		var gain := float(f.get("profit", 0.0))
		rows.append({"cells": [words, MarketPage.figure(p._cash(f.get("revenue", 0.0)), "firm.revenue", id), MarketPage.figure(p._cash(gain), "firm.profit", id, Look.RED if gain < 0.0 else Look.TEXT), MarketPage.figure(_workers(f.get("workers", 0.0)), "firm.workers", id)], "by": [str(f.name), float(f.get("revenue", 0.0)), gain, float(f.get("workers", 0.0))]})
	return Ledger.of([{"name": Kit.t("eco.firm")}, {"name": Kit.t("eco.revenue"), "wide": 104.0, "figure": true, "topic": "firm.revenue"}, {"name": Kit.t("eco.profit"), "wide": 104.0, "figure": true, "topic": "firm.profit"}, {"name": Kit.t("eco.workers"), "wide": 78.0, "figure": true, "topic": "firm.workers"}], rows, 1)

static func firms(p: PanelBase) -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("ui.search")
	find.text = p.args.get("search", "")
	find.text_submitted.connect(func(s: String) -> void:
		p.args.search = s
		p.args.offset = 0
		p.reload())
	var own := ["", "private", "listed", "state", "foreign"]
	var o := OptionButton.new()
	for k: String in own:
		o.add_item(Poster.capital(Kit.t("eco.all") if k == "" else Kit.t("ownership." + k)))
	o.select(own.find(p.args.get("ownership", "")))
	o.item_selected.connect(func(i: int) -> void:
		p.args.ownership = own[i]
		p.args.offset = 0
		p.reload())
	p.add(Kit.row([Kit.wide(find), o, p._picker(p.FIRM_SORT, p.args.get("sort", "revenue"), "eco.sort.", "sort")], 10))
	var q := {"services": str(p.args.get("search", "")) != "", "sort": p.args.get("sort", "revenue"), "offset": p.args.get("offset", 0), "limit": 25}
	for k: String in ["search", "ownership"]:
		if str(p.args.get(k, "")) != "":
			q[k] = p.args[k]
	var x: Variant = await p.get_data("economy.firms", q)
	if x == null:
		return
	p._take(x)
	p.add(firm_table(p, x.firms))
	var at := int(p.args.get("offset", 0))
	var nav := Kit.row([Kit.text("%d–%d / %d" % [at + 1, at + x.firms.size(), int(x.total)], 14, Look.TEXT_DIM), Kit.fill()], 8)
	for s: Array in [[-25, "back"], [25, "onward"]]:
		var b := Poster.square(s[1], func() -> void:
			p.args.offset = maxi(at + s[0], 0)
			p.reload())
		b.disabled = at + s[0] < 0 or at + s[0] >= int(x.total)
		nav.add_child(b)
	p.add(Cards.skip(nav))

static func firm(p: PanelBase) -> void:
	var f: Variant = await p.get_data("economy.firm", {"firm": p.args.firm})
	if f == null:
		return
	p._take(f)
	var id := str(f.id)
	var own := str(p.args.firm)
	MarketPage.back(p, str(f.name))
	p.add(Cards.attach(Kit.dim("%s · %s%s" % [f.industry_name, f.ownership_name, " · " + Kit.t("eco.bankrupt") if f.bankrupt else ""], 15), own))
	var service := str(f.sector) == "public"
	p.add(Cards.attach(Poster.lead(p._cash(absf(f.profit)), Kit.t(("shell.service.gain" if service else "shell.firm.gain") if f.profit >= 0.0 else ("shell.service.loss" if service else "shell.firm.loss"))), "firm.profit", id))
	p.add(Poster.facts([
		_fact(p._cash(f.revenue), "eco.revenue", "firm.revenue", id), _fact(p._cash(f.value), "eco.value", "firm.value", id), _fact(p._cash(f.debt), "eco.debt", "firm.debt", id),
		_fact(p._cash(f.cash) if f.cash != null else Kit.t("shell.firm.hidden"), "eco.cash", "firm.cash", id), _fact(_workers(f.workers), "eco.workers", "firm.workers", id), _fact(I18n.percent(f.market_share, 0), "eco.market_share", "firm.market_share", id),
	], 3))
	if f.get("ceo") != null and f.ceo.get("id") != null:
		p.add(Kit.row([Kit.term(Kit.t("eco.ceo"), "firm_people", 15, Look.TEXT_DIM), Kit.entity(str(f.ceo.id) if str(f.ceo.id).begins_with("person") else "person:%s" % f.ceo.id, f.ceo.name, 16)], 10))
	if f.get("board") != null:
		p.add(Kit.para(Kit.t("minds.firm.pace", {"pace": I18n.num(f.board.pace * 100, 0), "until": I18n.date(int(f.board.until))}), 15))
		p.add(Kit.text(Kit.t("minds.mark"), 13, Look.TEXT_DIM))
	if Game.can_act():
		p.add(Poster.actions([Panels.act("economy.inspect_firm", {"firm": own}), Panels.act("economy.rescue_firm", {"firm": own}), Cards.attach(Kit.button(Kit.t("ui.exchange.open"), func() -> void: Game.open_panel.emit("exchange", {"tab": "companies", "firm": own})), "share.price", own)]))
	p.add(Poster.actions([GoodsPage.chain_button(p, {"firm": id})]))
	p.section(Kit.t("eco.account"))
	var steps: Array = []
	for k: String in COSTS:
		var v := float(f.year.get(k, 0.0))
		if absf(v) > absf(float(f.year.revenue)) * 0.001:
			steps.append({"name": Kit.t("eco.year." + k), "value": v, "good": 0.0})
	steps.append({"name": Kit.t("eco.year.profit"), "value": float(f.year.get("profit", 0.0)), "whole": true, "tone": Book.ink("economy")})
	p.add(Cards.attach(Export.coin(Fall.of(steps, func(v: float) -> String: return p._cash(v).replace(" " + str(p._money.code), "")), p._money), "firm.profit", own))
	if f.history.size() > 1:
		p.section(Kit.t("shell.firm.past"))
		p.add(Cards.attach(Lines.of([{"values": f.history.map(func(v: float) -> float: return v * float(p._money.per_unit)), "tone": Book.ink("economy"), "main": true}], Game.date() - f.history.size() + 1, func(v: float) -> String: return I18n.money(v, p._money.code)), "firm.profit", own))
	if not f.people.is_empty():
		p.section(Kit.t("eco.people"), "firm_people")
		p.add(Poster.note(Kit.t("eco.people.about")))
		for y in f.people.slice(0, 14):
			p.add(Kit.row([MarketPage.cut(Kit.entity(str(y.id) if str(y.id).contains(":") else "person:%s" % y.id, y.name)), Kit.term(str(y.kind), "firm_people", 14, Look.TEXT_DIM), Cards.attach(Kit.fixed(ScaleBar.of([[float(y.strength), Look.TEXT]], 1.0, [], 12.0), 100), "firm_people")], 12))
	p.section(Kit.t("eco.owners"), "firm_owner")
	for y in f.owners:
		p.add(Kit.row([MarketPage.cut(Kit.entity(str(y.id), y.name) if y.get("id") != null else Kit.term(y.name, "firm_owner")), Kit.fixed(MarketPage.bar(float(y.share), "firm_owner", I18n.percent(y.share, 0), "", null, 220.0), 220)], 12))
	p.section(Kit.t("eco.plants"))
	for y in f.plants:
		var at := "region:%s" % str(y.region).trim_prefix("region:")
		p.add(Kit.row([MarketPage.cut(Kit.entity(at, y.name)), Kit.fixed(MarketPage.figure(p._cash(y.output), "firm.plant/" + at, own), 104), Kit.fixed(MarketPage.figure(I18n.percent(y.load, 0), "firm.plant_load/" + at, own), 50), Kit.fixed(MarketPage.figure(I18n.num(y.workers, 1) + " " + Kit.t("unit.thousand"), "firm.plant_workers/" + at, own), 84)], 10))
	if not f.news.is_empty():
		p.section(Kit.t("eco.news"))
		for n in f.news.slice(0, 8):
			p.add(Cards.skip(Kit.row([Kit.fixed(Kit.text(I18n.date(int(n.date)), 14, Look.TEXT_DIM), 120), Kit.wide(Kit.para(n.title, 15))], 10)))

static func _fact(value: String, key: String, topic: String, subject: String) -> Control:
	return Cards.attach(Poster.fact(value, Poster.capital(Kit.t(key))), topic, subject)
