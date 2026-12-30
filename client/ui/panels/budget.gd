extends PanelBase

var _money := {"code": "USD", "per_unit": 1.0}

func title() -> String:
	return Kit.t("panel.budget")

func tabs() -> Array:
	return ["revenue", "taxes", "spending", "bank", "currency", "build"]

func _cash(x: float) -> String:
	return I18n.money(x * float(_money.per_unit), _money.code)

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
			c.add_child(Kit.row([Kit.wide(Kit.term(p.name, "project." + str(p.kind), 17, Look.TEXT, Look.ui_bold)), Kit.entity("region:%d" % int(str(place.id if place is Dictionary else place).trim_prefix("region:")), Game.region_name(int(str(place.id if place is Dictionary else place).trim_prefix("region:"))))]))
			c.add_child(Kit.row([Cards.attach(Kit.bar(p.progress, Look.GREEN, 10, 260), "project.progress/%d" % int(p.index)), Kit.number(I18n.percent(p.progress, 0), Look.TEXT, 16, "project.progress/%d" % int(p.index)), Kit.fill(), Kit.term("%s / %s" % [_cash(p.spent), _cash(p.cost)], "project.cost/%d" % int(p.index), 15, Look.TEXT_DIM)]))
			var line := Kit.row([])
			if p.get("contractor") is Dictionary and p.contractor.get("name") != null:
				line.add_child(Kit.wide(Kit.term(Kit.t("eco.contractor") + ": " + str(p.contractor.name), str(p.contractor.id), 14, Look.TEXT_DIM)))
			else:
				line.add_child(Kit.fill())
			if part == "active":
				line.add_child(Kit.term(Kit.t("eco.months_left", {"n": I18n.num(p.months_left, 0)}), "project.progress/%d" % int(p.index), 14, Look.TEXT_DIM))
				line.add_child(Panels.act("economy.cancel_project", {"project": p.index}))
			elif p.get("cancelled", false):
				line.add_child(Kit.text(Kit.t("eco.cancelled"), 14, Look.RED))
			c.add_child(line)
			add(Kit.card(c))

func _usd(x: float) -> String:
	return I18n.money(x, "USD")
