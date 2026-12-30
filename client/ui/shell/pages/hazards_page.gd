class_name HazardsPage
extends RefCounted

const CARDS := 8
const LINES := 24
const SITE := 220.0

static func fill(p: PanelBase, c: int) -> void:
	var d: Variant = await p.get_data("climate.disasters", {"country": c} if c >= 0 else {"country": null})
	if d == null:
		return
	var n := int(d.count.active)
	var at := "" if c >= 0 else "/world"
	var who := "" if c < 0 or c == Game.me() else "country:%d" % c
	p.add(Cards.attach(Poster.lead(str(n), I18n.count("shell.hazards.lead" if c >= 0 else "shell.hazards.lead.world", n), Trend.way("climate/disasters") if c >= 0 else 0, -1), "disasters_active" + at, who))
	p.add(Poster.facts([
		Cards.attach(Poster.fact(str(int(d.year.disasters)), Kit.t("ui.climate.this_year")), "disasters_year" + at, who),
		Cards.attach(Poster.fact(I18n.num(d.year.dead), Kit.t("ui.climate.dead_year")), "disaster_deaths_year" + at, who),
		Cards.attach(Poster.fact(I18n.money(d.year.loss_usd, "USD"), Kit.t("ui.climate.loss_year")), "disaster_losses_year" + at, who),
	], 3))
	if d.active.is_empty():
		p.add(Kit.para(Kit.t("ui.climate.calm"), 15))
	else:
		p.section(Kit.t("shell.hazards.now"))
	var active: Array = d.active.duplicate()
	if c < 0:
		active.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.importance) > float(b.importance))
	for x in active.slice(0, CARDS):
		p.add(_card(p, x, c >= 0 or p._place(x.country) == Game.me()))
	for x in active.slice(CARDS, CARDS + LINES):
		p.add(_line(p, x))
	if active.size() > CARDS + LINES:
		p.add(Poster.note(Kit.t("shell.hazards.more", {"n": active.size() - CARDS - LINES})))
	if not d.ended.is_empty():
		p.section(Kit.t("ui.climate.past"))
		for x in d.ended.slice(0, 20):
			p.add(_line(p, x))

static func _line(p: PanelBase, x: Dictionary) -> Control:
	return Cards.attach(Kit.row([Matter._wide(Sign.of(Emblems.of(Emblems.DISASTERS, x.kind), 24, Look.TEXT if x.active else Look.TEXT_DIM)), Panels.swatch(p._place(x.country), 21), Kit.wide(Kit.para(x.title, 15)), Kit.fixed(Kit.number(Kit.t("ui.climate.dead_n", {"n": I18n.num(x.dead)}), Look.TEXT, 13), 104), Kit.fixed(Kit.number(I18n.date(int(x.started)), Look.TEXT_DIM, 13), 104)], 12), "disaster_dead/%d" % int(x.id), str(x.country))

static func _card(p: PanelBase, x: Dictionary, ours: bool) -> Control:
	var where: int = p._place(x.country)
	var c := Kit.col(10)
	var id := int(x.id)
	var land := str(x.country)
	var words := Kit.col(0)
	words.add_child(Cards.attach(Kit.para(x.title, 18, Look.TEXT, Look.hero), "disaster_force/%d" % id, land))
	words.add_child(Kit.row([Panels.swatch(where, 21), Kit.text(I18n.date(int(x.started)), 13, Look.TEXT_DIM)], 8))
	c.add_child(Kit.row([Matter._wide(Sign.of(Emblems.of(Emblems.DISASTERS, x.kind), 48, Look.fill(Look.RED))), Kit.wide(words)], 14))
	c.add_child(Cards.attach(Poster.share(Poster.capital(Kit.t("ui.climate.force")), x.force, Look.fill(Look.RED)), "disaster_force/%d" % id, land))
	for y: Array in [["ui.climate.dead", "grave", float(x.dead), "disaster_dead"], ["ui.climate.displaced", "refugee", float(x.displaced), "disaster_displaced"]]:
		if y[2] < 0.5:
			continue
		var unit := Poster.unit(y[2], 10)
		c.add_child(Cards.attach(Poster.line(Poster.capital(Kit.t(y[0])), Kit.row([Kit.wide(Count.of([[y[1], Look.TEXT, y[2] / unit]], 24.0, 26.0)), Kit.text(Kit.t("shell.hazards.unit", {"n": _many(unit)}), 13, Look.TEXT_DIM)], 8), _many(y[2])), "%s/%d" % [y[3], id], land))
	if float(x.loss) >= 0.05:
		c.add_child(Cards.attach(Kit.row([Kit.wide(Kit.text(Poster.capital(Kit.t("ui.climate.loss")), 15)), Kit.number(I18n.local(x.loss, where), Look.TEXT, 18)]), "disaster_loss/%d" % id, land))
	var sites: Array = x.sites
	if sites.size() > 1:
		for s in sites.slice(0, 5):
			c.add_child(Kit.row([_site(p, s), Cards.attach(Kit.wide(Poster.level(s.force, Look.TEXT_DIM)), "disaster_force/%d:%s" % [id, str(s.region).get_slice(":", 1)], land), Cards.attach(Kit.fixed(Kit.number(I18n.num(s.dead), Look.TEXT_DIM, 15), Poster.VALUE), "disaster_dead/%d:%s" % [id, str(s.region).get_slice(":", 1)], land)], 12))
	if sites.size() > 5:
		c.add_child(Poster.note(Kit.t("ui.climate.more_regions", {"n": sites.size() - 5})))
	var offers: Array = x.aid.filter(func(a: Dictionary) -> bool: return not a.accepted)
	var sent := 0.0
	for a in x.aid:
		if a.accepted:
			sent += a.ours
	if sent > 0.0:
		c.add_child(Cards.skip(Kit.dim(Kit.t("ui.climate.aid_got", {"n": x.aid.size() - offers.size(), "amount": I18n.local(sent, where)}), 13)))
	if ours and Game.can_act():
		for a in offers:
			var from: int = p._place(a.from)
			c.add_child(Kit.row([Kit.wide(Panels.country(from, 15)), Cards.skip(Kit.number(I18n.local(a.ours, where), Look.TEXT, 15)), Panels.act("climate.answer", {"disaster": x.id, "country": from, "accept": true}, Kit.t("ui.climate.accept")), Panels.act("climate.answer", {"disaster": x.id, "country": from, "accept": false}, Kit.t("ui.climate.refuse"))]))
	if Game.can_act():
		if x.get("decisions") is Array and not x.decisions.is_empty():
			c.add_child(p._decisions(x.decisions))
		elif where != Game.me() and x.active:
			c.add_child(Poster.actions([Panels.act("climate.aid", {"disaster": x.id})]))
	return Kit.card(c)

static func _many(n: float) -> String:
	return Poster.short(n / 1000.0) if n >= 10000.0 else I18n.num(n)

static func _site(p: PanelBase, s: Dictionary) -> Control:
	var b := Kit.link(s.name, p._region.bind(s.region), 15)
	b.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	b.custom_minimum_size.x = SITE
	return Cards.attach(b, str(s.region))

static func forecast(p: PanelBase) -> void:
	var d: Variant = await p.get_data("climate.forecast")
	if d == null:
		return
	var ink := Book.ink("society")
	p.add(Cards.skip(Poster.lead(str(d.warnings.size()), I18n.count("shell.forecast.lead", d.warnings.size()), Trend.way("climate/forecast"), -1)))
	p.add(Poster.share(Poster.capital(Kit.t("ui.climate.quality")), d.quality, ink, "forecast_quality"))
	p.section(Kit.t("ui.climate.warnings"))
	if d.warnings.is_empty():
		p.add(Kit.para(Kit.t("ui.climate.no_warnings"), 15))
	for w in d.warnings.slice(0, 12):
		var c := Kit.col(8)
		var what := "%s:%s" % [str(w.region).get_slice(":", 1), w.kind]
		var words := Kit.col(0)
		words.add_child(Cards.attach(Kit.text(Poster.capital(str(w.kind_name)), 18, Look.TEXT, Look.hero), "warning_chance/" + what))
		words.add_child(Kit.row([Cards.attach(Kit.link(w.name, p._region.bind(w.region), 15), str(w.region)), Kit.text(I18n.date(int(w.date)), 15, Look.TEXT_DIM)], 10))
		c.add_child(Kit.row([Matter._wide(Sign.of(Emblems.of(Emblems.DISASTERS, w.kind), 40, ink)), Kit.wide(words)], 14))
		c.add_child(Poster.share(Kit.t("shell.forecast.chance"), w.chance, ink, "warning_chance/" + what))
		c.add_child(Poster.share(Poster.capital(Kit.t("ui.climate.force")), w.force, Look.fill(Look.RED), "warning_force/" + what))
		if Game.can_act() and not w.decisions.is_empty():
			c.add_child(p._decisions(w.decisions))
		p.add(Kit.card(c))
	_heat(p, d.heat)
	p.section(Kit.t("ui.climate.outlook"))
	var rows: Array = []
	for r in d.regions:
		if r.months.is_empty():
			continue
		var m: Dictionary = r.months[0]
		var warm := float(m.temp) - float(m.temp_norm)
		var here := str(r.region)
		rows.append([Cards.attach(Kit.link(r.name, p._region.bind(r.region), 15), str(r.region)), Cards.attach(Poster.cell("%s ± %s" % [I18n.num(m.temp), I18n.num(m.temp_error)]), "region.temp_next", here), Cards.attach(Poster.cell(Kit.signed(warm, false), Look.TEXT if absf(warm) >= 1.0 else Look.TEXT_DIM), "region.temp_next", here), Cards.attach(Poster.cell(I18n.percent(m.rain, 0)), "region.rain_next", here), Cards.attach(Poster.level(r.drought, Look.fill(Look.RED) if float(r.drought) > 0.4 else Look.TEXT_DIM), "region.drought", here), Cards.attach(Poster.cell(I18n.percent(r.crops, 0), Look.RED if float(r.crops) < 0.85 else Look.TEXT), "region.crop_weather", here)])
	p.add(Kit.table([Kit.t("ui.region"), Kit.t("shell.forecast.temp"), Kit.t("shell.forecast.norm"), Kit.t("shell.forecast.rain"), Kit.t("climate.layer.drought"), Kit.t("climate.layer.crops")], rows, [1.7, 1.0, 0.9, 0.9, 1.0, 0.9], ["", "region.temp_next", "region.temp_next", "region.rain_next", "region.drought", "region.crop_weather"]))
	p.add(Poster.note(Kit.t("shell.forecast.about")))

static func _heat(p: PanelBase, hot: Dictionary) -> void:
	p.section(Kit.t("ui.heat.title"))
	p.add(Poster.facts([
		Poster.fact(Kit.signed(hot.days, false), Poster.capital(Kit.t("ui.heat.days")), "heat.days"),
		Poster.fact(I18n.num(hot.dead), Poster.capital(Kit.t("ui.heat.dead")), "heat.dead"),
		Poster.fact(I18n.percent(hot.hours), Poster.capital(Kit.t("ui.heat.hours")), "heat.hours"),
		Poster.fact(Kit.signed(hot.lost) + "%", Poster.capital(Kit.t("ui.heat.lost")), "heat.lost"),
	], 4))
	p.add(Poster.facts([
		Poster.fact(Kit.signed(hot.grain - 1.0) + "%", Poster.capital(Kit.t("ui.heat.grain")), "heat.grain"),
		Poster.fact(Kit.signed(hot.rice - 1.0) + "%", Poster.capital(Kit.t("ui.heat.rice")), "heat.rice"),
		Poster.fact(Kit.signed(hot.garden - 1.0) + "%", Poster.capital(Kit.t("ui.heat.garden")), "heat.garden"),
	], 3))

static func preparedness(p: PanelBase) -> void:
	var d: Variant = await p.get_data("climate.preparedness")
	if d == null:
		return
	var ink := Book.ink("society")
	var level := 0.0
	for k in d.kinds:
		level += float(k.level) / d.kinds.size()
	p.add(Poster.lead(I18n.percent(level, 0), Kit.t("shell.prepared.lead"), Trend.way("climate/preparedness", 0.005), 1, "preparedness"))
	p.add(Poster.facts([
		Poster.fact(I18n.percent(d.harvest, 0), Kit.t("ui.climate.harvest"), "harvest_outlook"),
		Poster.fact(I18n.local(d.yearly_cost), Kit.t("ui.climate.yearly"), "climate_spending"),
		Poster.fact(I18n.percent(d.trust, 0), Kit.t("ui.climate.trust"), "disaster_trust"),
	], 3))
	p.section(Kit.t("shell.prepared.kinds"))
	for k in d.kinds:
		var c := Kit.col(8)
		var words := Kit.col(0)
		words.add_child(Cards.attach(Kit.text(Poster.capital(str(k.name)), 18, Look.TEXT, Look.hero), "protection/" + str(k.kind)))
		words.add_child(Kit.para(k.about, 13, Look.TEXT_DIM))
		var head := Kit.row([Matter._wide(Sign.of(Emblems.of(Emblems.DEFENCES, k.kind, "shield"), 40, ink)), Kit.wide(words)], 14)
		if Game.can_act():
			head.add_child(Poster.top(Panels.act("climate.prepare", {"kind": k.kind, "level": minf(k.goal + 0.2, 1.0)}, Kit.t("ui.climate.invest"))))
		c.add_child(head)
		c.add_child(Cards.attach(Poster.line(Poster.capital(Kit.t("ui.climate.level")), Poster.level(k.level, ink, float(k.goal) if float(k.goal) > float(k.level) + 0.005 else NAN), I18n.percent(k.level, 0)), "protection/" + str(k.kind)))
		if k.risk != null:
			c.add_child(Poster.share(Poster.capital(Kit.t("climate.layer.hazard")), k.risk, Look.fill(Look.RED), "hazard_risk/" + str(k.kind)))
		if float(k.monthly) > 0.0:
			c.add_child(Cards.attach(Kit.dim(Kit.t("ui.climate.monthly", {"amount": I18n.local(k.monthly)}), 13), "protection/" + str(k.kind)))
		p.add(Kit.card(c))
	if not d.food_reserves.is_empty():
		p.section(Kit.t("ui.climate.food"))
		for g in d.food_reserves:
			p.add(Cards.attach(Poster.line(Poster.capital(str(g.name)), Count.of([["leaf", Look.TEXT, minf(float(g.weeks), 26.0)]], 20.0, 20.0), Kit.t("shell.prepared.weeks", {"n": I18n.num(g.weeks, 1)})), "good.reserve/" + str(g.id)))
		p.add(Poster.note(Kit.t("shell.prepared.weeks.about")))
