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

func _go(where: String, key: String, id: String, label: String, topic: String) -> Button:
	var b := Kit.link(label, func() -> void:
		args = {key: id}
		tab = where
		reload())
	Cards.attach(b, topic)
	return b

func _back() -> void:
	add(Cards.skip(Kit.link("← " + Kit.t("ui.back"), func() -> void:
		args = {}
		reload())))

func _good_link(g: Dictionary) -> Button:
	return _go("market", "good", g.id, g.name, "good.price/" + str(g.id))

func _share_bars(list: Array, topic: String, color := Look.BLUE, limit := 12) -> void:
	for x in list.slice(0, limit):
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(x.name, 15)), Kit.bar(x.share, color, 9, 200), Kit.fixed(Kit.number(I18n.percent(x.share, 1)), 56)]), topic + str(x.id)))

func _change(x: float, topic: String, bad_up := true) -> Label:
	return Kit.number(Kit.signed(x) + "%", Look.score(-x * 5 if bad_up else x * 5), 16, topic)

func _cell(s: String, topic: String, color := Look.TEXT, subject := "") -> Label:
	return Kit.number(s, color, 16, topic, subject)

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
		Kit.stat(Kit.t("metric.gdp"), _usd(x.gdp_usd), Look.TEXT, "", "gdp"),
		Kit.stat(Kit.t("eco.per_person"), I18n.num(x.per_person_usd, 0) + " USD", Look.TEXT, "", "gdp_pc"),
		Kit.stat(Kit.t("metric.growth"), Kit.signed(x.growth) + "%", Look.score(x.growth * 20), "", "growth"),
		Kit.stat(Kit.t("metric.inflation"), I18n.percent(x.inflation), Look.score(-(x.inflation - 0.03) * 12), "", "inflation"),
		Kit.stat(Kit.t("metric.unemployment"), I18n.percent(x.unemployment), Look.score(-(x.unemployment - x.natural_unemployment) * 15), "", "unemployment"),
		Kit.stat(Kit.t("eco.wage"), I18n.num(x.wage * float(_money.per_unit), 0) + " " + str(_money.code), Look.TEXT, "", "wage"),
		Kit.stat(Kit.t("eco.rate"), I18n.percent(x.policy_rate), Look.TEXT, "", "policy_rate"),
		Kit.stat(Kit.t("eco.shadow"), I18n.percent(x.shadow_share, 0), Look.TEXT, "", "shadow_share"),
		Kit.stat(Kit.t("eco.energy_security"), I18n.percent(x.energy_security, 0), Look.score(x.energy_security * 2 - 1), "", "energy_security"),
	], 26))
	if x.history.gdp_real.size() > 1:
		var c := LineChart.new()
		add(Cards.attach(c, "gdp_real"))
		c.show_series({Kit.t("eco.gdp_real"): x.history.gdp_real}, Game.date() - x.history.gdp_real.size())
	if not x.shortages.is_empty():
		section(Kit.t("eco.shortages"))
		for s in x.shortages.slice(0, 8):
			add(Cards.attach(Kit.row([Kit.wide(_good_link(s)), Kit.bar(s.missing, Look.RED, 9, 200), Kit.fixed(Kit.number(I18n.percent(s.missing, 0), Look.RED), 56)]), "good.shortage/" + str(s.id)))
	section(Kit.t("eco.sectors"))
	_share_bars(x.sectors, "sector/")
	section(Kit.t("eco.uses"))
	var total := 0.0
	for u in x.uses:
		total += absf(u.value)
	for u in x.uses:
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(u.name, 15)), Kit.bar(absf(u.value) / maxf(total, 1e-9), Look.AMBER, 9, 200), Kit.fixed(Kit.number(_cash(u.value)), 110)]), "use/" + str(u.id)))
	section(Kit.t("eco.wages"))
	for w in x.wages:
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(w.name, 15)), Kit.signed_bar((w.value - 1.0) * 3.0, 200), Kit.fixed(Kit.number(Kit.signed(w.value - 1.0) + "%", Look.score((w.value - 1.0) * 6)), 60)]), "real_wage/" + str(w.id)))
	section(Kit.t("eco.mood"))
	add(Kit.meter(Kit.t("eco.consumers"), clampf(x.consumer_confidence, 0, 1), Look.BLUE, "", "consumers"))
	add(Kit.meter(Kit.t("eco.business"), clampf(x.business_confidence, 0, 1), Look.BLUE, "", "business"))
	add(Kit.meter(Kit.t("eco.gini"), x.gini, Look.AMBER, "", "gini"))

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
		rows.append([_good_link(g), _cell(I18n.percent(g.price, 0), "good.price/" + str(g.id), Look.score(-(g.price - 1.0) * 2)), _change(g.price_change, "good.price_year/" + str(g.id)),
			_cell(I18n.percent(g.shortage, 0) if g.shortage > 0.005 else "–", "good.shortage/" + str(g.id), Look.RED if g.shortage > 0.05 else Look.TEXT_DIM), _cell(I18n.percent(g.import_share, 0), "good.import_share/" + str(g.id)), _cell(_cash(g.demand), "good.demand/" + str(g.id)), Kit.term(note, "price_cap" if g.capped else "black_market", 13, Look.AMBER)])
	add(Kit.table([Kit.t("eco.good"), Kit.t("eco.price"), Kit.t("eco.year"), Kit.t("eco.shortage"), Kit.t("eco.imported"), Kit.t("eco.demand"), ""], rows, [], ["", "good.price", "good.price_year", "good.shortage", "good.import_share", "good.demand", ""]))

func _good() -> void:
	_back()
	var g: Variant = await get_data("economy.good", {"good": args.good})
	if g == null:
		return
	_take(g)
	add(Kit.text(g.name, 26, Look.TEXT, Look.serif_bold))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.price"), I18n.percent(g.price, 0), Look.score(-(g.price - 1.0) * 2), "", "good.price/" + str(g.id)),
		Kit.stat(Kit.t("eco.world_price"), I18n.percent(g.world_price, 0), Look.TEXT, "", "good.world_price/" + str(g.id)),
		Kit.stat(Kit.t("eco.demand"), _cash(g.demand), Look.TEXT, "", "good.demand/" + str(g.id)), Kit.stat(Kit.t("eco.output"), _cash(g.output), Look.TEXT, "", "good.output/" + str(g.id)),
		Kit.stat(Kit.t("eco.imports"), _cash(g.imports), Look.TEXT, "", "good.imports/" + str(g.id)), Kit.stat(Kit.t("eco.exports"), _cash(g.exports), Look.TEXT, "", "good.exports/" + str(g.id)),
		Kit.stat(Kit.t("eco.stock"), I18n.num(g.stock_weeks, 1) + " " + Kit.t("unit.weeks"), Look.TEXT, "", "good.stock/" + str(g.id)), Kit.stat(Kit.t("eco.reserve"), I18n.num(g.reserve_weeks, 1) + " " + Kit.t("unit.weeks"), Look.TEXT, "", "good.reserve/" + str(g.id)),
	], 26))
	add(Kit.flow([Panels.act("economy.reserve", {"good": g.id}), Panels.act("nations.contract", {"good": g.id}) if not Game.action_def("nations.contract").is_empty() else Kit.gap(0),
		Cards.skip(Kit.button(Kit.t("ui.on_map"), func() -> void: Game.show_layer("price", {"good": g.id})))], 6))
	section(Kit.t("eco.used_by"))
	var total := 0.0
	for u in g.use:
		total += u.value
	for u in g.use.slice(0, 10):
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(u.name, 15)), Kit.bar(u.value / maxf(total, 1e-9), Look.AMBER, 9, 200), Kit.fixed(Kit.number(_cash(u.value)), 110)]), "good.use/%s:%s" % [g.id, u.id]))
	for side in [["eco.suppliers", g.suppliers, "good.imports/", "good.from/"], ["eco.buyers", g.buyers, "good.exports/", "good.to/"]]:
		if side[1].is_empty():
			continue
		section(Kit.t(side[0]), side[2] + str(g.id))
		for s in side[1].slice(0, 8):
			var deal: String = "%s%s:%d" % [side[3], g.id, _number(s)]
			add(Kit.row([Kit.wide(_nation(s)), Cards.attach(Kit.bar(s.share, Look.BLUE, 9, 160), deal), Kit.fixed(_cell(_usd(s.usd), deal), 110), Kit.fixed(_cell(Kit.signed(s.relation / 100.0), "relation", Kit.opinion_color(s.relation / 100.0), "country:%d" % _number(s)), 60)]))
	if not g.firms.is_empty():
		section(Kit.t("tab.firms"))
		_firm_table(g.firms)

func _number(x: Dictionary) -> int:
	var id: Variant = x.get("id")
	return int(str(id).get_slice(":", 1)) if str(id).begins_with("country:") else (int(id) if id is float or id is int else _by_iso(str(id)))

func _nation(x: Dictionary) -> Control:
	var c := _number(x)
	if c < 0 and str(x.get("id", "")).contains(":"):
		return Kit.entity(str(x.id), str(x.get("name", "")))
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
	add(Cards.attach(Kit.dim(Kit.t("eco.industries.about")), "industry.load"))
	var rows: Array = []
	for i in x.industries:
		if i.output <= 0:
			continue
		rows.append([_go("industry", "industry", i.id, i.name, "industry.output/" + str(i.id)), _cell(_cash(i.output), "industry.output/" + str(i.id)), _change(i.output_change, "industry.change/" + str(i.id), false), _cell(I18n.percent(i.margin, 0), "industry.margin/" + str(i.id), Look.score(i.margin * 5)),
			_cell(I18n.percent(i.load, 0), "industry.load/" + str(i.id)), _cell(I18n.percent(i.supplied, 0), "industry.supplied/" + str(i.id), Look.score((i.supplied - 0.9) * 8)), _cell(CardBody.show(i.workers, "people", {}), "industry.workers/" + str(i.id))])
	add(Kit.table([Kit.t("eco.industry"), Kit.t("eco.output"), Kit.t("eco.year"), Kit.t("eco.margin"), Kit.t("eco.load"), Kit.t("eco.supplied"), Kit.t("eco.workers")], rows, [], ["", "industry.output", "industry.change", "industry.margin", "industry.load", "industry.supplied", "industry.workers"]))

func _industry() -> void:
	_back()
	var i: Variant = await get_data("economy.industry", {"industry": args.industry})
	if i == null:
		return
	_take(i)
	add(Kit.text(i.name, 26, Look.TEXT, Look.serif_bold))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.output"), _cash(i.output), Look.TEXT, "", "industry.output/" + str(i.id)), Kit.stat(Kit.t("eco.profit"), _cash(i.profit), Look.score(signf(i.profit) * 0.6), "", "industry.profit/" + str(i.id)), Kit.stat(Kit.t("eco.margin"), I18n.percent(i.margin), Look.score(i.margin * 5), "", "industry.margin/" + str(i.id)),
		Kit.stat(Kit.t("eco.load"), I18n.percent(i.load, 0), Look.TEXT, "", "industry.load/" + str(i.id)), Kit.stat(Kit.t("eco.workers"), CardBody.show(i.workers, "people", {}), Look.TEXT, "", "industry.workers/" + str(i.id)), Kit.stat(Kit.t("eco.concentration"), I18n.percent(i.concentration, 0), Look.TEXT, "", "industry.concentration/" + str(i.id)),
	], 26))
	section(Kit.t("eco.inputs"))
	for p in i.inputs.slice(0, 12):
		add(Kit.row([Kit.wide(_good_link(p)), Cards.attach(Kit.bar(p.share, Look.AMBER, 9, 160), "industry.input/%s:%s" % [i.id, p.id]), Kit.fixed(_cell(I18n.percent(p.share, 0), "industry.input/%s:%s" % [i.id, p.id]), 50), Kit.fixed(_change(p.price_change, "good.price_year/" + str(p.id)), 70), Kit.fixed(_cell(I18n.percent(p.shortage, 0) if p.shortage > 0.005 else "–", "good.shortage/" + str(p.id), Look.RED), 50)]))
	section(Kit.t("eco.where"))
	for r in i.regions.slice(0, 10):
		var at := "region:%s" % str(r.id).trim_prefix("region:")
		add(Kit.row([Kit.wide(Kit.entity(at, r.name)), Kit.fixed(_cell(_cash(r.output), "industry.regional/" + str(i.id), Look.TEXT, at), 110), Kit.fixed(_cell(I18n.num(r.workers, 1) + " " + Kit.t("unit.thousand"), "industry.regional_workers/" + str(i.id), Look.TEXT, at), 90)]))
	section(Kit.t("tab.firms"))
	_firm_table(i.firm_list)

func _firm_table(list: Array) -> void:
	var rows: Array = []
	for f in list:
		var id := str(f.id) if str(f.id).begins_with("firm:") else "firm:%s" % f.id
		rows.append([_go("firms", "firm", id, f.name, id), Kit.term(str(f.get("industry_name", "")), id, 14, Look.TEXT_DIM), Kit.term(str(f.get("ownership_name", "")), "firm_owner", 14, Look.TEXT_DIM), _cell(_cash(f.get("revenue", 0.0)), "firm.revenue", Look.TEXT, id),
			_cell(_cash(f.get("profit", 0.0)), "firm.profit", Look.score(signf(f.get("profit", 0.0)) * 0.6), id), _cell(CardBody.show(f.get("workers", 0.0), "people", {}), "firm.workers", Look.TEXT, id)])
	add(Kit.table([Kit.t("eco.firm"), "", "", Kit.t("eco.revenue"), Kit.t("eco.profit"), Kit.t("eco.workers")], rows, [], ["", "", "", "firm.revenue", "firm.profit", "firm.workers"]))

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
	add(Cards.skip(nav))

func _firm() -> void:
	_back()
	var f: Variant = await get_data("economy.firm", {"firm": args.firm})
	if f == null:
		return
	_take(f)
	add(Kit.text(f.name, 26, Look.TEXT, Look.serif_bold))
	add(Cards.attach(Kit.dim("%s · %s%s" % [f.industry_name, f.ownership_name, " · " + Kit.t("eco.bankrupt") if f.bankrupt else ""], 16), str(args.firm)))
	if f.get("ceo") != null and f.ceo.get("id") != null:
		add(Kit.row([Kit.term(Kit.t("eco.ceo"), "firm_people", 15, Look.TEXT_DIM), Kit.entity(str(f.ceo.id) if str(f.ceo.id).begins_with("person") else "person:%s" % f.ceo.id, f.ceo.name)]))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.revenue"), _cash(f.revenue), Look.TEXT, "", "firm.revenue", str(f.id)), Kit.stat(Kit.t("eco.profit"), _cash(f.profit), Look.score(signf(f.profit) * 0.6), "", "firm.profit", str(f.id)), Kit.stat(Kit.t("eco.value"), _cash(f.value), Look.TEXT, "", "firm.value", str(f.id)), Kit.stat(Kit.t("eco.debt"), _cash(f.debt), Look.TEXT, "", "firm.debt", str(f.id)),
		Kit.stat(Kit.t("eco.cash"), _cash(f.cash), Look.TEXT, "", "firm.cash", str(f.id)), Kit.stat(Kit.t("eco.workers"), CardBody.show(f.workers, "people", {}), Look.TEXT, "", "firm.workers", str(f.id)), Kit.stat(Kit.t("eco.market_share"), I18n.percent(f.market_share, 0), Look.TEXT, "", "firm.market_share", str(f.id)),
	], 26))
	if f.get("board") != null:
		add(Kit.para(Kit.t("minds.firm.pace", {"pace": I18n.num(f.board.pace * 100, 0), "until": I18n.date(int(f.board.until))}), 15))
		add(Kit.text(Kit.t("minds.mark"), 13, Look.TEXT_DIM, Look.serif_italic))
	if f.history.size() > 1:
		var c := LineChart.new()
		add(Cards.attach(c, "firm.profit", str(args.firm)))
		c.show_series({Kit.t("eco.profit"): f.history.map(func(v: float) -> float: return v * float(_money.per_unit))}, Game.date() - f.history.size(), false, true)
	add(Kit.flow([Panels.act("economy.inspect_firm", {"firm": args.firm}), Panels.act("economy.rescue_firm", {"firm": args.firm}), Cards.attach(Kit.button(Kit.t("ui.exchange.open"), func() -> void: Game.open_panel.emit("exchange", {"tab": "companies", "firm": str(args.firm)})), "share.price", str(args.firm))], 6))
	section(Kit.t("eco.account"))
	for k in ["revenue", "subsidy", "inputs", "energy", "wages", "tax", "audit", "interest", "carbon", "other", "profit"]:
		var v: float = f.year.get(k, 0.0)
		if absf(v) > 1e-6:
			add(Cards.attach(Kit.row([Kit.wide(Kit.text(Kit.t("eco.year." + k), 15, Look.TEXT, Look.ui_bold if k in ["revenue", "profit"] else null)), Kit.signed_bar(v / maxf(absf(f.year.revenue), 1e-9), 200), Kit.fixed(Kit.number(_cash(v)), 120)]), "firm.item/" + k, str(args.firm)))
	if not f.people.is_empty():
		section(Kit.t("eco.people"), "firm_people")
		add(Kit.dim(Kit.t("eco.people.about")))
		for p in f.people.slice(0, 14):
			add(Kit.row([Kit.wide(Kit.entity(str(p.id) if str(p.id).contains(":") else "person:%s" % p.id, p.name)), Kit.term(str(p.kind), "firm_people", 14, Look.TEXT_DIM), Cards.attach(Kit.bar(p.strength, Look.AMBER, 8, 90), "firm_people")]))
	section(Kit.t("eco.owners"), "firm_owner")
	for p in f.owners:
		add(Kit.row([Kit.wide(Kit.entity(str(p.id), p.name) if p.get("id") != null else Kit.term(p.name, "firm_owner")), Kit.fixed(_cell(I18n.percent(p.share, 0), "firm_owner"), 60)]))
	section(Kit.t("eco.plants"))
	for p in f.plants:
		var at := "region:%s" % str(p.region).trim_prefix("region:")
		var own := str(args.firm)
		add(Kit.row([Kit.wide(Kit.entity(at, p.name)), Kit.fixed(_cell(_cash(p.output), "firm.plant/" + at, Look.TEXT, own), 110), Kit.fixed(_cell(I18n.percent(p.load, 0), "firm.plant_load/" + at, Look.TEXT, own), 60), Kit.fixed(_cell(I18n.num(p.workers, 1) + " " + Kit.t("unit.thousand"), "firm.plant_workers/" + at, Look.TEXT, own), 90)]))
	if not f.news.is_empty():
		section(Kit.t("eco.news"))
		for n in f.news.slice(0, 8):
			add(Kit.row([Kit.fixed(Kit.text(I18n.date(int(n.date)), 14, Look.TEXT_DIM), 120), Kit.para(n.title, 15)]))

func _trade() -> void:
	var x: Variant = await get_data("economy.trade")
	if x == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("eco.exports"), _usd(x.exports_usd), Look.TEXT, "", "trade.exports"), Kit.stat(Kit.t("eco.imports"), _usd(x.imports_usd), Look.TEXT, "", "trade.imports"),
		Kit.stat(Kit.t("eco.trade_balance"), _usd(x.exports_usd - x.imports_usd), Look.score(signf(x.exports_usd - x.imports_usd) * 0.6), "", "trade.balance"),
	], 26))
	add(Kit.flow([Panels.act("nations.contract")] if not Game.action_def("nations.contract").is_empty() else [], 6))
	if not x.dependencies.is_empty():
		section(Kit.t("eco.dependencies"), "good.dependency")
		add(Kit.dim(Kit.t("eco.dependencies.about")))
		for d in x.dependencies.slice(0, 10):
			add(Kit.row([Kit.wide(_good_link(d)), Kit.wide(_nation({"id": d.supplier.get("id") if d.supplier is Dictionary else d.supplier, "name": d.supplier.get("name", "") if d.supplier is Dictionary else str(d.supplier)})), Kit.fixed(_cell(I18n.percent(d.share, 0), "good.dependency/" + str(d.id)), 56), Kit.fixed(_cell(Kit.signed(d.relation / 100.0), "relation", Kit.opinion_color(d.relation / 100.0)), 60)]))
	section(Kit.t("eco.partners"))
	var rows: Array = []
	for p in x.partners.slice(0, 20):
		var who := str(_number(p))
		rows.append([_nation(p), _cell(_usd(p.imports_usd), "trade.imports_from/" + who), _cell(_usd(p.exports_usd), "trade.exports_to/" + who), Kit.term(Kit.t("eco.free_trade") if p.free_trade else "", "free_trade", 13, Look.GREEN), _cell(Kit.signed(p.relation / 100.0), "relation", Kit.opinion_color(p.relation / 100.0))])
	add(Kit.table([Kit.t("eco.partner"), Kit.t("eco.imports"), Kit.t("eco.exports"), "", Kit.t("ui.relation_short")], rows, [], ["", "trade.imports", "trade.exports", "", "relation"]))
	section(Kit.t("eco.traded"))
	rows = []
	for g in x.goods.slice(0, 20):
		rows.append([_good_link(g), _cell(_usd(g.imports_usd), "trade.good_imports/" + str(g.id)), _cell(_usd(g.exports_usd), "trade.good_exports/" + str(g.id)), _cell(I18n.percent(g.import_share, 0), "good.import_share/" + str(g.id))])
	add(Kit.table([Kit.t("eco.good"), Kit.t("eco.imports"), Kit.t("eco.exports"), Kit.t("eco.imported")], rows, [], ["", "trade.good_imports", "trade.good_exports", "good.import_share"]))

func _energy() -> void:
	var x: Variant = await get_data("economy.energy")
	if x == null:
		return
	add(Kit.meter(Kit.t("eco.energy_security"), x.security, Look.GREEN if x.security > 0.6 else Look.RED, "", "energy_security"))
	var e: Dictionary = x.electricity
	section(Kit.t("eco.electricity"))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.demand"), I18n.num(e.demand_twh, 0) + " TWh", Look.TEXT, "", "power.demand"), Kit.stat(Kit.t("eco.output"), I18n.num(e.output_twh, 0) + " TWh", Look.TEXT, "", "power.output"), Kit.stat(Kit.t("eco.imports"), I18n.num(e.imports_twh, 1) + " TWh", Look.TEXT, "", "power.imports"), Kit.stat(Kit.t("eco.exports"), I18n.num(e.exports_twh, 1) + " TWh", Look.TEXT, "", "power.exports"),
		Kit.stat(Kit.t("eco.price"), Kit.signed(e.price_change) + "%", Look.score(-e.price_change * 4), "", "good.price_year/electricity"), Kit.stat(Kit.t("eco.shortage"), I18n.percent(e.shortage, 0), Look.score(-e.shortage * 10), "", "good.shortage/electricity"),
	], 26))
	for s in e.sources:
		if s.twh > 0.01:
			add(Cards.attach(Kit.row([Kit.wide(Kit.text(s.name, 15)), Kit.bar(s.share, Look.AMBER, 9, 200), Kit.fixed(Kit.number(I18n.num(s.twh, 0 if s.twh >= 10.0 else 1) + " TWh"), 90), Kit.fixed(Kit.number(I18n.percent(s.share, 0), Look.TEXT_DIM), 50)]), "power.source/" + str(s.id)))
	for fuel in ["gas", "oil"]:
		var g: Dictionary = x[fuel]
		var good: String = {"gas": "natural_gas", "oil": "crude_oil"}[fuel]
		section(Kit.t("eco." + fuel))
		add(Kit.flow([
			Kit.stat(Kit.t("eco.demand"), I18n.num(g.demand_twh, 0) + " TWh", Look.TEXT, "", "power.gas_demand") if g.has("demand_twh") else Kit.gap(0), Kit.stat(Kit.t("eco.imported"), I18n.percent(g.import_share, 0), Look.TEXT, "", "good.import_share/" + good),
			Kit.stat(Kit.t("eco.price"), Kit.signed(g.price_change) + "%", Look.score(-g.price_change * 4), "", "good.price_year/" + good), Kit.stat(Kit.t("eco.shortage"), I18n.percent(g.shortage, 0), Look.score(-g.shortage * 10), "", "good.shortage/" + good),
		], 26))
		for s in g.get("suppliers", []).slice(0, 8):
			add(Kit.row([Kit.wide(_nation(s)), Kit.term("LNG" if s.get("lng", false) else "", "supplier", 13, Look.TEXT_DIM), Kit.term("" if s.get("open", true) else Kit.t("eco.closed"), "supplier", 13, Look.RED), Cards.attach(Kit.bar(s.share, Look.BLUE, 9, 160), "good.from_share/%s:%d" % [good, _number(s)]), Kit.fixed(_cell(I18n.percent(s.share, 0), "good.from_share/%s:%d" % [good, _number(s)]), 50)]))
	section(Kit.t("eco.reserves"))
	for r in x.reserves:
		add(Kit.row([Kit.wide(_good_link(r)), _cell("%s / %s %s" % [I18n.num(r.weeks, 1), I18n.num(r.planned, 1), Kit.t("unit.weeks")], "good.reserve/" + str(r.id)), Panels.act("economy.reserve", {"good": r.id})]))
	add(Panels.act("economy.reserve"))

func _finance() -> void:
	var x: Variant = await get_data("economy.finance")
	if x == null:
		return
	_take(x)
	var c: Dictionary = x.central_bank
	section(Kit.t("eco.central_bank"))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.rate"), I18n.percent(c.policy_rate), Look.TEXT, "", "policy_rate"), Kit.stat(Kit.t("eco.real_rate"), I18n.percent(c.real_rate), Look.TEXT, "", "real_rate"), Kit.stat(Kit.t("eco.target"), I18n.percent(c.target), Look.TEXT, "", "inflation_target"), Kit.stat(Kit.t("eco.expected"), I18n.percent(c.expected_inflation), Look.score(-(c.expected_inflation - c.target) * 12), "", "expected_inflation"),
		Kit.stat(Kit.t("eco.independence"), I18n.percent(c.independence, 0), Look.TEXT, "", "policy.cb_independence"), Kit.stat(Kit.t("eco.fx_reserves"), _usd(c.reserves_usd), Look.TEXT, "", "reserves"),
	], 26))
	add(Kit.flow([Panels.act("economy.print_money"), Panels.act("economy.rescue_bank")], 6))
	var m: Dictionary = x.currency
	section(Kit.t("eco.currency"))
	add(Kit.flow([Kit.stat("1 USD", I18n.num(m.per_usd, 2) + " " + str(m.code), Look.TEXT, "", "fx"), Kit.stat(Kit.t("eco.weaker"), Kit.signed(m.change) + "%", Look.score(-m.change * 4), "", "fx_change"), Kit.stat(Kit.t("eco.capital_flow"), _usd(m.capital_inflow_usd), Look.score(signf(m.capital_inflow_usd) * 0.6), "", "capital_inflow")], 26))
	var b: Dictionary = x.bonds
	section(Kit.t("eco.bonds"))
	add(Kit.flow([Kit.stat(Kit.t("eco.debt"), _cash(b.debt), Look.TEXT, "", "debt"), Kit.stat(Kit.t("eco.debt_gdp"), I18n.percent(b.debt_gdp, 0), Look.score(-(b.debt_gdp - 0.6)), "", "debt_gdp"), Kit.stat(Kit.t("eco.yield"), I18n.percent(b.yield), Look.TEXT, "", "bond_yield"), Kit.stat(Kit.t("eco.spread"), I18n.percent(b.spread), Look.score(-b.spread * 15), "", "spread"), Kit.stat(Kit.t("eco.funding"), I18n.percent(b.funding, 0), Look.score(b.funding * 2 - 1.5), "", "funding")], 26))
	for h in b.holders:
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(h.name, 15)), Kit.bar(h.get("share", 0.0), Look.BLUE, 9, 200), Kit.fixed(Kit.number(I18n.percent(h.get("share", 0.0), 0)), 50)]), "holder/" + str(h.id)))
	var k: Dictionary = x.banks
	section(Kit.t("eco.banks"))
	add(Kit.meter(Kit.t("eco.bank_health"), clampf(k.health / 2.0, 0, 1), Look.GREEN if k.health > 1 else Look.RED, "", "bank_health"))
	add(Kit.meter(Kit.t("eco.panic"), k.panic, Look.RED, "", "panic"))
	add(Kit.flow([Kit.stat(Kit.t("eco.loans"), _cash(k.loans), Look.TEXT, "", "loans"), Kit.stat(Kit.t("eco.bad_loans"), I18n.percent(k.bad_share), Look.score(-(k.bad_share - 0.03) * 12), "", "bad_loans"), Kit.stat(Kit.t("eco.loan_rate"), I18n.percent(k.loan_rate), Look.TEXT, "", "loan_rate"), Kit.stat(Kit.t("eco.deposits"), _cash(k.deposits), Look.TEXT, "", "deposits")], 26))
	section(Kit.t("eco.stocks"))
	add(Kit.flow([Cards.attach(Kit.button(Kit.t("ui.exchange.open"), func() -> void: Game.open_panel.emit("exchange", {})), "stock_index")], 6))
	add(Kit.flow([Kit.stat(Kit.t("eco.index"), I18n.num(x.stocks.index * (100.0 if x.stocks.index < 20 else 1.0), 0), Look.TEXT, "", "stock_index"), Kit.stat(Kit.t("eco.value"), _cash(x.stocks.value), Look.TEXT, "", "stock_value")], 26))
	for f in x.stocks.top.slice(0, 8):
		var id := str(f.id) if str(f.id).begins_with("firm:") else "firm:%s" % f.id
		add(Kit.row([Kit.wide(_go("firms", "firm", id, f.name, id)), _cell(_cash(f.get("value", 0.0)), "firm.value", Look.TEXT, id)]))

func _logistics() -> void:
	var x: Variant = await get_data("economy.regions")
	if x == null:
		return
	add(Cards.attach(Kit.dim(Kit.t("eco.logistics.about")), "region.eff", "region:%d" % int(str(x.regions[0].id).trim_prefix("region:"))) if not x.regions.is_empty() else Kit.gap(0))
	add(Kit.flow(["transport", "power", "digital", "amenity", "housing"].map(func(l: String) -> Control: return Cards.attach(Kit.button(Kit.t("layer." + l), func() -> void: Game.show_layer(l)), "region." + l)), 6))
	add(Panels.act("economy.project"))
	var rows: Array = []
	for r in x.regions:
		var at := "region:%s" % str(r.id).trim_prefix("region:")
		var cells: Array = [Kit.entity(at, r.name)]
		for k in ["transport", "power", "digital", "amenity", "housing"]:
			cells.append(_cell(I18n.percent(r[k], 0), "region." + k, Look.score((r[k] - 0.7) * 2), at))
		cells.append(_cell(I18n.percent(r.unemployment, 0), "unemployment", Look.TEXT, at))
		cells.append(_cell(I18n.percent(r.damage, 0) if r.damage > 0.005 else "–", "region.damage", Look.RED, at))
		rows.append(cells)
	add(Kit.table([Kit.t("eco.region"), Kit.t("layer.transport"), Kit.t("layer.power"), Kit.t("layer.digital"), Kit.t("layer.amenity"), Kit.t("layer.housing"), Kit.t("eco.jobless"), Kit.t("layer.damage")], rows, [], ["", "region.transport", "region.power", "region.digital", "region.amenity", "region.housing", "unemployment", "region.damage"]))
	await _works()

func _works() -> void:
	var u: Variant = await get_data("economy.upkeep")
	if u == null:
		return
	section(Kit.t("eco.works"))
	add(Kit.dim(Kit.t("eco.works.about"), 15))
	var cover := float(u.paid) / maxf(float(u.need), 1e-9)
	add(Kit.flow([
		Kit.stat(Kit.t("eco.works.cover"), I18n.percent(cover, 0), Look.score(4.0 * (cover - 1.0)), "", "works.paid"),
		Kit.stat(Kit.t("eco.works.backlog"), I18n.percent(float(u.backlog), 1), Look.TEXT, "", "works.backlog"),
		Kit.stat(Kit.t("eco.works.freight"), I18n.percent(float(u.freight), 0), Look.score(-8.0 * (float(u.freight) - 1.0)), "", "works.freight"),
		Kit.stat(Kit.t("eco.works.dark"), I18n.num(float(u.dark_hours)), Look.score(-2.0 * (float(u.dark_hours) / maxf(float(u.dark_hours_start), 0.1) - 1.0)), "", "works.dark"),
		Kit.stat(Kit.t("eco.works.breakdowns"), I18n.num(float(u.breakdowns_year)), Look.TEXT, "", "works.breakdowns"),
	], 28))
	add(Cards.attach(Kit.dim(Kit.t("eco.works.share", {"n": I18n.percent(float(u.share), 0)}), 14), "policy.upkeep_share"))
	add(Kit.flow([Cards.skip(Kit.button(Kit.t("home.change"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "spending"})))], 6))
	var rows: Array = []
	for w in u.works:
		var topic := "works.condition/" + str(w.id)
		rows.append([Kit.term(str(w.name), topic, 15), Kit.number(I18n.percent(float(w.condition), 0), Look.score(5.0 * (float(w.condition) - float(w.condition_start))), 15, topic), Cards.skip(Kit.dim(I18n.percent(float(w.condition_start), 0), 15)), Kit.number(I18n.percent(float(w.ahead), 0), Look.score(5.0 * (float(w.ahead) - float(w.condition))), 15, "works.ahead/" + str(w.id)), Kit.number(I18n.percent(float(w.poor), 0), Look.TEXT, 15, "works.poor/" + str(w.id)), Kit.number(I18n.percent(float(w.backlog), 1), Look.TEXT, 15, "works.backlog/" + str(w.id))])
	add(Kit.table(["", Kit.t("eco.works.now"), Kit.t("eco.works.start"), Kit.t("eco.works.ahead"), Kit.t("eco.works.poor"), Kit.t("eco.works.backlog")], rows, [1.6, 0.8, 0.9, 0.9, 0.8, 1.0], ["", "works.condition", "works.condition", "works.ahead", "works.poor", "works.backlog"]))
	if u.breakdowns.is_empty():
		return
	section(Kit.t("eco.works.last"))
	for b in u.breakdowns:
		var at := "region:%s" % str(b.region).trim_prefix("region:")
		add(Kit.row([Cards.skip(Kit.fixed(Kit.dim(I18n.date(int(b.date)), 14), 110)), Kit.wide(Kit.entity(at, str(b.name), 15)), Kit.term(str(b.kind_name), "works.condition/" + str(b.kind), 14, Look.TEXT_DIM), Kit.text(Kit.t("eco.works.dead", {"n": I18n.num(float(b.dead))}) if float(b.dead) > 0.0 else "", 14, Look.RED)], 10))

func _shadow() -> void:
	var x: Variant = await get_data("economy.shadow")
	if x == null:
		return
	_take(x)
	if x.get("estimate", false):
		add(Cards.attach(Kit.dim(Kit.t("eco.estimate")), "shadow_share"))
	add(Kit.flow([
		Kit.stat(Kit.t("eco.shadow"), I18n.percent(x.share, 0), Look.TEXT, "", "shadow_share"), Kit.stat(Kit.t("eco.undeclared"), I18n.percent(x.undeclared_work, 0), Look.TEXT, "", "undeclared"), Kit.stat(Kit.t("eco.lost_taxes"), _cash(x.lost_taxes), Look.RED, "", "lost_taxes"), Kit.stat(Kit.t("eco.organized"), I18n.percent(x.organized, 0), Look.score(-x.organized * 2), "", "organized"),
	], 26))
	section(Kit.t("work.eyebrow"))
	add(Kit.flow([
		Kit.stat(Kit.t("work.informal"), I18n.percent(x.informal_work, 0), Look.TEXT, "", "informal_work"), Kit.stat(Kit.t("work.farms"), I18n.percent(x.own_farms, 0), Look.TEXT, "", "own_farms"), Kit.stat(Kit.t("work.trade"), I18n.percent(x.own_trade, 0), Look.TEXT, "", "own_trade"), Kit.stat(Kit.t("work.unrecorded"), _cash(x.unrecorded), Look.TEXT, "", "unrecorded"),
	], 26))
	section(Kit.t("eco.gangs"))
	for g in x.gangs:
		var own := "gang:%s" % str(g.id).trim_prefix("gang:")
		var c := Kit.col(4)
		c.add_child(Kit.row([Kit.wide(Kit.term(g.name, own, 18, Look.TEXT, Look.ui_bold)), Kit.term(", ".join(g.goods.map(func(y: Variant) -> String: return y.name if y is Dictionary else str(y))), "black_market", 14, Look.TEXT_DIM)]))
		c.add_child(Kit.meter(Kit.t("eco.influence"), g.influence, Look.AMBER, "", "gang.influence/%d" % Game.me(), own))
		c.add_child(Kit.meter(Kit.t("eco.power"), g.power, Look.RED, "", "gang.power/%d" % Game.me(), own))
		c.add_child(Kit.meter(Kit.t("eco.heat"), g.heat, Look.BLUE, "", "gang.heat/%d" % Game.me(), own))
		add(Kit.card(c))
	if x.has("markets"):
		section(Kit.t("eco.drugs"))
		var rows: Array = []
		for m in x.markets:
			rows.append([_good_link(m), _cell(_cash(m.street_value), "street_value/" + str(m.id)), _cell(_cash(m.exports), "drug_exports/" + str(m.id)), _cell(_cash(m.imports), "drug_imports/" + str(m.id))])
		add(Kit.table([Kit.t("eco.good"), Kit.t("eco.street"), Kit.t("eco.exports"), Kit.t("eco.imports")], rows, [], ["", "street_value", "drug_exports", "drug_imports"]))

func _crypto() -> void:
	var x: Variant = await get_data("economy.crypto")
	if x == null:
		return
	add(Kit.flow([Panels.act("economy.crypto_mine"), Panels.act("economy.crypto_trade"), Panels.act("people.steal_crypto") if not Game.action_def("people.steal_crypto").is_empty() else Kit.gap(0)], 6))
	for m in x.coins:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.term("%s  %s" % [m.name, m.code], "coin.price/" + str(m.code), 18, Look.TEXT, Look.ui_bold)), Kit.number(I18n.num(m.price, 2) + " USD", Look.TEXT, 19, "coin.price/" + str(m.code)), Kit.fixed(_cell(Kit.known(m.month_change, func(v: float) -> String: return Kit.signed(v) + "%", true), "coin.change/" + str(m.code), Look.score(m.month_change * 4) if m.month_change != null else Look.TEXT_DIM), 70)]))
		if m.history.size() > 1:
			var l := LineChart.new()
			l.custom_minimum_size.y = 110
			c.add_child(Cards.attach(l, "coin.price/" + str(m.code)))
			l.show_series({m.code: m.history}, Game.date() - m.history.size())
		c.add_child(Kit.flow([Kit.stat(Kit.t("eco.market_value"), _usd(m.market_usd), Look.TEXT, "", "coin.market/" + str(m.code)), Kit.stat(Kit.t("eco.trust"), I18n.percent(m.trust, 0), Look.TEXT, "", "coin.trust/" + str(m.code)), Kit.stat(Kit.t("eco.privacy"), I18n.percent(m.privacy, 0), Look.TEXT, "", "coin.privacy/" + str(m.code)), Kit.stat(Kit.t("eco.ours"), _usd(m.ours.usd) if m.get("ours") != null else "–", Look.TEXT, "", "coin.ours/" + str(m.code))], 24))
		for h in m.holders.slice(0, 5):
			c.add_child(Kit.row([Kit.wide(_nation(h)), _cell(_usd(h.get("usd", 0.0)), "coin.holder/%s:%s" % [m.code, h.id])]))
		add(Kit.card(c))
	section(Kit.t("eco.miners"))
	for h in x.miners.slice(0, 10):
		add(Kit.row([Kit.wide(_nation(h)), Cards.attach(Kit.bar(h.share, Look.AMBER, 9, 200), "coin.miner/%d" % _number(h)), Kit.fixed(_cell(I18n.num(h.twh, 1) + " TWh", "coin.miner/%d" % _number(h)), 90)]))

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
		Kit.stat(Kit.t("home.price"), _home(x.price), Look.TEXT, "", "home.price"), Kit.stat(Kit.t("home.year"), Kit.signed(year) + "%", Look.score(-absf(year) * 3 + 0.3), "", "home.year"), Kit.stat(Kit.t("home.income"), I18n.num(x.price_income, 1), Look.score((7.0 - x.price_income) * 0.2), "", "home.income"),
		Kit.stat(Kit.t("home.building"), I18n.num(x.building, 0), Look.TEXT, "", "home.building"), Kit.stat(Kit.t("home.finished"), I18n.num(x.finished_month, 1), Look.TEXT, "", "home.finished"), Kit.stat(Kit.t("home.owners"), I18n.percent(x.owners, 0), Look.TEXT, "", "home.owners"),
	], 26))
	if x.history.price.size() > 1:
		var l := LineChart.new()
		l.custom_minimum_size.y = 140
		add(Cards.attach(l, "home.price"))
		l.show_series({Kit.t("home.price"): x.history.price.map(func(v: float) -> float: return v * 100.0), Kit.t("home.real_price"): x.history.real_price.map(func(v: float) -> float: return v * 100.0)}, Game.date() - x.history.price.size())
	var k: Dictionary = x.market
	section(Kit.t("home.rents"))
	add(Kit.flow([
		Kit.stat(Kit.t("home.rent"), I18n.percent(x.rent_index, 0), Look.TEXT, "", "home.rent"), Kit.stat(Kit.t("home.asking"), Kit.signed(k.asking) + "%", Look.score(-float(k.asking) * 4), "", "home.asking"), Kit.stat(Kit.t("home.rent_income"), I18n.percent(k.rent_income, 0), Look.score((0.3 - k.rent_income) * 4), "", "home.rent_income"),
		Kit.stat(Kit.t("home.vacant"), I18n.percent(k.vacant, 1), Look.TEXT, "", "home.vacant"), Kit.stat(Kit.t("home.away"), I18n.num(k.away, 0), Look.TEXT, "", "home.away"), Kit.stat(Kit.t("home.crowded"), I18n.percent(k.crowded, 0), Look.TEXT, "", "home.crowded"),
		Kit.stat(Kit.t("home.doubled"), I18n.num(k.doubled, 1), Look.TEXT, "", "home.doubled"), Kit.stat(Kit.t("home.homeless"), I18n.num(k.homeless, 1), Look.TEXT, "", "home.homeless"), Kit.stat(Kit.t("home.leaving"), I18n.num(k.leaving_age, 1), Look.TEXT, "", "home.leaving"),
	], 26))
	if k.capped:
		add(Kit.dim(Kit.t("home.capped")))
		add(Kit.flow([
			Kit.stat(Kit.t("home.queue"), I18n.num(k.queue, 1), Look.RED, "", "home.queue"), Kit.stat(Kit.t("home.wait"), I18n.num(k.wait, 0), Look.RED, "", "home.wait"), Kit.stat(Kit.t("home.withdrawn"), I18n.num(k.withdrawn, 1), Look.RED, "", "home.withdrawn"),
			Kit.stat(Kit.t("home.repair"), I18n.percent(k.repair, 0), Look.TEXT, "", "home.repair"), Kit.stat(Kit.t("home.side"), _cash(k.side_money), Look.RED, "", "home.side"),
		], 26))
	var m: Dictionary = x.mortgages
	section(Kit.t("home.mortgages"))
	add(Kit.flow([Kit.stat(Kit.t("eco.debt"), _cash(m.debt), Look.TEXT, "", "home.mortgages"), Kit.stat(Kit.t("home.of_gdp"), I18n.percent(m.debt_gdp, 0), Look.TEXT, "", "home.mortgages_gdp"), Kit.stat(Kit.t("home.rate"), I18n.percent(m.average_rate), Look.TEXT, "", "home.rate"), Kit.stat(Kit.t("home.new"), _cash(m.new_month), Look.TEXT, "", "home.new"), Kit.stat(Kit.t("home.default"), I18n.percent(m.default_rate), Look.score(0.4 - m.default_rate * 20), "", "home.default"), Kit.stat(Kit.t("home.fixed"), I18n.percent(m.fixed_share, 0), Look.TEXT, "", "home.fixed")], 26))
	section(Kit.t("home.tools"))
	for t in x.tools:
		add(Cards.attach(Kit.row([Kit.wide(Kit.text(t.name, 15)), Kit.number(str(t.get("shown", I18n.percent(t.value, 1))))]), "policy." + str(t.id)))
	add(Kit.flow([Cards.skip(Kit.button(Kit.t("home.change"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "finance"}))), Panels.act("economy.project", {"kind": "housing"})], 6))
	var rows: Array = []
	for r in x.regions:
		var at := "region:%s" % str(r.id).trim_prefix("region:")
		rows.append([Kit.entity(at, r.name), _cell(_home(r.price), "home.price", Look.TEXT, at), _cell(Kit.signed(r.price_change) + "%", "home.year", Look.score(-absf(r.price_change) * 3 + 0.3), at), _cell(I18n.num(r.price_income, 1), "home.income", Look.TEXT, at), _cell(I18n.num(r.building, 1), "home.building", Look.TEXT, at), _cell(I18n.percent(r.vacant, 1), "home.vacant", Look.TEXT, at), _cell(Kit.signed(r.asking) + "%", "home.asking", Look.score(-float(r.asking) * 4), at), _cell(I18n.percent(r.crowded, 0), "home.crowded", Look.TEXT, at)])
	add(Kit.table([Kit.t("eco.region"), Kit.t("home.price"), Kit.t("home.year"), Kit.t("home.income"), Kit.t("home.building"), Kit.t("home.vacant"), Kit.t("home.asking"), Kit.t("home.crowded")], rows, [], ["", "home.price", "home.year", "home.income", "home.building", "home.vacant", "home.asking", "home.crowded"]))
