extends PanelBase

const Land := preload("res://ui/panels/land.gd")

func _id() -> int:
	return int(args.region) if args.has("region") else maxi(0, Game.defs.regions.find_custom(func(r: Dictionary) -> bool: return r.iso3 == Game.defs.countries[Game.me()].iso3))

func title() -> String:
	return Game.region_name(_id())

func fill(_t: String) -> void:
	var r: Variant = await get_data("world.region", {"region": _id()})
	if r == null:
		return
	var owner := int(r.country)
	add(Panels.country(owner, 17))
	if r.occupied_by != null:
		add(Kit.row([Kit.text(Kit.t("ui.occupied"), 15, Look.RED), Panels.country(int(r.occupied_by))]))
	add(Kit.flow([
		Kit.stat(Kit.t("metric.population"), I18n.num(r.population / 1e3, 2) + " " + Kit.t("unit.million")),
		Kit.stat(Kit.t("metric.gdp"), I18n.money(r.gdp_usd, "USD")),
	], 26))
	for k in ["transport", "power", "digital", "amenity", "housing"]:
		add(Kit.meter(Kit.t("layer." + k), clampf(r[k], 0, 1)))
	if r.unrest > 0.02:
		add(Kit.meter(Kit.t("layer.unrest"), r.unrest, Look.RED))
	if r.damage > 0.01:
		add(Kit.meter(Kit.t("layer.damage"), r.damage, Look.RED))
	await Land.region(self, _id())
	await _weather()
	section(Kit.t("tab.groups"))
	for g in r.groups:
		if g.size <= 0:
			continue
		var line := Kit.row([Kit.wide(Kit.text(I18n.t("group." + g.kind), 15)), Kit.bar(g.approval, Look.GREEN if g.approval > 0.45 else Look.RED), Kit.number(I18n.percent(g.approval, 0))])
		line.tooltip_text = "%s %s" % [Kit.t("ui.radicalism"), I18n.percent(g.radicalism, 0)]
		add(line)
	if Game.can_act():
		var f := Kit.flow([], 6)
		var army: Variant = await get_data("nations.military", {"country": Game.me()})
		var armed: bool = army != null and int(army.get("nukes", 0)) > 0
		for d in Game.defs.actions:
			if d.editor or d.id in Land.ALL or d.id == "nations.nuclear_strike" and (owner == Game.me() or not armed):
				continue
			for p in d.params:
				if p.type == "region" and not p.optional:
					var home: bool = str(d.id).begins_with("economy") or str(d.id).begins_with("society")
					if home == (owner == Game.me()):
						f.add_child(Panels.act(d.id, {p.id: _id()}))
		add(f)

func _weather() -> void:
	var w: Variant = await get_data("climate.region", {"region": "region:%d" % _id()})
	if w == null:
		return
	section(Kit.t("ui.climate.weather"))
	add(Kit.flow([
		Kit.stat(Kit.t("climate.layer.temp"), "%s °C" % I18n.num(w.weather.temp, 1), Look.TEXT, Kit.t("ui.climate.norm", {"n": "%s °C" % I18n.num(w.weather.temp_norm, 1)})),
		Kit.stat(Kit.t("climate.layer.rain"), "%s mm" % I18n.num(w.weather.rain_mm), Look.TEXT, Kit.t("ui.climate.norm", {"n": "%s mm" % I18n.num(w.weather.rain_norm_mm)})),
		Kit.stat(Kit.t("climate.layer.drought"), I18n.percent(maxf(w.weather.drought, 0.0), 0), Look.RED if w.weather.drought > 0.4 else Look.TEXT),
		Kit.stat(Kit.t("climate.layer.crops"), I18n.percent(w.effects.crops, 0), Look.RED if w.effects.crops < 0.85 else Look.TEXT),
	], 22))
	for h in w.hazards:
		if h.value > 0.15:
			add(Kit.meter(str(h.name).left(1).to_upper() + str(h.name).substr(1), h.value, Look.RED))
