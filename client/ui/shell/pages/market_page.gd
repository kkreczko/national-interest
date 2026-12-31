class_name MarketPage
extends RefCounted

const SECTORS := {"farming": "farmer", "mining": "tools", "industry": "factory", "energy": "bolt", "construction": "house", "services": "waiter"}

static func figure(s: String, topic: String, subject := "", ink := Look.TEXT) -> Control:
	var l := Kit.number(s, ink, 15, topic, subject)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return l

static func named(link: Control, kind: String, topic: String) -> Control:
	var c := Kit.col(-3)
	c.add_child(cut(link))
	var l := Kit.text(kind, 12, Look.TEXT_DIM)
	l.clip_text = true
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	c.add_child(Cards.attach(l, topic))
	return c

static func none() -> Control:
	var l := Kit.text("–", 15, Look.TEXT_DIM)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return Cards.skip(l)

static func coin(p: PanelBase, x: Dictionary) -> void:
	p._take(x)
	if not x.has("money"):
		var own: Dictionary = Game.defs.countries[Game.me()].currency
		p._money = {"code": own.code, "per_unit": float(own.per_usd), "fx": 1.0}

static func good_link(p: PanelBase, g: Dictionary) -> Control:
	var b: Button = p._good_link(g)
	b.text = Poster.capital(b.text)
	return b

static func cut(b: Control) -> Control:
	if b is Button:
		b.clip_text = true
		b.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return b

static func whole(b: Control) -> Control:
	if b is Button:
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return b

static func change(v: float, topic: String, better := 0) -> Control:
	return figure(Kit.signed(v) + "%", topic, "", Look.TEXT if better == 0 or absf(v) < 0.02 else Look.GREEN if signf(v) == better else Look.RED)

static func bar(share: float, topic: String, words: String, subject := "", ink: Variant = null, wide := 120.0) -> Control:
	var b := ScaleBar.of([[share, ink if ink != null else Book.ink("economy")]], 1.0, [], 12.0)
	b.custom_minimum_size.x = wide - 54.0
	var r := Kit.row([Kit.wide(b), Kit.fixed(figure(words, topic, subject), 46)], 8)
	return Cards.attach(r, topic, subject)

static func back(p: PanelBase, title: String) -> void:
	p.add(Kit.row([Cards.skip(Poster.square("back", func() -> void:
		p.args = {}
		p.reload())), Kit.wide(Kit.para(title, 24, Look.TEXT, Look.ui_bold))], 14))

static func overview(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.overview")
	if x == null:
		return
	p._take(x)
	var ink := Book.ink("economy")
	var grown := float(x.growth)
	p.add(Poster.lead(Kit.signed(grown) + "%", Kit.t("shell.economy.lead"), Trend.way("economy/overview", 0.0005), 1, "growth"))
	if x.history.gdp_real.size() > 1:
		var course := Lines.of([{"values": x.history.gdp_real.map(func(v: float) -> float: return v * float(p._money.per_unit)), "tone": ink, "main": true}], Game.date() - x.history.gdp_real.size() + 1, func(v: float) -> String: return I18n.money(v, p._money.code), false)
		course.set_meta("called", Kit.t("metric.gdp_real"))
		p.add(Cards.attach(course, "gdp_real"))
		p.add(Poster.note(Kit.t("shell.economy.line")))
	p.add(Poster.facts([
		Poster.fact(p._usd(x.gdp_usd), Poster.capital(Kit.t("metric.gdp")), "gdp"),
		Poster.fact(I18n.num(x.per_person_usd, 0) + " USD", Poster.capital(Kit.t("eco.per_person")), "gdp_pc"),
		Poster.fact(I18n.percent(x.inflation), Poster.capital(Kit.t("metric.inflation")), "inflation"),
		Poster.fact(I18n.percent(x.unemployment), Poster.capital(Kit.t("metric.unemployment")), "unemployment"),
		Poster.fact(I18n.num(x.wage * float(p._money.per_unit), 0) + " " + str(p._money.code), Poster.capital(Kit.t("eco.wage")), "wage"),
		Poster.fact(I18n.percent(x.policy_rate), Poster.capital(Kit.t("eco.rate")), "policy_rate"),
	], 3))
	p.section(Kit.t("shell.work"))
	var idle := roundf(float(x.unemployment) * 100.0)
	p.add(Cards.attach(Count.of([["jobless", Look.fill(Look.RED), idle], ["worker", ink, 100.0 - idle]], 24.0, 21.0, 25), "unemployment"))
	p.add(Poster.note(Kit.t("shell.work.about", {"n": Poster.people(float(x.unemployment) * float(x.labor_force)), "all": Poster.people(float(x.labor_force))})))
	if not x.shortages.is_empty():
		p.section(Kit.t("eco.shortages"))
		for s in x.shortages.slice(0, 8):
			p.add(Kit.row([cut(good_link(p, s)), bar(float(s.missing), "good.shortage/" + str(s.id), I18n.percent(s.missing, 0), "", Look.fill(Look.RED), 260.0)], 12))
	p.section(Kit.t("shell.economy.made"))
	p.add(Poster.note(Kit.t("shell.economy.sign")))
	for s in x.sectors:
		p.add(Poster.line(Poster.capital(str(s.name)), Count.of([[SECTORS.get(str(s.id), "factory"), ink, float(s.share) * 100.0]], 15.0, 15.0, 20), I18n.percent(s.share, 1), "sector/" + str(s.id)))
	p.section(Kit.t("shell.economy.uses"), "gdp")
	var steps: Array = x.uses.map(func(u: Dictionary) -> Dictionary: return {"name": Poster.capital(str(u.name)), "value": float(u.value), "good": 0.0})
	steps.append({"name": Poster.capital(Kit.t("eco.exports")), "value": float(x.exports), "good": 0.0})
	steps.append({"name": Poster.capital(Kit.t("eco.imports")), "value": -float(x.imports), "good": 0.0})
	var rest: float = float(x.gdp) - steps.reduce(func(n: float, s: Dictionary) -> float: return n + float(s.value), 0.0)
	if absf(rest) > float(x.gdp) * 0.005:
		steps.append({"name": Kit.t("shell.economy.rest"), "value": rest, "good": 0.0})
	steps.append({"name": Poster.capital(Kit.t("metric.gdp")), "value": float(x.gdp), "whole": true, "tone": ink})
	p.add(Cards.attach(Export.coin(Fall.of(steps, func(v: float) -> String: return p._cash(v).replace(" " + str(p._money.code), "")), p._money), "gdp"))
	p.add(Poster.note(Kit.t("shell.economy.uses.about", {"code": p._money.code})))
	p.section(Kit.t("eco.wages"))
	var reach := Pull.most(x.wages.map(func(w: Dictionary) -> float: return float(w.value) - 1.0))
	for w in x.wages:
		p.add(Poster.line(Poster.capital(str(w.name)), Pull.of(float(w.value) - 1.0, reach), Kit.signed(w.value - 1.0) + "%", "real_wage/" + str(w.id)))
	p.section(Kit.t("eco.mood"))
	p.add(Poster.share(Poster.capital(Kit.t("eco.consumers")), clampf(x.consumer_confidence, 0, 1), Look.TEXT, "consumers"))
	p.add(Poster.share(Poster.capital(Kit.t("eco.business")), clampf(x.business_confidence, 0, 1), Look.TEXT, "business"))
	if not x.tenths.is_empty():
		p.section(Kit.t("shell.tenths"), "gini")
		p.add(Poster.note(Kit.t("shell.tenths.about", {"top": I18n.num(float(x.tenths[9]) * 100.0, 0), "low": I18n.num(float(x.tenths[0]) * 100.0, 0 if float(x.tenths[0]) >= 0.01 else 1)})))
		_tenths(p, x.tenths, "coin", ink)
	p.add(Poster.share(Poster.capital(Kit.t("eco.gini")), x.gini, Look.TEXT, "gini"))
	if not x.wealth.tenths.is_empty():
		p.section(Kit.t("shell.wealth"))
		p.add(Poster.note(Kit.t("shell.wealth.about", {"all": p._cash(x.wealth.all), "years": I18n.num(float(x.wealth.all) / maxf(float(x.gdp), 1e-9), 1), "homes": p._cash(x.wealth.homes), "savings": p._cash(x.wealth.savings), "loans": p._cash(x.wealth.loans)})))
		_tenths(p, x.wealth.tenths, "house", ink)
		p.add(Poster.note(Kit.t("shell.wealth.within")))

static func _tenths(p: PanelBase, list: Array, sign: String, ink: Color) -> void:
	for i in 10:
		p.add(Cards.skip(Poster.line(Kit.t("shell.tenths.first" if i == 0 else "shell.tenths.last" if i == 9 else "shell.tenths.one", {"n": i + 1}), Count.of([[sign, ink if i == 9 else Look.TEXT, maxf(float(list[i]) * 100.0, 0.0)]], 15.0, 15.0, 20), I18n.percent(list[i], 1))))

static func goods(p: PanelBase) -> void:
	var q := {"sort": "demand"}
	if p.args.get("category", "") != "":
		q.category = p.args.category
	var x: Variant = await p.get_data("economy.market", q)
	if x == null:
		return
	p._take(x)
	var dear: Array = x.goods.filter(func(g: Dictionary) -> bool: return float(g.price_change) > 0.05)
	var bare: Array = x.goods.filter(func(g: Dictionary) -> bool: return float(g.shortage) > 0.02)
	p.add(Cards.skip(Poster.facts([
		Poster.fact(str(x.goods.size()), Kit.t("shell.market.all")),
		Poster.fact(str(dear.size()), Kit.t("shell.market.dear")),
		Poster.fact(str(bare.size()), Kit.t("shell.market.bare")),
	], 3)))
	var cat := OptionButton.new()
	cat.add_item(Poster.capital(Kit.t("eco.all")))
	for i in x.categories.size():
		cat.add_item(Poster.capital(str(x.categories[i].name)))
		if x.categories[i].id == p.args.get("category", ""):
			cat.select(i + 1)
	cat.item_selected.connect(func(i: int) -> void:
		p.args.category = "" if i == 0 else x.categories[i - 1].id
		p.reload())
	p.add(cat)
	var rows: Array = []
	for g in x.goods:
		var id := str(g.id)
		var name := Kit.row([cut(good_link(p, g))], 6)
		if g.capped or g.black_market > 0.05:
			var mark := Sign.of("stamp" if g.capped else "mask", 14, Look.RED)
			name.add_child(Cards.attach(mark, "price_cap" if g.capped else "black_market"))
		rows.append({"cells": [name, figure(I18n.percent(g.price, 0), "good.price/" + id), change(g.price_change, "good.price_year/" + id, -1), figure(I18n.percent(g.shortage, 0), "good.shortage/" + id, "", Look.RED if g.shortage > 0.05 else Look.TEXT) if g.shortage > 0.005 else none(), figure(I18n.percent(g.import_share, 0), "good.import_share/" + id), figure(p._cash(g.demand), "good.demand/" + id)],
			"by": [str(g.name), float(g.price), float(g.price_change), float(g.shortage), float(g.import_share), float(g.demand)]})
	p.add(Ledger.of([{"name": Kit.t("eco.good")}, {"name": Kit.t("eco.price"), "wide": 50.0, "figure": true, "topic": "good.price"}, {"name": Kit.t("eco.year"), "wide": 62.0, "figure": true, "topic": "good.price_year"}, {"name": Kit.t("eco.shortage"), "wide": 62.0, "figure": true, "topic": "good.shortage"}, {"name": Kit.t("eco.imported"), "wide": 58.0, "figure": true, "topic": "good.import_share"}, {"name": Kit.t("eco.demand"), "wide": 108.0, "figure": true, "topic": "good.demand"}], rows, 5))
	p.add(Poster.note(Kit.t("eco.price.about")))

static func good(p: PanelBase) -> void:
	var g: Variant = await p.get_data("economy.good", {"good": p.args.good})
	if g == null:
		return
	coin(p, g)
	var id := str(g.id)
	var ink := Book.ink("economy")
	back(p, Poster.capital(str(g.name)))
	p.add(Poster.lead(I18n.percent(g.price, 0), Kit.t("shell.good.lead", {"n": I18n.percent(g.world_price, 0)}), 0, 0, "good.price/" + id))
	var weeks := func(v: float) -> String: return I18n.num(v, 1) + " " + Kit.t("unit.weeks")
	p.add(Poster.facts([
		Poster.fact(p._cash(g.demand), Poster.capital(Kit.t("eco.demand")), "good.demand/" + id),
		Poster.fact(weeks.call(g.stock_weeks), Poster.capital(Kit.t("eco.stock")), "good.stock/" + id),
		Poster.fact(weeks.call(g.reserve_weeks), Poster.capital(Kit.t("eco.reserve")), "good.reserve/" + id),
	], 3))
	var moves: Array = [Cards.skip(Kit.button(Kit.t("ui.on_map"), func() -> void: Game.show_layer("price", {"good": g.id})))]
	if Game.can_act():
		moves.push_front(Panels.act("economy.reserve", {"good": g.id}))
		if not Game.action_def("nations.contract").is_empty():
			moves.append(Panels.act("nations.contract", {"good": g.id}))
	p.add(Poster.actions(moves))
	p.section(Kit.t("shell.good.flow"))
	var from: Array = []
	for s: Array in [["eco.output", g.output, "good.output/", ink], ["eco.imports", g.imports, "good.imports/", Look.TEXT]]:
		if float(s[1]) > 0.0:
			from.append({"name": Poster.capital(Kit.t(s[0])), "value": float(s[1]), "words": p._cash(s[1]), "topic": str(s[2]) + id, "tone": s[3]})
	var to: Array = []
	var small := 0.0
	var whole := maxf(float(g.demand) + float(g.exports), 1e-9)
	for u in g.use:
		if float(u.value) / whole > 0.03 and to.size() < 9:
			to.append({"name": Poster.capital(str(u.name)), "value": float(u.value), "words": p._cash(u.value), "topic": "good.use/%s:%s" % [id, u.id], "tone": Look.TEXT_DIM})
		else:
			small += float(u.value)
	if small > whole * 0.002:
		to.append({"name": Kit.t("shell.flow.rest"), "value": small, "words": p._cash(small), "topic": "", "tone": Look.TEXT_DIM.lerp(Look.SHEET, 0.4)})
	if float(g.exports) > 0.0:
		to.append({"name": Poster.capital(Kit.t("eco.exports")), "value": float(g.exports), "words": p._cash(g.exports), "topic": "good.exports/" + id, "tone": Look.TEXT})
	if not from.is_empty() and not to.is_empty():
		p.add(Export.coin(Flow.of(from, to, 260.0), p._money))
	for side: Array in [["eco.suppliers", g.suppliers, "good.imports/", "good.from/"], ["eco.buyers", g.buyers, "good.exports/", "good.to/"]]:
		if side[1].is_empty():
			continue
		p.section(Kit.t(side[0]), str(side[2]) + id)
		for s in side[1].slice(0, 8):
			var deal: String = "%s%s:%d" % [side[3], id, p._number(s)]
			p.add(Kit.row([cut(p._nation(s)), Cards.attach(Kit.fixed(ScaleBar.of([[float(s.share), ink]], 1.0, [], 12.0), 130), deal), Kit.fixed(figure(p._usd(s.usd), deal), 100), Kit.fixed(relation(s, p), 46)], 10))
	if not g.firms.is_empty():
		p.section(Kit.t("tab.firms"))
		p.add(IndustryPage.firm_table(p, g.firms))

static func relation(s: Dictionary, p: PanelBase) -> Control:
	return figure(Kit.signed(s.relation / 100.0), "relation", "country:%d" % p._number(s), Kit.opinion_color(s.relation / 100.0))

static func trade(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.trade")
	if x == null:
		return
	var ink := Book.ink("economy")
	var net := float(x.exports_usd) - float(x.imports_usd)
	p.add(Poster.lead(p._usd(absf(net)), Kit.t("shell.trade.more" if net >= 0.0 else "shell.trade.less"), Trend.way("economy/trade", 0.001), 1, "trade.balance"))
	var most := maxf(float(x.exports_usd), float(x.imports_usd))
	p.add(Poster.line(Poster.capital(Kit.t("eco.exports")), ScaleBar.of([[float(x.exports_usd), ink]], most, [], 18.0), p._usd(x.exports_usd), "trade.exports"))
	p.add(Poster.line(Poster.capital(Kit.t("eco.imports")), ScaleBar.of([[float(x.imports_usd), Look.TEXT]], most, [], 18.0), p._usd(x.imports_usd), "trade.imports"))
	if Game.can_act() and not Game.action_def("nations.contract").is_empty():
		p.add(Poster.actions([Panels.act("nations.contract")]))
	if not x.dependencies.is_empty():
		p.section(Kit.t("eco.dependencies"), "good.dependency")
		p.add(Poster.note(Kit.t("eco.dependencies.about")))
		for d in x.dependencies.slice(0, 10):
			var from: Dictionary = {"id": d.supplier.get("id"), "name": d.supplier.get("name", "")} if d.supplier is Dictionary else {"id": d.supplier, "name": str(d.supplier)}
			p.add(Kit.row([cut(good_link(p, d)), cut(p._nation(from)), Kit.fixed(bar(float(d.share), "good.dependency/" + str(d.id), I18n.percent(d.share, 0), "", Look.fill(Look.RED) if float(d.relation) < 0.0 else ink, 170.0), 170)], 12))
	p.section(Kit.t("shell.trade.goods"))
	p.add(Poster.note(Kit.t("shell.trade.areas")))
	for way: Array in [["exports", ink], ["imports", Look.TEXT]]:
		p.add(Cards.skip(Kit.text(Poster.capital(Kit.t("eco." + way[0])), 16, Look.TEXT, Look.ui_bold)))
		p.add(_goods(p, x, way[0], way[1]))
	p.section(Kit.t("eco.partners"))
	var top: float = x.partners.reduce(func(n: float, y: Dictionary) -> float: return maxf(n, maxf(float(y.imports_usd), float(y.exports_usd))), 1e-9)
	var rows: Array = []
	for y in x.partners:
		var who := str(p._number(y))
		var name := Kit.row([cut(p._nation(y))], 6)
		if y.free_trade:
			name.add_child(Cards.attach(Sign.of("paper", 14, Look.GREEN), "free_trade"))
		rows.append({"cells": [name, two(float(y.imports_usd) / top, p._usd(y.imports_usd), "trade.imports_from/" + who, Look.TEXT), two(float(y.exports_usd) / top, p._usd(y.exports_usd), "trade.exports_to/" + who, ink), relation(y, p)], "by": [str(y.name), float(y.imports_usd), float(y.exports_usd), float(y.relation)]})
	p.add(Ledger.of([{"name": Kit.t("eco.partner")}, {"name": Kit.t("eco.imports"), "wide": 172.0, "topic": "trade.imports"}, {"name": Kit.t("eco.exports"), "wide": 172.0, "topic": "trade.exports"}, {"name": Kit.t("ui.relation_short"), "wide": 66.0, "figure": true, "topic": "relation"}], rows, 2))
	p.section(Kit.t("eco.traded"))
	rows = []
	for g in x.goods:
		var id := str(g.id)
		rows.append({"cells": [cut(good_link(p, g)), figure(p._usd(g.imports_usd), "trade.good_imports/" + id), figure(p._usd(g.exports_usd), "trade.good_exports/" + id), figure(I18n.percent(g.import_share, 0), "good.import_share/" + id)], "by": [str(g.name), float(g.imports_usd), float(g.exports_usd), float(g.import_share)]})
	p.add(Ledger.of([{"name": Kit.t("eco.good")}, {"name": Kit.t("eco.imports"), "wide": 100.0, "figure": true, "topic": "trade.good_imports"}, {"name": Kit.t("eco.exports"), "wide": 100.0, "figure": true, "topic": "trade.good_exports"}, {"name": Kit.t("eco.imported"), "wide": 66.0, "figure": true, "topic": "good.import_share"}], rows, 1))

static func _goods(p: PanelBase, x: Dictionary, way: String, ink: Color) -> Control:
	var key := way + "_usd"
	var list: Array = x.goods.map(func(g: Dictionary) -> Dictionary: return {"name": Poster.capital(str(g.name)), "value": float(g[key]), "topic": "trade.good_%s/%s" % [way, g.id]})
	var rest: float = float(x[key]) - list.reduce(func(n: float, g: Dictionary) -> float: return n + g.value, 0.0)
	list.append({"name": Kit.t("shell.trade.rest"), "value": maxf(rest, 1e-6), "rest": true, "topic": "trade." + way})
	var a := Areas.of(list, ink, func(v: float) -> String: return p._usd(v))
	a.set_meta("called", Kit.t("shell.trade.goods") + ", " + Kit.t("eco." + way))
	return a

static func two(share: float, words: String, topic: String, ink: Color) -> Control:
	var b := ScaleBar.of([[share, ink]], 1.0, [], 12.0)
	b.custom_minimum_size.x = 44
	return Cards.attach(Kit.row([Kit.wide(b), Kit.fixed(figure(words, topic), 112)], 8), topic)
