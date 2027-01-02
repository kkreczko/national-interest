class_name ExchangePage
extends RefCounted

static func _part(v: float) -> String:
	return I18n.percent(v, 0)

static func _rise(v: float) -> String:
	return Kit.signed(v) + "%"

static func _fact(v: String, key: String, topic: String, subject := "") -> Control:
	return Cards.attach(Poster.fact(v, Poster.capital(Kit.t(key))), topic, subject)

static func _whole_year() -> bool:
	return Game.date() - int(Game.status.meta.get("start", 0)) * 12 >= 12

static func _year() -> String:
	return Kit.t("ui.exchange.year" if _whole_year() else "shell.exchange.start")

static func _move(v: Variant, topic: String, subject := "") -> Control:
	return MarketPage.none() if v == null else MarketPage.figure(_rise(v), topic, subject, Look.TEXT if absf(float(v)) < 0.02 else Look.GREEN if float(v) > 0.0 else Look.RED)

static func floor(p: PanelBase) -> void:
	var x: Variant = await p.get_data("market.exchange", p._place())
	if x == null:
		return
	p._money = x.money
	if not x.has("index"):
		p.add(Kit.para(Kit.t("ui.exchange.none"), 17))
		return
	var ink := Book.ink("economy")
	var home := "country:%d" % int(p.args.get("country", Game.me()))
	if p.args.has("country") and int(p.args.country) != Game.me():
		MarketPage.back(p, Kit.t("ui.exchange.city", {"city": x.city}))
	p.add(Cards.attach(Poster.lead(I18n.num(x.index, 0), Kit.t("shell.bourse.lead", {"city": x.city, "n": Kit.known(x.month, _rise)}), Trend.way("exchange/floor", 0.05) if home == "country:%d" % Game.me() else 0, 1), "stock_index", home))
	if not x.open:
		p.add(Cards.attach(Kit.para(Kit.t("ui.exchange.closed", {"n": int(x.closed)}), 16, Look.RED), "stock.rules"))
	if x.history.size() > 1:
		p.add(Cards.attach(Lines.of([{"values": x.history, "tone": ink, "main": true}], Game.date() - x.history.size() + 1, func(v: float) -> String: return I18n.num(v, 0), false, Lines.TALL, _signs(x.marks)), "stock_index", home))
	p.add(Poster.facts([
		_fact(p._cash(x.value), "eco.value", "stock_value", home), _fact(I18n.percent(x.value_gdp, 0), "ui.exchange.size", "stock.size", home), _fact(_rise(x.from_peak), "ui.exchange.fall", "stock.fall", home),
		_fact(I18n.num(x.pe, 1), "ui.exchange.pe", "stock.pe", home), _fact(I18n.percent(x["yield"]), "ui.exchange.yield", "stock.yield", home), _fact(Kit.known(x.year, _rise, true), "ui.exchange.year" if _whole_year() else "shell.exchange.start", "stock.year", home),
		_fact(Kit.known(x.swing, _part, true), "ui.exchange.swing", "stock.swing", home), _fact(Kit.known(x.turnover, _part, true), "ui.exchange.turnover", "stock.turnover", home), _fact(p._cash(x.margin), "ui.exchange.margin", "stock.margin", home),
	], 3))
	if not await p.breathe():
		return
	p.section(Kit.t("ui.exchange.why"), "stock.reason")
	if x.why.is_empty():
		p.add(Poster.note(Kit.t("ui.exchange.why.none" if x.month != null else "ui.first_month.note")))
	reasons(p, x.why)
	p.section(Kit.t("ui.exchange.holders"), "stock.holder")
	p.add(Poster.note(Kit.t("shell.bourse.sign")))
	for h in x.holders:
		p.add(Poster.line(Poster.capital(str(h.name)), Count.exact([["coin", ink, float(h.share) * 100.0]], 15.0, 17.0), I18n.percent(h.share, 1), "stock.holder/" + str(h.id)))
	if not await p.breathe():
		return
	p.section(Kit.t("ui.exchange.sectors"), "stock.sector")
	for s in x.sectors:
		var bar := ScaleBar.of([[float(s.share), ink]], 1.0, [], 12.0)
		p.add(Cards.attach(Kit.row([Kit.fixed(Kit.text(Poster.capital(str(s.name)), 15), 170), Kit.wide(bar), Kit.fixed(MarketPage.figure(I18n.percent(s.share, 0), "stock.sector"), 50), Kit.fixed(_move(s.month, "stock.sector"), 66)], 12), "stock.sector"))
	if not await p.breathe():
		return
	p.section(Kit.t("ui.exchange.mood"))
	var mood: Dictionary = x.mood
	p.add(Poster.facts([
		_fact(_rise(exp(mood.outlook) - 1.0), "ui.exchange.outlook", "stock.outlook", home), _fact(I18n.percent(mood.risk_premium), "ui.exchange.premium", "stock.premium", home), _fact(I18n.percent(mood.usual_premium), "ui.exchange.usual_premium", "stock.usual_premium", home),
		_fact(I18n.percent(mood.real_yield), "ui.exchange.real_yield", "stock.real_yield", home), _fact(I18n.percent(mood.trend_followers, 0), "ui.exchange.followers", "stock.followers", home), _fact(I18n.percent(x.foreign, 0), "ui.exchange.foreign", "stock.foreign", home),
	], 3))
	for side: String in ["up", "down"]:
		p.section(Kit.t("ui.exchange." + side), "share.change")
		if x.month == null:
			p.add(Poster.note(Kit.t("ui.first_month.note")))
		else:
			p.add(table(p, x[side], false, 2, side == "up"))
	if not await p.breathe():
		return
	p.section(Kit.t("ui.exchange.top"), "firm.value")
	p.add(table(p, x.top.slice(0, 12)))
	if not x.marks.is_empty():
		p.section(Kit.t("ui.exchange.marks"), "stock.reason")
		marks(p, x.marks)

static func _signs(list: Array) -> Array:
	return list.map(func(m: Dictionary) -> Dictionary: return {"date": int(m.date), "sign": "up" if float(m.change) > 0.0 else "down"})

static func reasons(p: PanelBase, list: Array) -> void:
	for y in list:
		if absf(float(y.value)) >= 0.0005:
			p.add(Cards.attach(_reason(y), "stock.reason"))

static func _reason(y: Dictionary) -> Control:
	return Kit.row([Kit.wide(Kit.para(Poster.capital(RichCard.plain(str(y.text))), 15)), Kit.fixed(Pull.of(float(y.value), 0.1), 150), Kit.fixed(_move(y.value, "stock.reason"), 62)], 12)

static func marks(p: PanelBase, list: Array) -> void:
	for m in list.slice(0, 8):
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.text(I18n.date(int(m.date)), 16, Look.TEXT, Look.ui_bold)), Kit.fixed(_move(m.change, "stock.reason"), 66)]))
		for y in m.why:
			c.add_child(Cards.attach(_reason(y), "stock.reason"))
		p.add(Kit.card(c))

static func table(p: PanelBase, list: Array, abroad := false, by := 1, down := true) -> Control:
	var worth := "share.value" if abroad else "firm.value"
	var rows: Array = []
	for f in list:
		var id := str(f.id)
		var words := MarketPage.named(p._firm_link(f), str(f.sector_name) + (", " + str(f.country_name) if abroad else ""), "stock.sector")
		rows.append({"cells": [words, MarketPage.figure(I18n.money(f.value_usd, "USD") if abroad else p._cash(f.value), worth, id), _move(f.month, "share.change", id), _move(f.year, "share.year", id), MarketPage.figure(I18n.num(f.pe, 1), "share.pe", id) if f.pe != null else MarketPage.none(), MarketPage.figure(I18n.percent(f["yield"]), "share.yield", id), MarketPage.figure(str(f.rating), "share.rating", id)],
			"by": [str(f.name), float(f.value_usd if abroad else f.value), _or(f.month), _or(f.year), _or(f.pe), float(f["yield"]), str(f.rating)]})
	return Ledger.of([{"name": Kit.t("eco.firm")}, {"name": Kit.t("eco.value"), "wide": 90.0, "figure": true, "topic": worth}, {"name": Kit.t("ui.exchange.month"), "wide": 55.0, "figure": true, "topic": "share.change"}, {"name": _year(), "wide": 55.0, "figure": true, "topic": "share.year"}, {"name": Kit.t("ui.exchange.pe"), "wide": 50.0, "figure": true, "topic": "share.pe"}, {"name": Kit.t("ui.exchange.yield"), "wide": 72.0, "figure": true, "topic": "share.yield"}, {"name": Kit.t("ui.exchange.rating"), "wide": 48.0, "figure": true, "topic": "share.rating"}], rows, by, down)

static func _or(v: Variant) -> float:
	return -INF if v == null else float(v)

static func companies(p: PanelBase) -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("ui.exchange.search")
	find.text = str(p.args.get("search", ""))
	find.text_submitted.connect(func(s: String) -> void:
		p.args.search = s
		p.args.erase("offset")
		p.reload())
	var world := bool(p.args.get("world", false))
	p.add(Kit.row([Kit.wide(find), p._pick(p.SECTORS, "ui.exchange.sector.", "sector", "stock.sector"), p._pick(p.SORTS, "ui.exchange.sort.", "sort", "share.price")], 10))
	var wide := CheckButton.new()
	wide.text = Kit.t("ui.exchange.whole_world")
	wide.button_pressed = world
	wide.toggled.connect(func(on: bool) -> void:
		p.args.world = on
		p.args.erase("offset")
		p.reload())
	wide.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	p.add(Cards.skip(wide))
	var q: Dictionary = p._place()
	q.merge({"limit": 40, "offset": int(p.args.get("offset", 0)), "world": world, "sort": p.args.get("sort", "value"), "sector": p.args.get("sector", ""), "search": p.args.get("search", "")})
	var x: Variant = await p.get_data("market.screen", q)
	if x == null:
		return
	p._money = x.money
	if x.firms.is_empty():
		p.add(Poster.note(Kit.t("ui.exchange.nothing")))
		return
	var order: int = {"value": 1, "month": 2, "fall": 2, "year": 3, "pe": 4, "yield": 5, "rating": 6}.get(str(p.args.get("sort", "value")), 1)
	p.add(table(p, x.firms, world, order, not p.args.get("sort", "value") in ["fall", "pe", "rating"]))
	var at := int(p.args.get("offset", 0))
	var nav := Kit.row([Kit.text("%d–%d / %d" % [at + 1, at + x.firms.size(), int(x.total)], 14, Look.TEXT_DIM), Kit.fill()], 8)
	for s: Array in [[-40, "back"], [40, "onward"]]:
		var b := Poster.square(s[1], func() -> void:
			p.args.offset = maxi(at + s[0], 0)
			p.reload())
		b.disabled = at + s[0] < 0 or at + s[0] >= int(x.total)
		nav.add_child(b)
	p.add(Cards.skip(nav))

static func _accounts(id: String) -> Control:
	return Cards.attach(Kit.button(Kit.t("ui.exchange.accounts"), func() -> void: Game.open_panel.emit("economy", {"tab": "firms", "firm": id})), "firm.profit", id)

static func company(p: PanelBase) -> void:
	var id := str(p.args.firm)
	var x: Variant = await p.get_data("market.company", {"firm": id})
	if x == null:
		return
	p._money = x.money
	MarketPage.back(p, str(x.name))
	if not x.listed:
		p.add(Kit.para(Kit.t("ui.exchange.unlisted"), 17))
		p.offer([Panels.act("market.float", {"firm": id}), _accounts(id)])
		return
	var ink := Book.ink("economy")
	var code := str(p._money.code)
	p.add(Cards.attach(Kit.dim("%s · %s%s" % [x.industry_name, Kit.t("ui.exchange.city", {"city": x.city}), " · " + Kit.t("ui.exchange.golden") if x.golden else ""], 15), "share.golden"))
	p.add(Cards.attach(Poster.lead(p._price(x.price), Kit.t("shell.share.lead", {"code": code, "n": Kit.known(x.month, _rise)})), "share.price", id))
	if x.history.size() > 1:
		p.add(Cards.attach(Lines.of([{"values": x.history.map(func(v: float) -> float: return v * float(p._money.per_unit)), "tone": ink, "main": true}], Game.date() - x.history.size() + 1, func(v: float) -> String: return I18n.num(v, 2 if v < 100.0 else 0), false, Lines.TALL, _signs(x.marks)), "share.price", id))
	p.add(Poster.facts([
		_fact(p._price(x.fair) + " " + code, "ui.exchange.fair", "share.fair", id), _fact(p._cash(x.value), "eco.value", "firm.value", id), _fact(str(x.rating), "ui.exchange.rating", "share.rating", id),
		_fact(I18n.num(x.pe, 1) if x.pe != null else "–", "ui.exchange.pe", "share.pe", id), _fact(I18n.percent(x["yield"]), "ui.exchange.yield", "share.yield", id), _fact(p._cash(x.dividend_year), "ui.exchange.dividend", "share.dividend", id),
		_fact(p._cash(x.profit), "eco.profit", "firm.profit", id), _fact(p._cash(x.debt), "ui.exchange.debt", "firm.debt", id), _fact(Kit.known(x.volume, p._cash), "ui.exchange.volume", "share.volume", id),
	], 3))
	p.offer([Panels.act("people.trade_shares", {"firm": id}, Kit.t("ui.exchange.buy_own")), Panels.act("market.order", {"firm": id}, Kit.t("ui.exchange.buy_state")), Panels.act("market.golden_share", {"firm": id, "on": not x.golden}), _accounts(id)])
	p.section(Kit.t("ui.exchange.register"), "share.holder")
	for r in x.register:
		var who: Control = Kit.entity(str(r.id), r.name) if r.id != null else Kit.term(Poster.capital(str(r.name)), "share.holder")
		p.add(Cards.attach(Kit.row([MarketPage.cut(who), Cards.attach(Kit.fixed(ScaleBar.of([[float(r.share), ink if r.kind == "block" else Look.TEXT]], 1.0, [], 12.0), 200), "share.holder", id), Kit.fixed(MarketPage.figure(I18n.percent(r.share, 1), "share.holder", id), 62)], 12), "share.holder", id))
	p.section(Kit.t("ui.exchange.book"), "share.depth")
	p.add(Poster.note(Kit.t("ui.exchange.book.about")))
	var most: float = x.depth.reduce(func(n: float, d: Dictionary) -> float: return maxf(n, maxf(float(d.buy), float(d.sell))), 1e-9)
	for d in x.depth:
		var amount := maxf(float(d.buy), float(d.sell))
		p.add(Cards.attach(Kit.row([Kit.fixed(Kit.text(p._price(d.price), 15), 84), Kit.fixed(Kit.text(Kit.signed(d.step) + "%", 14, Look.TEXT_DIM), 56), Kit.wide(ScaleBar.of([[amount, Look.fill(Look.GREEN if d.buy > 0 else Look.RED)]], most, [], 12.0)), Kit.fixed(Kit.number(p._cash(amount)), 110)], 12), "share.depth/%d" % roundi(d.step * 100.0), id))
	p.section(Kit.t("ui.exchange.marks"), "stock.reason")
	if x.marks.is_empty():
		p.add(Poster.note(Kit.t("ui.exchange.marks.none")))
	marks(p, x.marks)

static func world(p: PanelBase) -> void:
	var x: Variant = await p.get_data("market.world")
	if x == null:
		return
	var ink := Book.ink("economy")
	p.add(Poster.lead(I18n.num(x.index, 0), Kit.t("shell.bourses.lead"), Trend.way("exchange/exchanges", 0.05), 0, "stock.world"))
	if x.history.size() > 1:
		p.add(Cards.attach(Lines.of([{"values": x.history, "tone": ink, "main": true}], Game.date() - x.history.size() + 1, func(v: float) -> String: return I18n.num(v, 0), false), "stock.world"))
	p.add(Poster.facts([Poster.fact(I18n.money(x.value_usd, "USD"), Poster.capital(Kit.t("eco.value")), "stock.world_value"), Poster.fact(I18n.percent(x.fear, 0), Kit.t("shell.bourses.fear", {"n": I18n.percent(x.usual_fear, 0)}), "stock.fear")], 2))
	var rows: Array = []
	for e in x.exchanges:
		var id := str(e.id)
		var n := int(id.get_slice(":", 1))
		var b := Kit.link(str(e.name), func() -> void:
			p.args = {"country": n}
			p.tab = "floor"
			p.reload(), 15)
		Cards.attach(b, id)
		var words := MarketPage.named(b, str(e.city), id)
		rows.append({"cells": [words, MarketPage.figure(I18n.money(e.value_usd, "USD"), "stock.value_usd", id), MarketPage.figure(I18n.percent(e.value_gdp, 0), "stock.size", id), _move(e.month, "stock.change", id), _move(e.year, "stock.year", id), MarketPage.figure(I18n.num(e.pe, 1), "stock.pe", id), MarketPage.figure(I18n.percent(e.swing, 0), "stock.swing", id) if e.swing != null else MarketPage.none()],
			"by": [str(e.name), float(e.value_usd), float(e.value_gdp), _or(e.month), _or(e.year), float(e.pe), _or(e.swing)], "mine": n == Game.me()})
	p.add(Ledger.of([{"name": Kit.t("ui.exchange.exchange")}, {"name": Kit.t("eco.value"), "wide": 108.0, "figure": true, "topic": "stock.value_usd"}, {"name": Kit.t("ui.exchange.size"), "wide": 62.0, "figure": true, "topic": "stock.size"}, {"name": Kit.t("ui.exchange.month"), "wide": 60.0, "figure": true, "topic": "stock.change"}, {"name": _year(), "wide": 60.0, "figure": true, "topic": "stock.year"}, {"name": Kit.t("ui.exchange.pe"), "wide": 54.0, "figure": true, "topic": "stock.pe"}, {"name": Kit.t("ui.exchange.swing"), "wide": 62.0, "figure": true, "topic": "stock.swing"}], rows, 1))

static func state(p: PanelBase) -> void:
	var x: Variant = await p.get_data("market.exchange")
	if x == null:
		return
	p._money = x.money
	if not x.has("index"):
		p.add(Kit.para(Kit.t("ui.exchange.none"), 17))
		return
	var r: Dictionary = x.rules
	p.add(Poster.lead(p._cash(x.sovereign), Kit.t("shell.bourse.state"), 0, 0, "stock.portfolio") if x.sovereign > 0.0 else Cards.attach(Kit.para(Kit.t("shell.bourse.none"), 18, Look.TEXT, Look.ui_medium), "stock.portfolio"))
	if int(r.support.left) > 0:
		p.add(Cards.attach(Kit.para(Kit.t("ui.exchange.support_on" if r.support.monthly > 0 else "ui.exchange.support_off", {"sum": p._cash(absf(r.support.monthly)), "n": int(r.support.left)}), 15), "stock.portfolio"))
	for s in r.sales:
		p.add(Kit.entity(str(s.firm), str(s.name)))
		p.add(Cards.attach(Kit.dim(Kit.t("ui.exchange.sale", {"left": I18n.percent(s.left, 0), "sum": p._cash(s.got)}), 15), "stock.portfolio"))
	p.section(Kit.t("ui.exchange.rules"), "stock.rules")
	for k: Array in [["shorts", Kit.t("ui.exchange.allowed" if r.shorts else "ui.exchange.banned")], ["insiders", I18n.percent(r.insiders, 0) if r.insiders > 0 else Kit.t("ui.exchange.allowed")], ["levy", I18n.percent(r.levy, 2)], ["gains", I18n.percent(r.gains, 0)], ["foreign_limit", I18n.percent(r.foreign, 0)]]:
		p.add(Kit.row([Kit.wide(Kit.term(Kit.t("ui.exchange.rule." + str(k[0])), "stock.rules", 16)), Kit.fixed(MarketPage.figure(str(k[1]), "stock.rules"), 130)]))
	p.offer([Panels.act("market.short_ban"), Panels.act("market.close", {} if x.open else {"months": 0}), Panels.act("market.support")])
	p.section(Kit.t("ui.exchange.orders"), "stock.order")
	var o: Variant = await p.get_data("market.orders")
	if o == null:
		return
	if o.orders.is_empty():
		p.add(Poster.note(Kit.t("ui.exchange.orders.none")))
	for k in o.orders:
		p._money = k.money
		var line := Kit.row([MarketPage.cut(p._firm_link({"id": k.firm, "name": k.name})), Kit.term(Kit.t("ui.exchange.buys" if k.buy else "ui.exchange.sells"), "stock.order", 14, Look.GREEN if k.buy else Look.RED), Kit.fixed(MarketPage.figure("%s / %s" % [I18n.percent(k.done, 2), I18n.percent(k.share, 2)], "stock.order"), 120), Kit.fixed(MarketPage.figure(p._price(k.limit), "stock.order"), 80)], 10)
		p.add(p.pick(line, "order:%d" % int(k.id), str(k.name), [Panels.act("market.cancel", {"order": int(k.id)}, Kit.t("ui.exchange.cancel"))] if str(k.who).begins_with("country:") and Game.can_act() else []))
	p._money = x.money
	var f: Variant = await p.get_data("economy.firms", {"ownership": "state", "sort": "profit", "limit": 40})
	if f == null:
		return
	var own: Array = f.firms.filter(func(y: Dictionary) -> bool: return y.sector != "public").slice(0, 12)
	if own.is_empty():
		return
	p.section(Kit.t("ui.exchange.privatise"), "action.market.float")
	for y in own:
		var id := IndustryPage._firm_id(y)
		p.add(p.pick(Kit.row([MarketPage.cut(p._firm_link({"id": id, "name": y.name})), Kit.fixed(MarketPage.figure(p._cash(y.profit), "firm.profit", id, Look.RED if y.profit < 0.0 else Look.TEXT), 110)], 10), id, str(y.name), [Panels.act("market.float", {"firm": id}, Kit.t("ui.exchange.sell_shares"))] if Game.can_act() else []))
