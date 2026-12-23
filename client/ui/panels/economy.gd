extends PanelBase

const GOOD_SORT := ["demand", "price", "shortage", "imports", "exports"]
const FIRM_SORT := ["revenue", "profit", "loss", "workers", "debt", "value"]
var _money := {"code": "USD", "per_unit": 1.0, "fx": 1.0}

func title() -> String:
	return Kit.t("panel.economy")

func tabs() -> Array:
	return ["overview", "market", "industry", "firms", "trade", "energy", "finance", "housing", "logistics", "shadow", "crypto"]

func fill(t: String) -> void:
	match t:
		"overview": await _overview()
		"market":
			if args.has("good"):
				await _good()
			else:
				await _market()
		"industry":
			if args.has("industry"):
				await _industry()
			else:
				await _industries()
		"firms":
			if args.has("firm"):
				await _firm()
			else:
				await _firms()
		"trade": await _trade()
		"energy": await _energy()
		"finance": await _finance()
		"logistics": await _logistics()
		"housing": await _housing()
		"shadow": await _shadow()
		"crypto": await _crypto()

func _cash(x: float) -> String:
	return I18n.money(x * float(_money.per_unit), _money.code)

func _home(x: float) -> String:
	var v := x * float(_money.per_unit)
	if absf(v) >= 1000.0:
		return I18n.money(v / 1000.0, _money.code)
	return I18n.num(v, 0 if absf(v) >= 10.0 else 1) + " " + Kit.t("unit.thousand") + " " + str(_money.code)

func _usd(x: float) -> String:
	return I18n.money(x, "USD")

func _take(x: Dictionary) -> void:
	if x.has("money"):
		_money = x.money

func _go(where: String, key: String, id: String, label: String) -> Button:
	return Kit.link(label, func() -> void:
		args = {key: id}
		tab = where
		reload())

func _back() -> void:
	add(Kit.link("← " + Kit.t("ui.back"), func() -> void:
		args = {}
		reload()))

func _good_link(g: Dictionary) -> Button:
	return _go("market", "good", g.id, g.name)

func _share_bars(list: Array, color := Look.BLUE, limit := 12) -> void:
	for x in list.slice(0, limit):
		add(Kit.row([Kit.wide(Kit.text(x.name, 15)), Kit.bar(x.share, color, 9, 200), Kit.fixed(Kit.number(I18n.percent(x.share, 1)), 56)]))

func _change(x: float, bad_up := true) -> Label:
	return Kit.number(Kit.signed(x) + "%", Look.score(-x * 5 if bad_up else x * 5))

func _picker(options: Array, now: String, prefix: String, key: String) -> OptionButton:
	var o := OptionButton.new()
	for x in options:
		o.add_item(Kit.t(prefix + x))
	o.select(maxi(options.find(now), 0))
	o.item_selected.connect(func(i: int) -> void:
		args[key] = options[i]
		reload())
	return o

func _overview() -> void:
	var x: Variant = await get_data("economy.overview")
	if x == null:
		return
	_take(x)
	add(Kit.flow([
		Kit.stat(Kit.t("metric.gdp"), _usd(x.gdp_usd)),
		Kit.stat(Kit.t("eco.per_person"), I18n.num(x.per_person_usd, 0) + " USD"),
		Kit.stat(Kit.t("metric.growth"), Kit.signed(x.growth) + "%", Look.score(x.growth * 20)),
		Kit.stat(Kit.t("metric.inflation"), I18n.percent(x.inflation), Look.score(-(x.inflation - 0.03) * 12)),
		Kit.stat(Kit.t("metric.unemployment"), I18n.percent(x.unemployment), Look.score(-(x.unemployment - x.natural_unemployment) * 15)),
		Kit.stat(Kit.t("eco.wage"), I18n.num(x.wage * float(_money.per_unit), 0) + " " + str(_money.code)),
		Kit.stat(Kit.t("eco.rate"), I18n.percent(x.policy_rate)),
		Kit.stat(Kit.t("eco.shadow"), I18n.percent(x.shadow_share, 0)),
		Kit.stat(Kit.t("eco.energy_security"), I18n.percent(x.energy_security, 0), Look.score(x.energy_security * 2 - 1)),
	], 26))
	if x.history.gdp_real.size() > 1:
		var c := LineChart.new()
		add(c)
		c.show_series({Kit.t("eco.gdp_real"): x.history.gdp_real}, Game.date() - x.history.gdp_real.size())
	if not x.shortages.is_empty():
		section(Kit.t("eco.shortages"))
		for s in x.shortages.slice(0, 8):
			add(Kit.row([Kit.wide(_good_link(s)), Kit.bar(s.missing, Look.RED, 9, 200), Kit.fixed(Kit.number(I18n.percent(s.missing, 0), Look.RED), 56)]))
	section(Kit.t("eco.sectors"))
	_share_bars(x.sectors)
	section(Kit.t("eco.uses"))
	var total := 0.0
	for u in x.uses:
		total += absf(u.value)
	for u in x.uses:
		add(Kit.row([Kit.wide(Kit.text(u.name, 15)), Kit.bar(absf(u.value) / maxf(total, 1e-9), Look.AMBER, 9, 200), Kit.fixed(Kit.number(_cash(u.value)), 110)]))
	section(Kit.t("eco.wages"))
	for w in x.wages:
		add(Kit.row([Kit.wide(Kit.text(w.name, 15)), Kit.signed_bar((w.value - 1.0) * 3.0, 200), Kit.fixed(Kit.number(Kit.signed(w.value - 1.0) + "%", Look.score((w.value - 1.0) * 6)), 60)]))
	section(Kit.t("eco.mood"))
	add(Kit.meter(Kit.t("eco.consumers"), clampf(x.consumer_confidence, 0, 1)))
	add(Kit.meter(Kit.t("eco.business"), clampf(x.business_confidence, 0, 1)))
	add(Kit.meter(Kit.t("eco.gini"), x.gini, Look.AMBER))

func _market() -> void:
	var cat := OptionButton.new()
	var sort := _picker(GOOD_SORT, args.get("sort", "demand"), "eco.sort.", "sort")
	var q := {"sort": args.get("sort", "demand")}
	if args.get("category", "") != "":
		q.category = args.category
	var x: Variant = await get_data("economy.market", q)
	if x == null:
		return
	_take(x)
	cat.add_item(Kit.t("eco.all"))
	for i in x.categories.size():
		cat.add_item(x.categories[i].name)
		if x.categories[i].id == args.get("category", ""):
			cat.select(i + 1)
	cat.item_selected.connect(func(i: int) -> void:
		args.category = "" if i == 0 else x.categories[i - 1].id
		reload())
	add(Kit.row([Kit.wide(cat), Kit.wide(sort)]))
	var rows: Array = []
	for g in x.goods:
		var note := Kit.t("eco.capped") if g.capped else (Kit.t("eco.black") if g.black_market > 0.05 else "")
		rows.append([_good_link(g), Kit.number(I18n.percent(g.price, 0), Look.score(-(g.price - 1.0) * 2)), _change(g.price_change),
			Kit.number(I18n.percent(g.shortage, 0) if g.shortage > 0.005 else "–", Look.RED if g.shortage > 0.05 else Look.TEXT_DIM), Kit.number(I18n.percent(g.import_share, 0)), Kit.number(_cash(g.demand)), Kit.text(note, 13, Look.AMBER)])
	add(Kit.table([Kit.t("eco.good"), Kit.t("eco.price"), Kit.t("eco.year"), Kit.t("eco.shortage"), Kit.t("eco.imported"), Kit.t("eco.demand"), ""], rows))

func _good() -> void:
	_back()
	var g: Variant = await get_data("economy.good", {"good": args.good})
	if g == null:
		return
	_take(g)
	add(Kit.text(g.name, 26, Look.TEXT, Look.serif_bold))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.price"), I18n.percent(g.price, 0), Look.score(-(g.price - 1.0) * 2), Kit.t("eco.price.about")),
		Kit.stat(Kit.t("eco.world_price"), I18n.percent(g.world_price, 0)),
		Kit.stat(Kit.t("eco.demand"), _cash(g.demand)), Kit.stat(Kit.t("eco.output"), _cash(g.output)),
		Kit.stat(Kit.t("eco.imports"), _cash(g.imports)), Kit.stat(Kit.t("eco.exports"), _cash(g.exports)),
		Kit.stat(Kit.t("eco.stock"), I18n.num(g.stock_weeks, 1) + " " + Kit.t("unit.weeks")), Kit.stat(Kit.t("eco.reserve"), I18n.num(g.reserve_weeks, 1) + " " + Kit.t("unit.weeks")),
	], 26))
	add(Kit.flow([Panels.act("economy.reserve", {"good": g.id}), Panels.act("nations.contract", {"good": g.id}) if not Game.action_def("nations.contract").is_empty() else Kit.gap(0),
		Kit.button(Kit.t("ui.on_map"), func() -> void: Game.show_layer("price", {"good": g.id}))], 6))
	section(Kit.t("eco.used_by"))
	var total := 0.0
	for u in g.use:
		total += u.value
	for u in g.use.slice(0, 10):
		add(Kit.row([Kit.wide(Kit.text(u.name, 15)), Kit.bar(u.value / maxf(total, 1e-9), Look.AMBER, 9, 200), Kit.fixed(Kit.number(_cash(u.value)), 110)]))
	for side in [["eco.suppliers", g.suppliers], ["eco.buyers", g.buyers]]:
		if side[1].is_empty():
			continue
		section(Kit.t(side[0]))
		for s in side[1].slice(0, 8):
			add(Kit.row([Kit.wide(_nation(s)), Kit.bar(s.share, Look.BLUE, 9, 160), Kit.fixed(Kit.number(_usd(s.usd)), 110), Kit.fixed(Kit.number(Kit.signed(s.relation / 100.0), Kit.opinion_color(s.relation / 100.0)), 60)]))
	if not g.firms.is_empty():
		section(Kit.t("tab.firms"))
		_firm_table(g.firms)

func _nation(x: Dictionary) -> Control:
	var id: Variant = x.get("id")
	var c := int(str(id).get_slice(":", 1)) if str(id).begins_with("country:") else (int(id) if id is float or id is int else _by_iso(str(id)))
	return Panels.country(c) if c >= 0 else Kit.text(str(x.get("name", "")))

func _by_iso(iso: String) -> int:
	for i in Game.defs.countries.size():
		if Game.defs.countries[i].iso3 == iso:
			return i
	return -1

func _industries() -> void:
	var x: Variant = await get_data("economy.industries")
	if x == null:
		return
	_take(x)
	add(Kit.dim(Kit.t("eco.industries.about")))
	var rows: Array = []
	for i in x.industries:
		if i.output <= 0:
			continue
		rows.append([_go("industry", "industry", i.id, i.name), Kit.number(_cash(i.output)), _change(i.output_change, false), Kit.number(I18n.percent(i.margin, 0), Look.score(i.margin * 5)),
			Kit.number(I18n.percent(i.load, 0)), Kit.number(I18n.percent(i.supplied, 0), Look.score((i.supplied - 0.9) * 8)), Kit.number(I18n.num(i.workers, 0))])
	add(Kit.table([Kit.t("eco.industry"), Kit.t("eco.output"), Kit.t("eco.year"), Kit.t("eco.margin"), Kit.t("eco.load"), Kit.t("eco.supplied"), Kit.t("eco.workers")], rows))

func _industry() -> void:
	_back()
	var i: Variant = await get_data("economy.industry", {"industry": args.industry})
	if i == null:
		return
	_take(i)
	add(Kit.text(i.name, 26, Look.TEXT, Look.serif_bold))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.output"), _cash(i.output)), Kit.stat(Kit.t("eco.profit"), _cash(i.profit), Look.score(signf(i.profit) * 0.6)), Kit.stat(Kit.t("eco.margin"), I18n.percent(i.margin), Look.score(i.margin * 5)),
		Kit.stat(Kit.t("eco.load"), I18n.percent(i.load, 0)), Kit.stat(Kit.t("eco.workers"), I18n.num(i.workers, 0) + " " + Kit.t("unit.thousand")), Kit.stat(Kit.t("eco.concentration"), I18n.percent(i.concentration, 0)),
	], 26))
	section(Kit.t("eco.inputs"))
	for p in i.inputs.slice(0, 12):
		add(Kit.row([Kit.wide(_good_link(p)), Kit.bar(p.share, Look.AMBER, 9, 160), Kit.fixed(Kit.number(I18n.percent(p.share, 0)), 50), Kit.fixed(_change(p.price_change), 70), Kit.fixed(Kit.number(I18n.percent(p.shortage, 0) if p.shortage > 0.005 else "–", Look.RED), 50)]))
	section(Kit.t("eco.where"))
	for r in i.regions.slice(0, 10):
		add(Kit.row([Kit.wide(Kit.entity("region:%s" % str(r.id).trim_prefix("region:"), r.name)), Kit.fixed(Kit.number(_cash(r.output)), 110), Kit.fixed(Kit.number(I18n.num(r.workers, 1) + " " + Kit.t("unit.thousand")), 90)]))
	section(Kit.t("tab.firms"))
	_firm_table(i.firm_list)

func _firm_table(list: Array) -> void:
	var rows: Array = []
	for f in list:
		var id := str(f.id) if str(f.id).begins_with("firm:") else "firm:%s" % f.id
		rows.append([_go("firms", "firm", id, f.name), Kit.text(str(f.get("industry_name", "")), 14, Look.TEXT_DIM), Kit.text(str(f.get("ownership_name", "")), 14, Look.TEXT_DIM), Kit.number(_cash(f.get("revenue", 0.0))),
			Kit.number(_cash(f.get("profit", 0.0)), Look.score(signf(f.get("profit", 0.0)) * 0.6)), Kit.number(I18n.num(f.get("workers", 0.0), 1))])
	add(Kit.table([Kit.t("eco.firm"), "", "", Kit.t("eco.revenue"), Kit.t("eco.profit"), Kit.t("eco.workers")], rows))

func _firms() -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("ui.search")
	find.text = args.get("search", "")
	find.text_submitted.connect(func(s: String) -> void:
		args.search = s
		args.offset = 0
		reload())
	var own := ["", "private", "listed", "state", "foreign"]
	var o := OptionButton.new()
	for k in own:
		o.add_item(Kit.t("eco.all") if k == "" else Kit.t("ownership." + k))
	o.select(own.find(args.get("ownership", "")))
	o.item_selected.connect(func(i: int) -> void:
		args.ownership = own[i]
		args.offset = 0
		reload())
	add(Kit.row([Kit.wide(find), o, _picker(FIRM_SORT, args.get("sort", "revenue"), "eco.sort.", "sort")]))
	var q := {"sort": args.get("sort", "revenue"), "offset": args.get("offset", 0), "limit": 25}
	for k in ["search", "ownership"]:
		if str(args.get(k, "")) != "":
			q[k] = args[k]
	var x: Variant = await get_data("economy.firms", q)
	if x == null:
		return
	_take(x)
	_firm_table(x.firms)
	var at := int(args.get("offset", 0))
	var nav := Kit.row([Kit.text("%d–%d / %d" % [at + 1, at + x.firms.size(), int(x.total)], 14, Look.TEXT_DIM), Kit.fill()])
	for s in [[-25, "←"], [25, "→"]]:
		var b := Kit.button(s[1], func() -> void:
			args.offset = maxi(at + s[0], 0)
			reload())
		b.disabled = at + s[0] < 0 or at + s[0] >= int(x.total)
		nav.add_child(b)
	add(nav)

func _firm() -> void:
	_back()
	var f: Variant = await get_data("economy.firm", {"firm": args.firm})
	if f == null:
		return
	_take(f)
	add(Kit.text(f.name, 26, Look.TEXT, Look.serif_bold))
	add(Kit.dim("%s · %s%s" % [f.industry_name, f.ownership_name, " · " + Kit.t("eco.bankrupt") if f.bankrupt else ""], 16))
	if f.get("ceo") != null and f.ceo.get("id") != null:
		add(Kit.row([Kit.text(Kit.t("eco.ceo"), 15, Look.TEXT_DIM), Kit.entity(str(f.ceo.id) if str(f.ceo.id).begins_with("person") else "person:%s" % f.ceo.id, f.ceo.name)]))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.revenue"), _cash(f.revenue)), Kit.stat(Kit.t("eco.profit"), _cash(f.profit), Look.score(signf(f.profit) * 0.6)), Kit.stat(Kit.t("eco.value"), _cash(f.value)), Kit.stat(Kit.t("eco.debt"), _cash(f.debt)),
		Kit.stat(Kit.t("eco.cash"), _cash(f.cash)), Kit.stat(Kit.t("eco.workers"), I18n.num(f.workers, 1) + " " + Kit.t("unit.thousand")), Kit.stat(Kit.t("eco.market_share"), I18n.percent(f.market_share, 0)),
	], 26))
	if f.history.size() > 1:
		var c := LineChart.new()
		add(c)
		c.show_series({Kit.t("eco.profit"): f.history.map(func(v: float) -> float: return v * float(_money.per_unit))}, Game.date() - f.history.size(), false, true)
	add(Kit.flow([Panels.act("economy.inspect_firm", {"firm": args.firm}), Panels.act("economy.rescue_firm", {"firm": args.firm})], 6))
	section(Kit.t("eco.account"))
	for k in ["revenue", "subsidy", "inputs", "energy", "wages", "tax", "audit", "interest", "carbon", "other", "profit"]:
		var v: float = f.year.get(k, 0.0)
		if absf(v) > 1e-6:
			add(Kit.row([Kit.wide(Kit.text(Kit.t("eco.year." + k), 15, Look.TEXT, Look.ui_bold if k in ["revenue", "profit"] else null)), Kit.signed_bar(v / maxf(absf(f.year.revenue), 1e-9), 200), Kit.fixed(Kit.number(_cash(v)), 120)]))
	if not f.people.is_empty():
		section(Kit.t("eco.people"))
		add(Kit.dim(Kit.t("eco.people.about")))
		for p in f.people.slice(0, 14):
			add(Kit.row([Kit.wide(Kit.entity(str(p.id) if str(p.id).contains(":") else "person:%s" % p.id, p.name)), Kit.text(str(p.kind), 14, Look.TEXT_DIM), Kit.bar(p.strength, Look.AMBER, 8, 90)]))
	section(Kit.t("eco.owners"))
	for p in f.owners:
		add(Kit.row([Kit.wide(Kit.entity(str(p.id), p.name) if p.get("id") != null else Kit.text(p.name, 15)), Kit.fixed(Kit.number(I18n.percent(p.share, 0)), 60)]))
	section(Kit.t("eco.plants"))
	for p in f.plants:
		add(Kit.row([Kit.wide(Kit.entity("region:%s" % str(p.region).trim_prefix("region:"), p.name)), Kit.fixed(Kit.number(_cash(p.output)), 110), Kit.fixed(Kit.number(I18n.percent(p.load, 0)), 60), Kit.fixed(Kit.number(I18n.num(p.workers, 1) + " " + Kit.t("unit.thousand")), 90)]))
	if not f.news.is_empty():
		section(Kit.t("eco.news"))
		for n in f.news.slice(0, 8):
			add(Kit.row([Kit.fixed(Kit.text(I18n.date(int(n.date)), 14, Look.TEXT_DIM), 120), Kit.para(n.title, 15)]))

func _trade() -> void:
	var x: Variant = await get_data("economy.trade")
	if x == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("eco.exports"), _usd(x.exports_usd)), Kit.stat(Kit.t("eco.imports"), _usd(x.imports_usd)),
		Kit.stat(Kit.t("eco.trade_balance"), _usd(x.exports_usd - x.imports_usd), Look.score(signf(x.exports_usd - x.imports_usd) * 0.6)),
	], 26))
	add(Kit.flow([Panels.act("nations.contract")] if not Game.action_def("nations.contract").is_empty() else [], 6))
	if not x.dependencies.is_empty():
		section(Kit.t("eco.dependencies"))
		add(Kit.dim(Kit.t("eco.dependencies.about")))
		for d in x.dependencies.slice(0, 10):
			add(Kit.row([Kit.wide(_good_link(d)), Kit.wide(_nation({"id": d.supplier.get("id") if d.supplier is Dictionary else d.supplier, "name": d.supplier.get("name", "") if d.supplier is Dictionary else str(d.supplier)})), Kit.fixed(Kit.number(I18n.percent(d.share, 0)), 56), Kit.fixed(Kit.number(Kit.signed(d.relation / 100.0), Kit.opinion_color(d.relation / 100.0)), 60)]))
	section(Kit.t("eco.partners"))
	var rows: Array = []
	for p in x.partners.slice(0, 20):
		rows.append([_nation(p), Kit.number(_usd(p.imports_usd)), Kit.number(_usd(p.exports_usd)), Kit.text(Kit.t("eco.free_trade") if p.free_trade else "", 13, Look.GREEN), Kit.number(Kit.signed(p.relation / 100.0), Kit.opinion_color(p.relation / 100.0))])
	add(Kit.table([Kit.t("eco.partner"), Kit.t("eco.imports"), Kit.t("eco.exports"), "", Kit.t("ui.relation_short")], rows))
	section(Kit.t("eco.traded"))
	rows = []
	for g in x.goods.slice(0, 20):
		rows.append([_good_link(g), Kit.number(_usd(g.imports_usd)), Kit.number(_usd(g.exports_usd)), Kit.number(I18n.percent(g.import_share, 0))])
	add(Kit.table([Kit.t("eco.good"), Kit.t("eco.imports"), Kit.t("eco.exports"), Kit.t("eco.imported")], rows))

func _energy() -> void:
	var x: Variant = await get_data("economy.energy")
	if x == null:
		return
	add(Kit.meter(Kit.t("eco.energy_security"), x.security, Look.GREEN if x.security > 0.6 else Look.RED))
	var e: Dictionary = x.electricity
	section(Kit.t("eco.electricity"))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.demand"), I18n.num(e.demand_twh, 0) + " TWh"), Kit.stat(Kit.t("eco.output"), I18n.num(e.output_twh, 0) + " TWh"), Kit.stat(Kit.t("eco.imports"), I18n.num(e.imports_twh, 1) + " TWh"), Kit.stat(Kit.t("eco.exports"), I18n.num(e.exports_twh, 1) + " TWh"),
		Kit.stat(Kit.t("eco.price"), Kit.signed(e.price_change) + "%", Look.score(-e.price_change * 4)), Kit.stat(Kit.t("eco.shortage"), I18n.percent(e.shortage, 0), Look.score(-e.shortage * 10)),
	], 26))
	for s in e.sources:
		if s.twh > 0.01:
			add(Kit.row([Kit.wide(Kit.text(s.name, 15)), Kit.bar(s.share, Look.AMBER, 9, 200), Kit.fixed(Kit.number(I18n.percent(s.share, 0)), 50), Kit.fixed(Kit.number(I18n.num(s.twh, 0) + " TWh"), 90)]))
	for fuel in ["gas", "oil"]:
		var g: Dictionary = x[fuel]
		section(Kit.t("eco." + fuel))
		add(Kit.flow([
			Kit.stat(Kit.t("eco.demand"), I18n.num(g.demand_twh, 0) + " TWh") if g.has("demand_twh") else Kit.gap(0), Kit.stat(Kit.t("eco.imported"), I18n.percent(g.import_share, 0)),
			Kit.stat(Kit.t("eco.price"), Kit.signed(g.price_change) + "%", Look.score(-g.price_change * 4)), Kit.stat(Kit.t("eco.shortage"), I18n.percent(g.shortage, 0), Look.score(-g.shortage * 10)),
		], 26))
		for s in g.get("suppliers", []).slice(0, 8):
			add(Kit.row([Kit.wide(_nation(s)), Kit.text("LNG" if s.get("lng", false) else "", 13, Look.TEXT_DIM), Kit.text("" if s.get("open", true) else Kit.t("eco.closed"), 13, Look.RED), Kit.bar(s.share, Look.BLUE, 9, 160), Kit.fixed(Kit.number(I18n.percent(s.share, 0)), 50)]))
	section(Kit.t("eco.reserves"))
	for r in x.reserves:
		add(Kit.row([Kit.wide(_good_link(r)), Kit.number("%s / %s %s" % [I18n.num(r.weeks, 1), I18n.num(r.planned, 1), Kit.t("unit.weeks")]), Panels.act("economy.reserve", {"good": r.id})]))
	add(Panels.act("economy.reserve"))

func _finance() -> void:
	var x: Variant = await get_data("economy.finance")
	if x == null:
		return
	_take(x)
	var c: Dictionary = x.central_bank
	section(Kit.t("eco.central_bank"))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.rate"), I18n.percent(c.policy_rate)), Kit.stat(Kit.t("eco.real_rate"), I18n.percent(c.real_rate)), Kit.stat(Kit.t("eco.target"), I18n.percent(c.target)), Kit.stat(Kit.t("eco.expected"), I18n.percent(c.expected_inflation), Look.score(-(c.expected_inflation - c.target) * 12)),
		Kit.stat(Kit.t("eco.independence"), I18n.percent(c.independence, 0)), Kit.stat(Kit.t("eco.fx_reserves"), _usd(c.reserves_usd)),
	], 26))
	add(Kit.flow([Panels.act("economy.print_money"), Panels.act("economy.rescue_bank")], 6))
	var m: Dictionary = x.currency
	section(Kit.t("eco.currency"))
	add(Kit.flow([Kit.stat("1 USD", I18n.num(m.per_usd, 2) + " " + str(m.code)), Kit.stat(Kit.t("eco.weaker"), Kit.signed(m.change) + "%", Look.score(-m.change * 4)), Kit.stat(Kit.t("eco.capital_flow"), _usd(m.capital_inflow_usd), Look.score(signf(m.capital_inflow_usd) * 0.6))], 26))
	var b: Dictionary = x.bonds
	section(Kit.t("eco.bonds"))
	add(Kit.flow([Kit.stat(Kit.t("eco.debt"), _cash(b.debt)), Kit.stat(Kit.t("eco.debt_gdp"), I18n.percent(b.debt_gdp, 0), Look.score(-(b.debt_gdp - 0.6))), Kit.stat(Kit.t("eco.yield"), I18n.percent(b.yield)), Kit.stat(Kit.t("eco.spread"), I18n.percent(b.spread), Look.score(-b.spread * 15)), Kit.stat(Kit.t("eco.funding"), I18n.percent(b.funding, 0), Look.score(b.funding * 2 - 1.5))], 26))
	for h in b.holders:
		add(Kit.row([Kit.wide(Kit.text(h.name, 15)), Kit.bar(h.get("share", 0.0), Look.BLUE, 9, 200), Kit.fixed(Kit.number(I18n.percent(h.get("share", 0.0), 0)), 50)]))
	var k: Dictionary = x.banks
	section(Kit.t("eco.banks"))
	add(Kit.meter(Kit.t("eco.bank_health"), clampf(k.health / 2.0, 0, 1), Look.GREEN if k.health > 1 else Look.RED))
	add(Kit.meter(Kit.t("eco.panic"), k.panic, Look.RED))
	add(Kit.flow([Kit.stat(Kit.t("eco.loans"), _cash(k.loans)), Kit.stat(Kit.t("eco.bad_loans"), I18n.percent(k.bad_share), Look.score(-(k.bad_share - 0.03) * 12)), Kit.stat(Kit.t("eco.loan_rate"), I18n.percent(k.loan_rate)), Kit.stat(Kit.t("eco.deposits"), _cash(k.deposits))], 26))
	section(Kit.t("eco.stocks"))
	add(Kit.flow([Kit.stat(Kit.t("eco.index"), I18n.num(x.stocks.index * (100.0 if x.stocks.index < 20 else 1.0), 0)), Kit.stat(Kit.t("eco.value"), _cash(x.stocks.value))], 26))
	for f in x.stocks.top.slice(0, 8):
		add(Kit.row([Kit.wide(_go("firms", "firm", str(f.id) if str(f.id).begins_with("firm:") else "firm:%s" % f.id, f.name)), Kit.number(_cash(f.get("value", 0.0)))]))

func _logistics() -> void:
	var x: Variant = await get_data("economy.regions")
	if x == null:
		return
	add(Kit.dim(Kit.t("eco.logistics.about")))
	add(Kit.flow(["transport", "power", "digital", "housing"].map(func(l: String) -> Button: return Kit.button(Kit.t("layer." + l), func() -> void: Game.show_layer(l))), 6))
	add(Panels.act("economy.project"))
	var rows: Array = []
	for r in x.regions:
		var cells: Array = [Kit.entity("region:%s" % str(r.id).trim_prefix("region:"), r.name)]
		for k in ["transport", "power", "digital", "housing"]:
			cells.append(Kit.number(I18n.percent(r[k], 0), Look.score((r[k] - 0.7) * 2)))
		cells.append(Kit.number(I18n.percent(r.unemployment, 0)))
		cells.append(Kit.number(I18n.percent(r.damage, 0) if r.damage > 0.005 else "–", Look.RED))
		rows.append(cells)
	add(Kit.table([Kit.t("eco.region"), Kit.t("layer.transport"), Kit.t("layer.power"), Kit.t("layer.digital"), Kit.t("layer.housing"), Kit.t("eco.jobless"), Kit.t("layer.damage")], rows))

func _shadow() -> void:
	var x: Variant = await get_data("economy.shadow")
	if x == null:
		return
	_take(x)
	if x.get("estimate", false):
		add(Kit.dim(Kit.t("eco.estimate")))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.shadow"), I18n.percent(x.share, 0)), Kit.stat(Kit.t("eco.undeclared"), I18n.percent(x.undeclared_work, 0)), Kit.stat(Kit.t("eco.lost_taxes"), _cash(x.lost_taxes), Look.RED), Kit.stat(Kit.t("eco.organized"), I18n.percent(x.organized, 0), Look.score(-x.organized * 2)),
	], 26))
	section(Kit.t("eco.gangs"))
	for g in x.gangs:
		var c := Kit.col(4)
		c.add_child(Kit.row([Kit.wide(Kit.text(g.name, 18, Look.TEXT, Look.ui_bold)), Kit.text(", ".join(g.goods.map(func(y: Variant) -> String: return y.name if y is Dictionary else str(y))), 14, Look.TEXT_DIM)]))
		c.add_child(Kit.meter(Kit.t("eco.influence"), g.influence, Look.AMBER))
		c.add_child(Kit.meter(Kit.t("eco.power"), g.power, Look.RED))
		c.add_child(Kit.meter(Kit.t("eco.heat"), g.heat, Look.BLUE, Kit.t("eco.heat.about")))
		add(Kit.card(c))
	if x.has("markets"):
		section(Kit.t("eco.drugs"))
		var rows: Array = []
		for m in x.markets:
			rows.append([Kit.text(m.name), Kit.number(_cash(m.street_value)), Kit.number(_cash(m.exports)), Kit.number(_cash(m.imports))])
		add(Kit.table([Kit.t("eco.good"), Kit.t("eco.street"), Kit.t("eco.exports"), Kit.t("eco.imports")], rows))

func _crypto() -> void:
	var x: Variant = await get_data("economy.crypto")
	if x == null:
		return
	add(Kit.flow([Panels.act("economy.crypto_mine"), Panels.act("economy.crypto_trade"), Panels.act("people.crypto_heist") if not Game.action_def("people.crypto_heist").is_empty() else Kit.gap(0)], 6))
	for m in x.coins:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.text("%s  %s" % [m.name, m.code], 18, Look.TEXT, Look.ui_bold)), Kit.number(I18n.num(m.price, 2) + " USD", Look.TEXT, 19), Kit.fixed(Kit.number(Kit.signed(m.month_change) + "%", Look.score(m.month_change * 4)), 70)]))
		if m.history.size() > 1:
			var l := LineChart.new()
			l.custom_minimum_size.y = 110
			c.add_child(l)
			l.show_series({m.code: m.history}, Game.date() - m.history.size())
		c.add_child(Kit.flow([Kit.stat(Kit.t("eco.market_value"), _usd(m.market_usd)), Kit.stat(Kit.t("eco.trust"), I18n.percent(m.trust, 0)), Kit.stat(Kit.t("eco.privacy"), I18n.percent(m.privacy, 0)), Kit.stat(Kit.t("eco.ours"), _usd(m.ours.usd) if m.get("ours") != null else "–")], 24))
		for h in m.holders.slice(0, 5):
			c.add_child(Kit.row([Kit.wide(_nation(h)), Kit.number(_usd(h.get("usd", 0.0)))]))
		add(Kit.card(c))
	section(Kit.t("eco.miners"))
	for h in x.miners.slice(0, 10):
		add(Kit.row([Kit.wide(_nation(h)), Kit.bar(h.share, Look.AMBER, 9, 200), Kit.fixed(Kit.number(I18n.num(h.twh, 1) + " TWh"), 90)]))

func _housing() -> void:
	var x: Variant = await get_data("economy.housing")
	if x == null:
		return
	_take(x)
	var year: float = x.year_change
	if x.history.price.size() <= 12:
		var all := 0.0
		year = 0.0
		for r in x.regions:
			year += float(r.price_change) * float(r.flats)
			all += float(r.flats)
		year /= maxf(all, 1e-9)
	add(Kit.flow([
		Kit.stat(Kit.t("home.price"), _home(x.price)), Kit.stat(Kit.t("home.year"), Kit.signed(year) + "%", Look.score(-absf(year) * 3 + 0.3)), Kit.stat(Kit.t("home.income"), I18n.num(x.price_income, 1), Look.score((7.0 - x.price_income) * 0.2), Kit.t("home.income.about")),
		Kit.stat(Kit.t("home.building"), I18n.num(x.building, 0)), Kit.stat(Kit.t("home.finished"), I18n.num(x.finished_month, 1)), Kit.stat(Kit.t("home.owners"), I18n.percent(x.owners, 0)),
	], 26))
	if x.history.price.size() > 1:
		var l := LineChart.new()
		l.custom_minimum_size.y = 140
		add(l)
		l.show_series({Kit.t("home.price"): x.history.price.map(func(v: float) -> float: return v * 100.0), Kit.t("home.real_price"): x.history.real_price.map(func(v: float) -> float: return v * 100.0)}, Game.date() - x.history.price.size())
	var m: Dictionary = x.mortgages
	section(Kit.t("home.mortgages"))
	add(Kit.flow([Kit.stat(Kit.t("eco.debt"), _cash(m.debt)), Kit.stat(Kit.t("home.of_gdp"), I18n.percent(m.debt_gdp, 0)), Kit.stat(Kit.t("home.rate"), I18n.percent(m.average_rate)), Kit.stat(Kit.t("home.new"), _cash(m.new_month)), Kit.stat(Kit.t("home.default"), I18n.percent(m.default_rate), Look.score(0.4 - m.default_rate * 20)), Kit.stat(Kit.t("home.fixed"), I18n.percent(m.fixed_share, 0), Look.TEXT, Kit.t("home.fixed.about"))], 26))
	section(Kit.t("home.tools"))
	for t in x.tools:
		add(Kit.row([Kit.wide(Kit.text(t.name, 15)), Kit.number(str(t.get("shown", I18n.percent(t.value, 1))))]))
	add(Kit.flow([Kit.button(Kit.t("home.change"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "housing"})), Panels.act("economy.project", {"kind": "housing"})], 6))
	var rows: Array = []
	for r in x.regions:
		rows.append([Kit.entity("region:%s" % str(r.id).trim_prefix("region:"), r.name), Kit.number(_home(r.price)), Kit.number(Kit.signed(r.price_change) + "%", Look.score(-absf(r.price_change) * 3 + 0.3)), Kit.number(I18n.num(r.price_income, 1)), Kit.number(I18n.num(r.building, 1))])
	add(Kit.table([Kit.t("eco.region"), Kit.t("home.price"), Kit.t("home.year"), Kit.t("home.income"), Kit.t("home.building")], rows))
