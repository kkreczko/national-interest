class_name BorderPage
extends RefCounted

const LANES := {"people": "man", "goods": "wagon", "transit": "road", "pipes": "drop", "ports": "ship", "air": "plane"}
const Old := preload("res://ui/panels/crossings.gd")

static func _field(level: String, lane: String) -> Dictionary:
	var k: float = Old.SEVERITY.get(level, 0.0)
	var topic := "border_rule." + lane
	if k <= 0.0:
		return {"topic": topic, "tone": Look.NIGHT_RULE}
	if k >= 1.0:
		return {"topic": topic, "tone": Look.fill(Look.RED), "sign": "close", "ink": Look.OVER}
	return {"topic": topic, "tone": Look.TEXT_DIM, "sign": "minus", "ink": Look.OVER}

static func crossings(p: PanelBase) -> void:
	var d: Variant = await p.get_data("nations.borders")
	if d == null:
		return
	var moves: Array = [Kit.on_map(Kit.t("ui.on_map"), "borders")]
	if Game.can_act():
		moves = [Panels.act("nations.border"), Panels.act("nations.transit", {}, Kit.t("cross.all_transit")), Panels.act("nations.pipeline", {}, Kit.t("cross.pipes")), Panels.act("nations.closure", {}, Kit.t("cross.sky"))] + moves
	p.add(Poster.actions(moves))
	var running: Array = d.blockades.filter(func(b: Dictionary) -> bool: return b.ended == null)
	if not running.is_empty():
		p.section(Kit.t("cross.blockades"))
		for b in running:
			p.add(_blockade(b))
	p.section(Kit.t("cross.neighbours"))
	if d.neighbours.is_empty():
		p.add(Poster.note(Kit.t("cross.none")))
	else:
		p.add(_rules(d.neighbours))
		p.add(_legend())
	_orders(p, "cross.against", "cross.clear", d.against, false)
	_orders(p, "cross.orders", "cross.free", d.orders, true)
	_traffic(p, d.neighbours)
	_transit(p, d.transit)
	p.section(Kit.t("cross.relies"))
	if d.relies_on.is_empty():
		p.add(Poster.note(Kit.t("cross.relies_none")))
	var most: float = d.relies_on.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.share)), 0.05)
	for x in d.relies_on:
		var topic := "land_reliance/%d" % int(x.country)
		p.add(Kit.row([ForeignPage._who(int(x.country)), Cards.attach(Kit.fixed(ScaleBar.of([[float(x.share), Book.ink("world")]], most, [], 12.0), 260), topic), Kit.fixed(MarketPage.figure(I18n.percent(x.share, 0), topic), 52)], 12))
	if not d.exclaves.is_empty():
		p.section(Kit.t("cross.exclaves"))
		for part in d.exclaves:
			var f := Kit.flow([], 12)
			for r in part:
				f.add_child(Kit.entity("region:%d" % int(r), Game.region_name(int(r)), 15))
			p.add(f)
	if not d.past.is_empty():
		p.section(Kit.t("cross.past"))
		for x in d.past:
			var o: Dictionary = x.order
			p.add(Cards.attach(Kit.para("%s: %s (%s) – %s, %s" % [Game.country_name(int(o.by)), o.text, Old._target(o), x.how, I18n.date(int(x.ended))], 14, Look.TEXT_DIM), "border_order"))

static func _rules(list: Array) -> Control:
	var heads: Array = []
	for side in 2:
		for lane: String in LANES:
			heads.append({"sign": LANES[lane], "topic": "border_rule." + lane})
		heads.append({})
	var rows: Array = []
	for n in list:
		var fields: Array = []
		for side: String in ["ours", "theirs"]:
			for lane: String in LANES:
				fields.append(_field(str(n[side][lane].level), lane) if lane != "pipes" or n.piped else {"topic": "border_rule.pipes", "tone": Look.SHEET})
			fields.append({})
		var t := int(n.country)
		var after: Array = []
		if Game.can_act():
			var b := Panels.act("nations.border", {"country": t}, Kit.t("cross.change"))
			b.size_flags_horizontal = Control.SIZE_EXPAND | Control.SIZE_SHRINK_END
			after.append(b)
		rows.append({"name": ForeignPage._who(t), "fields": fields, "after": after})
	var c := Kit.col(6)
	var wide := (Grid.FIELD + Grid.GAP) * LANES.size()
	var titles := HBoxContainer.new()
	titles.add_theme_constant_override("separation", 0)
	var pad := Control.new()
	pad.custom_minimum_size.x = 150.0 + Grid.GAP
	titles.add_child(pad)
	for k: String in ["cross.ours", "cross.theirs"]:
		var l := Cards.skip(Kit.text(Poster.capital(Kit.t(k)), 14, Look.TEXT, Look.ui_bold))
		l.custom_minimum_size.x = wide + 14.0 + Grid.GAP
		titles.add_child(l)
	c.add_child(titles)
	c.add_child(Grid.of(heads, rows, 150.0))
	return c

static func _legend() -> Control:
	var f := Kit.flow([], 18)
	for x: Array in [["open", "shell.border.open"], ["checks", "shell.border.limited"], ["closed", "shell.border.closed"]]:
		var box := Grid.field(_field(x[0], "people"))
		box.custom_minimum_size = Vector2(18, 18)
		f.add_child(Kit.row([box, Kit.text(Kit.t(x[1]), 13, Look.TEXT_DIM)], 7))
	for lane: String in LANES:
		f.add_child(Kit.row([Sign.of(LANES[lane], 16, Look.TEXT_DIM), Kit.text(Kit.t("cross.lane." + lane), 13, Look.TEXT_DIM)], 6))
	return Cards.skip(f)

static func _orders(p: PanelBase, key: String, empty: String, list: Array, ours: bool) -> void:
	p.section(Kit.t(key))
	if list.is_empty():
		p.add(Poster.note(Kit.t(empty)))
	for o in list:
		var k: float = Old.SEVERITY.get(str(o.level), 0.0)
		var words := Kit.col(0)
		words.add_child(ForeignPage._who(int(o.on if ours else o.by), 16) if not ours or o.on != null else Kit.term(Kit.t("cross.everyone"), "border_order", 16))
		var line := Poster.capital(str(o.text))
		if o.level == "fee":
			line += ", " + Kit.t("cross.rate", {"rate": I18n.percent(o.rate, 1)})
		if o.level == "quota":
			line += ", " + Kit.t("cross.quota", {"quota": I18n.num(o.quota, 1)})
		if o.region != null:
			line += ", " + Kit.t("cross.region", {"region": Game.region_name(int(o.region))})
		words.add_child(Cards.attach(Kit.para(line, 15), "border_order"))
		var why := Kit.t("shell.border.old", {"why": o.why}) if o.inherited else Kit.t("cross.since", {"date": I18n.date(int(o.since)), "why": o.why})
		if o.until != null:
			why += ", " + Kit.t("cross.until", {"date": I18n.date(int(o.until))})
		words.add_child(Cards.attach(Kit.para(why, 13, Look.TEXT_DIM), "border_order"))
		var mark := Sign.of(LANES.get(str(o.matter), "gate"), 22, Look.fill(Look.RED) if k >= 1.0 else Look.TEXT_DIM)
		mark.custom_minimum_size.x = 30
		mark.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		var row := Kit.row([mark, Kit.wide(words)], 10)
		if ours and Game.can_act():
			var lift := Old._lift(o)
			lift.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			row.add_child(lift)
		p.add(row)

static func _traffic(p: PanelBase, list: Array) -> void:
	var rows: Array = []
	for n in list:
		for x in n.crossings:
			var words := Kit.col(-3)
			var name := Kit.para("%s – %s" % [Game.region_name(int(x.a)), Game.region_name(int(x.b))], 15, Look.HOT if x.closed else Look.TEXT)
			words.add_child(name)
			var under := "%s, %s" % [x.mode_text, Game.country_name(int(n.country))]
			if x.closed:
				under += ", " + Kit.t("cross.shut")
			elif x.slowed > 0.0:
				under += ", " + Kit.t("cross.slowed", {"by": I18n.percent(x.slowed, 0)})
			for r in x.reasons:
				under += ". " + (Kit.t("cross.reason", {"text": r.text, "who": Game.country_name(int(r.who)), "date": I18n.date(int(r.since))}) if r.who != null else str(r.text))
			words.add_child(Kit.para(under, 12, Look.TEXT_DIM))
			var act: Control = Control.new()
			if Game.can_act() and x.capacity > 0.0 and (x.ours or not x.closed):
				act = Panels.act("nations.crossing", {"crossing": int(x.id), "step": "open" if x.ours else "shut"}, Kit.t("cross.open_it" if x.ours else "cross.shut_it"))
			var bar := ScaleBar.of([[clampf(float(x.load), 0.0, 1.0), Look.fill(Look.RED) if x.load > 0.95 else Book.ink("world")]], 1.0, [], 12.0)
			rows.append({"cells": [Cards.attach(words, "border_crossing"), Cards.attach(Kit.text(Old._cash(x.value), 15), "border_crossing"), Cards.attach(bar, "border_crossing"), act], "by": [name.text, float(x.value), float(x.load), 0.0]})
			rows.back().cells[1].horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if rows.is_empty():
		return
	p.section(Kit.t("cross.crossings"), "border_crossing")
	p.add(Ledger.of([{"name": Kit.t("shell.border.place")}, {"name": Kit.t("shell.border.year"), "wide": 112.0, "figure": true, "topic": "border_crossing"}, {"name": Kit.t("shell.border.load"), "wide": 90.0, "topic": "border_crossing"}, {"name": "", "wide": 80.0, "sorts": false}], rows, 1))

static func _transit(p: PanelBase, x: Dictionary) -> void:
	p.section(Kit.t("cross.transit"))
	if x.value <= 0.0 and x.usual <= 0.0:
		p.add(Poster.note(Kit.t("cross.no_transit")))
		return
	var facts: Array = [Poster.fact(Old._cash(x.value), Kit.t("cross.value"), "transit_value"), Poster.fact(Old._cash(x.usual), Kit.t("cross.usual"), "transit_usual"), Poster.fact(I18n.num(x.kt, 0) + " " + Kit.t("cross.kt"), Kit.t("cross.weight"), "transit_weight")]
	if x.fees > 0.0 or x.fees_year > 0.0:
		facts.append(Poster.fact(Old._cash(x.fees), Kit.t("cross.fees"), "transit_fee_month"))
		facts.append(Poster.fact(Old._cash(x.fees_year), Kit.t("cross.fees_year"), "transit_fee_year"))
	p.add(Poster.facts(facts, 3))
	if x.flows.is_empty():
		return
	p.add(Kit.term(Kit.t("cross.flows"), "transit_flow", 14, Look.TEXT_DIM))
	var most := maxf(float(x.flows[0].value), 1e-9)
	for f in x.flows.slice(0, 8):
		p.add(Kit.row([ForeignPage._who(int(f.from)), Sign.of("onward", 12, Look.TEXT_DIM), ForeignPage._who(int(f.to)), Cards.attach(Kit.fixed(ScaleBar.of([[float(f.value), Book.ink("world")]], most, [], 12.0), 110), "transit_flow"), Kit.fixed(Cards.attach(Kit.number(Old._cash(f.value), Look.TEXT, 15), "transit_flow"), 108)], 10))

static func _blockade(b: Dictionary) -> Control:
	var c := Kit.col(8)
	c.add_child(Kit.row([ForeignPage._who(int(b.country), 16), Sign.of("gate", 18, Look.HOT), ForeignPage._who(int(b.on), 16), Cards.skip(Kit.text(I18n.date(int(b.since)), 14, Look.TEXT_DIM))], 10))
	c.add_child(Cards.attach(Kit.para(Kit.t("cross.blockade", {"group": b.group, "why": b.why}), 16, Look.TEXT, Look.ui_bold), "border_blockade"))
	c.add_child(Cards.skip(Kit.para(", ".join(b.regions.map(func(x: Array) -> String: return "%s – %s" % [Game.region_name(int(x[0])), Game.region_name(int(x[1]))])), 14, Look.TEXT_DIM)))
	c.add_child(Poster.apart(Kit.t("cross.stamina"), ScaleBar.of([[clampf(b.stamina / 3.0, 0.0, 1.0), Look.TEXT]], 1.0, [], 14.0), "", "border_blockade"))
	if int(b.country) == Game.me() and Game.can_act():
		c.add_child(Poster.actions(["talk", "police", "wait"].map(func(a: String) -> Control: return Panels.act("nations.blockade", {"blockade": int(b.id), "answer": a}, Kit.t("choice.blockade.answer." + a)))))
	return Kit.card(c)
