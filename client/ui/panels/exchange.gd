extends PanelBase

const SORTS := ["value", "month", "fall", "year", "pe", "yield", "volume", "foreign", "rating"]
const SECTORS := ["", "service", "high", "heavy", "light", "utility", "mining", "agri", "military"]
var _money := {"per_unit": 1.0, "code": "USD"}

func title() -> String:
	return Kit.t("panel.exchange")

func tabs() -> Array:
	return ["floor", "companies", "exchanges", "state_shares"]

func fill(t: String) -> void:
	match t:
		"floor": await _market()
		"companies":
			if args.has("firm"):
				await _company()
			else:
				await _companies()
		"exchanges": await _world()
		"state_shares": await _state()

func _cash(x: float) -> String:
	return I18n.money(x * float(_money.per_unit), _money.code)

func _price(x: float) -> String:
	return I18n.num(x * float(_money.per_unit), 2)

func _cell(s: String, topic: String, color := Look.TEXT, subject := "") -> Label:
	return Kit.number(s, color, 16, topic, subject)

func _move(x: Variant, topic: String, subject := "") -> Label:
	var l := _cell(Kit.known(x, _rise, true), topic, _heat(x, 6.0), subject)
	if x == null:
		l.tooltip_text = Kit.t("ui.first_month")
	return l

func _rise(x: float) -> String:
	return Kit.signed(x) + "%"

func _whole(x: float) -> String:
	return I18n.percent(x, 0)

func _heat(x: Variant, k: float) -> Color:
	return Look.TEXT_DIM if x == null else Look.score(clampf(x * k, -1.0, 1.0))

func _firm_link(f: Dictionary) -> Button:
	var id := str(f.id)
	var b := Kit.link(f.name, func() -> void:
		args = {"firm": id}
		tab = "companies"
		reload())
	Cards.attach(b, id)
	return b

func _place() -> Dictionary:
	return {"country": args.country} if args.has("country") else {}

func _why(list: Array) -> void:
	for x in list:
		if absf(float(x.value)) < 0.0005:
			continue
		var l := RichCard.create(str(x.text), 15)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		add(Kit.told([l, Kit.signed_bar(float(x.value) * 5.0), Kit.fixed(_move(x.value, "stock.reason"), 62)], "stock.reason"))

func _mark(m: Dictionary) -> void:
	var c := Kit.col(3)
	c.add_child(Kit.row([Kit.wide(Kit.text(I18n.date(int(m.date)), 15, Look.TEXT_DIM)), _move(m.change, "stock.reason")]))
	for x in m.why:
		var l := RichCard.create(str(x.text), 14)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		c.add_child(Kit.row([l, Kit.fixed(_move(x.value, "stock.reason"), 62)]))
	add(Kit.card(c))

func _table(list: Array, abroad := false) -> void:
	var rows := []
	var worth := "share.value" if abroad else "firm.value"
	for f in list:
		var id := str(f.id)
		rows.append([_firm_link(f), Kit.term(str(f.sector_name), "stock.sector", 14, Look.TEXT_DIM), _cell(I18n.money(f.value_usd, "USD") if abroad else _cash(f.value), worth, Look.TEXT, id), _move(f.month, "share.change", id), _move(f.year, "share.year", id),
			_cell(I18n.num(f.pe, 1) if f.pe != null else "–", "share.pe", Look.TEXT, id), _cell(I18n.percent(f["yield"]), "share.yield", Look.TEXT, id), _cell(str(f.rating), "share.rating", Look.TEXT, id)])
	add(Kit.table([Kit.t("eco.firm"), "", Kit.t("eco.value"), Kit.t("ui.exchange.month"), Kit.t("ui.exchange.year"), Kit.t("ui.exchange.pe"), Kit.t("ui.exchange.yield"), Kit.t("ui.exchange.rating")], rows, [], ["", "stock.sector", worth, "share.change", "share.year", "share.pe", "share.yield", "share.rating"]))

func _market() -> void:
	var x: Variant = await get_data("market.exchange", _place())
	if x == null:
		return
	_money = x.money
	if not x.has("index"):
		add(Kit.para(Kit.t("ui.exchange.none"), 16))
		return
	add(Kit.text(Kit.t("ui.exchange.city", {"city": x.city}), 24, Look.TEXT, Look.serif_bold))
	if not x.open:
		add(Cards.attach(Kit.para(Kit.t("ui.exchange.closed", {"n": int(x.closed)}), 16, Look.RED), "stock.rules"))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.index"), I18n.num(x.index, 0), Look.TEXT, "", "stock_index"), Kit.stat(Kit.t("ui.exchange.month"), Kit.known(x.month, _rise), _heat(x.month, 6.0), "", "stock.change"),
		Kit.stat(Kit.t("ui.exchange.year"), Kit.known(x.year, _rise), _heat(x.year, 3.0), "", "stock.year"), Kit.stat(Kit.t("ui.exchange.fall"), Kit.signed(x.from_peak) + "%", Look.score(clampf(x.from_peak * 3, -1, 0)), "", "stock.fall"),
		Kit.stat(Kit.t("eco.value"), _cash(x.value), Look.TEXT, "", "stock_value"), Kit.stat(Kit.t("ui.exchange.size"), I18n.percent(x.value_gdp, 0), Look.TEXT, "", "stock.size"),
	], 26))
	if x.history.size() > 1:
		var c := PriceChart.new()
		c.custom_minimum_size.y = 190
		add(Cards.attach(c, "stock_index"))
		c.show_series({Kit.t("eco.index"): x.history}, Game.date() - x.history.size())
		c.mark(x.marks)
	add(Kit.flow([
		Kit.stat(Kit.t("ui.exchange.pe"), I18n.num(x.pe, 1), Look.TEXT, "", "stock.pe"), Kit.stat(Kit.t("ui.exchange.yield"), I18n.percent(x["yield"]), Look.TEXT, "", "stock.yield"), Kit.stat(Kit.t("ui.exchange.swing"), Kit.known(x.swing, _whole, true), Look.TEXT, "", "stock.swing"),
		Kit.stat(Kit.t("ui.exchange.turnover"), Kit.known(x.turnover, _whole), Look.TEXT, "", "stock.turnover"), Kit.stat(Kit.t("ui.exchange.foreign"), I18n.percent(x.foreign, 0), Look.TEXT, "", "stock.foreign"), Kit.stat(Kit.t("ui.exchange.margin"), _cash(x.margin), Look.TEXT, "", "stock.margin"),
	], 26))
	section(Kit.t("ui.exchange.why"), "stock.reason")
	if x.why.is_empty():
		add(Kit.dim(Kit.t("ui.exchange.why.none" if x.month != null else "ui.first_month"), 15))
	_why(x.why)
	section(Kit.t("ui.exchange.mood"))
	var mood: Dictionary = x.mood
	add(Kit.flow([
		Kit.stat(Kit.t("ui.exchange.outlook"), Kit.signed(exp(mood.outlook) - 1.0) + "%", Look.score(clampf(mood.outlook * 3, -1, 1)), "", "stock.outlook"), Kit.stat(Kit.t("ui.exchange.premium"), I18n.percent(mood.risk_premium), Look.TEXT, "", "stock.premium"),
		Kit.stat(Kit.t("ui.exchange.usual_premium"), I18n.percent(mood.usual_premium), Look.TEXT, "", "stock.usual_premium"), Kit.stat(Kit.t("ui.exchange.real_yield"), I18n.percent(mood.real_yield), Look.TEXT, "", "stock.real_yield"), Kit.stat(Kit.t("ui.exchange.followers"), I18n.percent(mood.trend_followers, 0), Look.TEXT, "", "stock.followers"),
	], 26))
	section(Kit.t("ui.exchange.sectors"), "stock.sector")
	for s in x.sectors:
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(s.name, 15)), Kit.bar(s.share, Look.BLUE, 9, 180), Kit.fixed(Kit.number(I18n.percent(s.share, 0)), 50), Kit.fixed(_move(s.month, "stock.sector"), 70)]), "stock.sector"))
	for side in ["up", "down"]:
		section(Kit.t("ui.exchange." + side), "share.change")
		if x.month == null:
			add(Kit.dim(Kit.t("ui.first_month"), 15))
		else:
			_table(x[side])
	section(Kit.t("ui.exchange.holders"), "stock.holder")
	for h in x.holders:
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(h.name, 15)), Kit.bar(h.share, Look.AMBER, 9, 200), Kit.fixed(Kit.number(I18n.percent(h.share, 1)), 60)]), "stock.holder/" + str(h.id)))
	section(Kit.t("ui.exchange.top"), "firm.value")
	_table(x.top.slice(0, 12))
	if not x.marks.is_empty():
		section(Kit.t("ui.exchange.marks"), "stock.reason")
		for m in x.marks.slice(0, 8):
			_mark(m)

func _pick(options: Array, prefix: String, key: String, topic: String) -> OptionButton:
	var o := OptionButton.new()
	for x in options:
		o.add_item(Kit.t(prefix + (x if x != "" else "all")))
	o.select(maxi(options.find(str(args.get(key, options[0]))), 0))
	o.item_selected.connect(func(i: int) -> void:
		args[key] = options[i]
		args.erase("offset")
		reload())
	return Cards.attach(o, topic)

func _companies() -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("ui.exchange.search")
	find.text = str(args.get("search", ""))
	find.custom_minimum_size.x = 170
	find.text_submitted.connect(func(s: String) -> void:
		args.search = s
		args.erase("offset")
		reload())
	var wide := CheckButton.new()
	wide.text = Kit.t("ui.exchange.whole_world")
	wide.button_pressed = bool(args.get("world", false))
	wide.toggled.connect(func(on: bool) -> void:
		args.world = on
		args.erase("offset")
		reload())
	add(Kit.flow([find, _pick(SECTORS, "ui.exchange.sector.", "sector", "stock.sector"), _pick(SORTS, "ui.exchange.sort.", "sort", "share.price"), Cards.skip(wide)], 8))
	var q := _place()
	q.merge({"limit": 40, "offset": int(args.get("offset", 0)), "world": args.get("world", false), "sort": args.get("sort", "value"), "sector": args.get("sector", ""), "search": args.get("search", "")})
	var x: Variant = await get_data("market.screen", q)
	if x == null:
		return
	_money = x.money
	if x.firms.is_empty():
		add(Kit.dim(Kit.t("ui.exchange.nothing"), 15))
		return
	_table(x.firms, bool(args.get("world", false)))
	var at := int(args.get("offset", 0))
	var nav := Kit.row([Kit.text("%d–%d / %d" % [at + 1, at + x.firms.size(), int(x.total)], 14, Look.TEXT_DIM), Kit.fill()])
	for d in [-40, 40]:
		if at + d >= 0 and at + d < int(x.total):
			nav.add_child(Kit.button("←" if d < 0 else "→", func() -> void:
				args.offset = at + d
				reload()))
	add(Cards.skip(nav))

func _company() -> void:
	add(Cards.skip(Kit.link("← " + Kit.t("ui.back"), func() -> void:
		args.erase("firm")
		reload())))
	var id := str(args.firm)
	var x: Variant = await get_data("market.company", {"firm": id})
	if x == null:
		return
	_money = x.money
	add(Cards.attach(Kit.text(x.name, 26, Look.TEXT, Look.serif_bold), id))
	if not x.listed:
		add(Kit.para(Kit.t("ui.exchange.unlisted"), 16))
		add(Kit.flow([Panels.act("market.float", {"firm": id}), Cards.attach(Kit.button(Kit.t("ui.exchange.accounts"), func() -> void: Game.open_panel.emit("economy", {"tab": "firms", "firm": id})), "firm.profit", id)], 6))
		return
	add(Cards.attach(Kit.dim("%s · %s%s" % [x.industry_name, Kit.t("ui.exchange.city", {"city": x.city}), " · " + Kit.t("ui.exchange.golden") if x.golden else ""], 15), "share.golden"))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.exchange.price"), _price(x.price) + " " + str(_money.code), Look.TEXT, "", "share.price", id), Kit.stat(Kit.t("ui.exchange.month"), Kit.known(x.month, _rise), _heat(x.month, 6.0), "", "share.change", id),
		Kit.stat(Kit.t("ui.exchange.fair"), _price(x.fair) + " " + str(_money.code), Look.TEXT, "", "share.fair", id), Kit.stat(Kit.t("eco.value"), _cash(x.value), Look.TEXT, "", "firm.value", id), Kit.stat(Kit.t("ui.exchange.rating"), str(x.rating), Look.TEXT, "", "share.rating", id),
	], 26))
	if x.history.size() > 1:
		var c := PriceChart.new()
		c.custom_minimum_size.y = 200
		add(Cards.attach(c, "share.price", id))
		c.show_series({Kit.t("ui.exchange.price"): x.history.map(func(v: float) -> float: return v * float(_money.per_unit))}, Game.date() - x.history.size())
		c.mark(x.marks)
	add(Kit.flow([
		Kit.stat(Kit.t("ui.exchange.pe"), I18n.num(x.pe, 1) if x.pe != null else "–", Look.TEXT, "", "share.pe", id), Kit.stat(Kit.t("ui.exchange.yield"), I18n.percent(x["yield"]), Look.TEXT, "", "share.yield", id), Kit.stat(Kit.t("ui.exchange.dividend"), _cash(x.dividend_year), Look.TEXT, "", "share.dividend", id),
		Kit.stat(Kit.t("eco.profit"), _cash(x.profit), Look.score(signf(x.profit) * 0.6), "", "firm.profit", id), Kit.stat(Kit.t("ui.exchange.debt"), _cash(x.debt), Look.TEXT, "", "firm.debt", id), Kit.stat(Kit.t("ui.exchange.volume"), Kit.known(x.volume, _cash), Look.TEXT, "", "share.volume", id),
	], 26))
	var acts: Array = [Panels.act("people.trade_shares", {"firm": id}, Kit.t("ui.exchange.buy_own")), Panels.act("market.order", {"firm": id}, Kit.t("ui.exchange.buy_state")), Panels.act("market.golden_share", {"firm": id, "on": not x.golden}), Cards.attach(Kit.button(Kit.t("ui.exchange.accounts"), func() -> void: Game.open_panel.emit("economy", {"tab": "firms", "firm": id})), "firm.profit", id)]
	add(Kit.flow(acts, 6))
	section(Kit.t("ui.exchange.marks"), "stock.reason")
	if x.marks.is_empty():
		add(Kit.dim(Kit.t("ui.exchange.marks.none"), 15))
	for m in x.marks.slice(0, 8):
		_mark(m)
	section(Kit.t("ui.exchange.register"), "share.holder")
	for r in x.register:
		var who: Control = Kit.entity(str(r.id), r.name) if r.id != null else Kit.term(r.name, "share.holder")
		add(Cards.attach(Kit.row([Kit.wide(who), Kit.bar(r.share, Look.AMBER if r.kind == "block" else Look.BLUE, 9, 170), Kit.fixed(_cell(I18n.percent(r.share, 1), "share.holder", Look.TEXT, id), 62)]), "share.holder", id))
	section(Kit.t("ui.exchange.book"), "share.depth")
	add(Kit.dim(Kit.t("ui.exchange.book.about"), 14))
	var most := 1e-9
	for d in x.depth:
		most = maxf(most, maxf(d.buy, d.sell))
	for d in x.depth:
		add(Cards.attach(Kit.row([Kit.fixed(Kit.text(_price(d.price), 15), 90), Kit.fixed(Kit.text(Kit.signed(d.step) + "%", 14, Look.TEXT_DIM), 60), Kit.wide(Kit.bar(maxf(d.buy, d.sell) / most, Look.GREEN if d.buy > 0 else Look.RED, 9, 240)), Kit.fixed(Kit.number(_cash(maxf(d.buy, d.sell))), 110)]), "share.depth/%d" % roundi(d.step * 100.0), id))

func _world() -> void:
	var x: Variant = await get_data("market.world")
	if x == null:
		return
	add(Kit.flow([Kit.stat(Kit.t("ui.exchange.world_index"), I18n.num(x.index, 0), Look.TEXT, "", "stock.world"), Kit.stat(Kit.t("eco.value"), I18n.money(x.value_usd, "USD"), Look.TEXT, "", "stock.world_value"), Kit.stat(Kit.t("ui.exchange.fear"), I18n.percent(x.fear, 0), Look.score(clampf(1.0 - x.fear / maxf(x.usual_fear, 0.01), -1, 1)), "", "stock.fear")], 26))
	if x.history.size() > 1:
		var c := PriceChart.new()
		add(Cards.attach(c, "stock.world"))
		c.show_series({Kit.t("ui.exchange.world_index"): x.history}, Game.date() - x.history.size())
	var rows := []
	for e in x.exchanges:
		var n := int(str(e.id).get_slice(":", 1))
		var b := Kit.link("%s · %s" % [e.name, e.city], func() -> void:
			args = {"country": n}
			tab = "floor"
			reload())
		Cards.attach(b, str(e.id))
		rows.append([b, _cell(I18n.money(e.value_usd, "USD"), "stock.value_usd", Look.TEXT, str(e.id)), _cell(I18n.percent(e.value_gdp, 0), "stock.size", Look.TEXT, str(e.id)), _move(e.month, "stock.change", str(e.id)), _move(e.year, "stock.year", str(e.id)), _cell(I18n.num(e.pe, 1), "stock.pe", Look.TEXT, str(e.id)), _cell(Kit.known(e.swing, _whole, true), "stock.swing", Look.TEXT, str(e.id))])
	add(Kit.table([Kit.t("ui.exchange.exchange"), Kit.t("eco.value"), Kit.t("ui.exchange.size"), Kit.t("ui.exchange.month"), Kit.t("ui.exchange.year"), Kit.t("ui.exchange.pe"), Kit.t("ui.exchange.swing")], rows, [], ["", "stock.value_usd", "stock.size", "stock.change", "stock.year", "stock.pe", "stock.swing"]))

func _state() -> void:
	var x: Variant = await get_data("market.exchange")
	if x == null:
		return
	_money = x.money
	if not x.has("index"):
		add(Kit.para(Kit.t("ui.exchange.none"), 16))
		return
	var r: Dictionary = x.rules
	section(Kit.t("ui.exchange.rules"), "stock.rules")
	for k in [["shorts", Kit.t("ui.exchange.allowed" if r.shorts else "ui.exchange.banned")], ["insiders", I18n.percent(r.insiders, 0) if r.insiders > 0 else Kit.t("ui.exchange.allowed")], ["levy", I18n.percent(r.levy, 2)], ["gains", I18n.percent(r.gains, 0)], ["foreign_limit", I18n.percent(r.foreign, 0)]]:
		add(Kit.row([Kit.wide(Kit.term(Kit.t("ui.exchange.rule." + str(k[0])), "stock.rules", 16)), Kit.fixed(_cell(str(k[1]), "stock.rules"), 130)]))
	add(Kit.flow([Panels.act("market.short_ban"), Panels.act("market.close", {} if x.open else {"months": 0}), Panels.act("market.support")], 6))
	section(Kit.t("ui.exchange.portfolio"), "stock.portfolio")
	add(Kit.flow([Kit.stat(Kit.t("eco.value"), _cash(x.sovereign), Look.TEXT, "", "stock.portfolio")], 26))
	if int(r.support.left) > 0:
		add(Kit.dim(Kit.t("ui.exchange.support_on" if r.support.monthly > 0 else "ui.exchange.support_off", {"sum": _cash(absf(r.support.monthly)), "n": int(r.support.left)}), 15))
	for s in r.sales:
		add(Kit.dim(Kit.t("ui.exchange.sale", {"left": I18n.percent(s.left, 0), "sum": _cash(s.got)}), 15))
		add(Kit.entity(str(s.firm), str(s.name)))
	section(Kit.t("ui.exchange.orders"), "stock.order")
	var o: Variant = await get_data("market.orders")
	if o == null:
		return
	if o.orders.is_empty():
		add(Kit.dim(Kit.t("ui.exchange.orders.none"), 15))
	for k in o.orders:
		_money = k.money
		var line := Kit.row([Kit.wide(_firm_link({"id": k.firm, "name": k.name})), Kit.term(Kit.t("ui.exchange.buys" if k.buy else "ui.exchange.sells"), "stock.order", 14, Look.GREEN if k.buy else Look.RED), Kit.fixed(_cell("%s / %s" % [I18n.percent(k.done, 2), I18n.percent(k.share, 2)], "stock.order"), 120), Kit.fixed(_cell(_price(k.limit), "stock.order"), 90)])
		if str(k.who).begins_with("country:"):
			line.add_child(Panels.act("market.cancel", {"order": int(k.id)}, Kit.t("ui.exchange.cancel")))
		add(line)
	section(Kit.t("ui.exchange.privatise"), "action.market.float")
	var f: Variant = await get_data("economy.firms", {"ownership": "state", "sort": "profit", "limit": 40})
	if f == null:
		return
	for y in f.firms.filter(func(y: Dictionary) -> bool: return y.sector != "public").slice(0, 12):
		var id := str(y.id) if str(y.id).begins_with("firm:") else "firm:%s" % y.id
		add(Kit.row([Kit.wide(_firm_link({"id": id, "name": y.name})), Kit.fixed(_cell(I18n.money(y.profit * float(_money.per_unit), _money.code), "firm.profit", Look.score(signf(y.profit) * 0.6), id), 110), Panels.act("market.float", {"firm": id}, Kit.t("ui.exchange.sell_shares"))]))
