extends PanelBase

var _money := {"code": "USD", "per_unit": 1.0}

func title() -> String:
	return Kit.t("panel.budget")

func tabs() -> Array:
	return ["revenue", "taxes", "spending", "build"]

func fill(t: String) -> void:
	match t:
		"revenue": await _budget()
		"taxes", "spending": await _policies(t)
		"build": await _build()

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
