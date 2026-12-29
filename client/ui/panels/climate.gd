extends PanelBase

func title() -> String:
	return Kit.t("panel.climate")

func tabs() -> Array:
	return ["disasters", "forecast", "preparedness", "world_disasters"]

func fill(t: String) -> void:
	match t:
		"disasters": await _disasters(Game.me())
		"forecast": await _forecast()
		"preparedness": await _preparedness()
		"world_disasters": await _disasters(-1)

func _disasters(c: int) -> void:
	var d: Variant = await get_data("climate.disasters", {"country": c} if c >= 0 else {"country": null})
	if d == null:
		return
	var at := "" if c >= 0 else "/world"
	add(Kit.flow([
		Kit.stat(Kit.t("ui.climate.active"), str(int(d.count.active)), Look.RED if d.count.active > 0 else Look.TEXT, "", "disasters_active" + at),
		Kit.stat(Kit.t("ui.climate.this_year"), str(int(d.year.disasters)), Look.TEXT, "", "disasters_year" + at),
		Kit.stat(Kit.t("ui.climate.dead_year"), I18n.num(d.year.dead), Look.TEXT, "", "disaster_deaths_year" + at),
		Kit.stat(Kit.t("ui.climate.loss_year"), I18n.money(d.year.loss_usd, "USD"), Look.TEXT, "", "disaster_losses_year" + at),
	], 26))
	if d.active.is_empty():
		add(Kit.dim(Kit.t("ui.climate.calm"), 15))
	for x in d.active:
		add(_card(x, c >= 0 or _place(x.country) == Game.me()))
	if not d.ended.is_empty():
		section(Kit.t("ui.climate.past"))
		for x in d.ended.slice(0, 20):
			add(Cards.attach(Kit.row([Panels.swatch(_place(x.country), 21), Kit.wide(Kit.para(x.title, 15)), Kit.number(Kit.t("ui.climate.dead_n", {"n": I18n.num(x.dead)}), Look.TEXT_DIM, 14), Kit.number(I18n.date(int(x.started)), Look.TEXT_DIM, 14)]), "disaster_dead/%d" % int(x.id), str(x.country)))

func _place(e: Variant) -> int:
	return int(str(e).get_slice(":", 1))

func _card(x: Dictionary, ours: bool) -> Control:
	var where := _place(x.country)
	var c := Kit.col(7)
	var id := int(x.id)
	var land := str(x.country)
	c.add_child(Kit.row([Panels.swatch(where, 24), Cards.attach(Kit.para(x.title, 18, Look.TEXT, Look.serif_bold), "disaster_force/%d" % id, land), Kit.number(I18n.date(int(x.started)), Look.TEXT_DIM, 14)]))
	c.add_child(Kit.meter(Kit.t("ui.climate.force"), x.force, Look.RED, "", "disaster_force/%d" % id, land))
	c.add_child(Kit.flow([
		Kit.stat(Kit.t("ui.climate.dead"), I18n.num(x.dead), Look.RED if x.dead > 0 else Look.TEXT, "", "disaster_dead/%d" % id, land),
		Kit.stat(Kit.t("ui.climate.displaced"), I18n.num(x.displaced), Look.TEXT, "", "disaster_displaced/%d" % id, land),
		Kit.stat(Kit.t("ui.climate.loss"), I18n.local(x.loss, where), Look.TEXT, "", "disaster_loss/%d" % id, land),
	], 26))
	var sites: Array = x.sites
	for s in sites.slice(0, 5):
		c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.link(s.name, _region.bind(s.region), 15), str(s.region))), Cards.attach(Kit.bar(s.force, Look.RED), "disaster_force/%d:%s" % [id, str(s.region).get_slice(":", 1)], land), Cards.attach(Kit.number(I18n.num(s.dead), Look.TEXT_DIM, 14), "disaster_dead/%d:%s" % [id, str(s.region).get_slice(":", 1)], land)]))
	if sites.size() > 5:
		c.add_child(Cards.skip(Kit.dim(Kit.t("ui.climate.more_regions", {"n": sites.size() - 5}))))
	var offers: Array = x.aid.filter(func(a: Dictionary) -> bool: return not a.accepted)
	var sent := 0.0
	for a in x.aid:
		if a.accepted:
			sent += a.ours
	if sent > 0.0:
		c.add_child(Cards.skip(Kit.dim(Kit.t("ui.climate.aid_got", {"n": x.aid.size() - offers.size(), "amount": I18n.local(sent, where)}))))
	if ours and Game.can_act():
		for a in offers:
			var from := _place(a.from)
			c.add_child(Kit.row([Kit.wide(Panels.country(from, 15)), Kit.number(I18n.local(a.ours, where)),
				Panels.act("climate.answer", {"disaster": x.id, "country": from, "accept": true}, Kit.t("ui.climate.accept")),
				Panels.act("climate.answer", {"disaster": x.id, "country": from, "accept": false}, Kit.t("ui.climate.refuse"))]))
	if Game.can_act():
		if x.get("decisions") is Array and not x.decisions.is_empty():
			c.add_child(_decisions(x.decisions))
		elif where != Game.me() and x.active:
			c.add_child(Kit.flow([Panels.act("climate.aid", {"disaster": x.id})]))
	return Kit.card(c)

func _region(r: String) -> void:
	Game.open_panel.emit("region", {"region": int(r.get_slice(":", 1))})

func _decisions(list: Array) -> Control:
	var f := Kit.flow([], 6)
	for d in list:
		var label: String = d.name
		if d.params.has("tone"):
			label += ": " + I18n.t("choice.message.tone." + str(d.params.tone))
		elif d.action == "climate.quarantine":
			label += ": " + I18n.percent(float(d.params.level), 0)
		var b := Panels.act(d.action, d.params, label)
		if d.blocked != null:
			b.disabled = true
			b.tooltip_text = I18n.error(str(d.blocked))
		elif d.preview != null:
			var cost: Dictionary = d.preview.cost
			var parts: Array = [Game.action_text(d.action, true)]
			if cost.money > 0:
				parts.append(Kit.t("ui.climate.costs", {"amount": I18n.local(cost.money)}))
			b.tooltip_text = "\n".join(parts)
		f.add_child(b)
	return f

func _forecast() -> void:
	var d: Variant = await get_data("climate.forecast")
	if d == null:
		return
	add(Kit.meter(Kit.t("ui.climate.quality"), d.quality, Look.BLUE, "", "forecast_quality"))
	section(Kit.t("ui.climate.warnings"))
	if d.warnings.is_empty():
		add(Kit.dim(Kit.t("ui.climate.no_warnings"), 15))
	for w in d.warnings.slice(0, 12):
		var c := Kit.col(6)
		var what := "%s:%s" % [str(w.region).get_slice(":", 1), w.kind]
		c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.text(str(w.kind_name).left(1).to_upper() + str(w.kind_name).substr(1), 17, Look.TEXT, Look.ui_bold), "warning_chance/" + what)), Cards.attach(Kit.link(w.name, _region.bind(w.region), 15), str(w.region)), Kit.number(I18n.date(int(w.date)), Look.TEXT_DIM, 14)]))
		c.add_child(Kit.meter(Kit.t("ui.climate.chance"), w.chance, Look.AMBER, "", "warning_chance/" + what))
		c.add_child(Kit.meter(Kit.t("ui.climate.force"), w.force, Look.RED, "", "warning_force/" + what))
		if Game.can_act() and not w.decisions.is_empty():
			c.add_child(_decisions(w.decisions))
		add(Kit.card(c))
	section(Kit.t("ui.climate.outlook"))
	var rows: Array = []
	for r in d.regions:
		if r.months.is_empty():
			continue
		var m: Dictionary = r.months[0]
		var here := str(r.region)
		rows.append([Cards.attach(Kit.link(r.name, _region.bind(r.region), 15), here), Cards.attach(Kit.number("%s ± %s °C" % [I18n.num(m.temp), I18n.num(m.temp_error)]), "region.temp_next", here), Cards.attach(Kit.number(I18n.percent(m.rain, 0)), "region.rain_next", here), Cards.attach(Kit.number(I18n.percent(r.drought, 0), Look.RED if r.drought > 0.4 else Look.TEXT), "region.drought", here), Cards.attach(Kit.number(I18n.percent(r.crops, 0), Look.RED if r.crops < 0.85 else Look.TEXT), "region.crop_weather", here)])
	add(Kit.table([Kit.t("ui.region"), Kit.t("ui.climate.next_month"), Kit.t("ui.climate.rain_norm"), Kit.t("climate.layer.drought"), Kit.t("climate.layer.crops")], rows, [2.0, 1.4, 1.0, 1.0, 1.0], ["", "region.temp_next", "region.rain_next", "region.drought", "region.crop_weather"]))

func _preparedness() -> void:
	var d: Variant = await get_data("climate.preparedness")
	if d == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.climate.harvest"), I18n.percent(d.harvest, 0), Look.RED if d.harvest < 0.9 else Look.TEXT, "", "harvest_outlook"),
		Kit.stat(Kit.t("ui.climate.yearly"), I18n.local(d.yearly_cost), Look.TEXT, "", "climate_spending"),
		Kit.stat(Kit.t("ui.climate.trust"), I18n.percent(d.trust, 0), Look.TEXT, "", "disaster_trust"),
	], 26))
	for k in d.kinds:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.text(str(k.name).left(1).to_upper() + str(k.name).substr(1), 17, Look.TEXT, Look.ui_bold), "protection/" + str(k.kind))), Cards.attach(Kit.number(Kit.t("ui.climate.monthly", {"amount": I18n.local(k.monthly)}), Look.TEXT_DIM, 14), "protection/" + str(k.kind))]))
		c.add_child(Kit.dim(k.about, 14))
		c.add_child(Kit.meter(Kit.t("ui.climate.level"), k.level, Look.BLUE, "", "protection/" + str(k.kind)))
		if k.risk != null:
			c.add_child(Kit.meter(Kit.t("climate.layer.hazard"), k.risk, Look.RED, "", "hazard_risk/" + str(k.kind)))
		if Game.can_act():
			c.add_child(Kit.flow([Panels.act("climate.prepare", {"kind": k.kind, "level": minf(k.goal + 0.2, 1.0)}, Kit.t("ui.climate.invest"))]))
		add(Kit.card(c))
	if not d.food_reserves.is_empty():
		section(Kit.t("ui.climate.food"))
		for g in d.food_reserves:
			add(Cards.attach(Kit.row([Kit.wide(Kit.text(g.name)), Kit.number(Kit.t("ui.climate.weeks", {"n": I18n.num(g.weeks, 1)}))]), "good.reserve/" + str(g.id)))
