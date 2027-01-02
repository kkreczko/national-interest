class_name BorderPage
extends RefCounted

const LANES := {"people": "man", "goods": "wagon", "transit": "road", "pipes": "drop", "ports": "ship", "air": "plane"}
const SEVERITY := {"open": 0.0, "checks": 0.4, "fee": 0.35, "quota": 0.5, "reduced": 0.6, "closed": 1.0}

static func _field(level: String, lane: String) -> Dictionary:
	var k: float = SEVERITY.get(level, 0.0)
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
	p.add(Poster.actions([Kit.on_map(Kit.t("ui.on_map"), "borders")]))
	if Game.can_act():
		p.offer([Panels.act("nations.border"), Panels.act("nations.transit", {}, Kit.t("cross.all_transit")), Panels.act("nations.pipeline", {}, Kit.t("cross.pipes")), Panels.act("nations.closure", {}, Kit.t("cross.sky"))])
	var running: Array = d.blockades.filter(func(b: Dictionary) -> bool: return b.ended == null)
	if not running.is_empty():
		p.section(Kit.t("cross.blockades"))
		for b in running:
			p.add(_blockade(p, b))
	if not await p.breathe():
		return
	p.section(Kit.t("cross.neighbours"))
	if d.neighbours.is_empty():
		p.add(Poster.note(Kit.t("cross.none")))
	else:
		p.add(_rules(p, d.neighbours))
		p.add(_legend())
	if not await p.breathe():
		return
	_orders(p, "cross.against", "cross.clear", d.against, false)
	_orders(p, "cross.orders", "cross.free", d.orders, true)
	if not await p.breathe():
		return
	_traffic(p, d.neighbours)
	_transit(p, d.transit)
	if not await p.breathe():
		return
	p.section(Kit.t("cross.relies"))
	if d.relies_on.is_empty():
		p.add(Poster.note(Kit.t("cross.relies_none")))
	var most: float = d.relies_on.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.share)), 0.05)
	for x in d.relies_on:
		var topic := "land_reliance/%d" % int(x.country)
		p.add(Kit.row([ForeignPage._who(int(x.country)), Cards.attach(Poster.hold(ScaleBar.of([[float(x.share), Book.ink("world")]], most, [], 12.0), 260), topic), Kit.fixed(MarketPage.figure(I18n.percent(x.share, 0), topic), 52)], 12))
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
			p.add(Cards.attach(Kit.para("%s: %s (%s) – %s, %s" % [Game.country_name(int(o.by)), o.text, _target(o), x.how, I18n.date(int(x.ended))], 14, Look.TEXT_DIM), "border_order"))

static func _rules(p: PanelBase, list: Array) -> Control:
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
		rows.append({"name": ForeignPage._who(t), "fields": fields, "wrap": func(line: Control) -> Control:
			var row: Control = p.pick(line, "country:%d" % t, Game.country_name(t), [Deed.toward("nations.border", "country", t, Kit.t("cross.change")), Deed.toward("nations.transit", "country", t), Deed.toward("nations.pipeline", "country", t), Deed.toward("nations.closure", "country", t)] if Game.can_act() else [])
			return row.slim() if row is Pick else row})
	var c := Kit.col(6)
	var wide := (Grid.FIELD + Grid.GAP) * LANES.size()
	var titles := HBoxContainer.new()
	titles.add_theme_constant_override("separation", 0)
	var pad := Control.new()
	pad.custom_minimum_size.x = 150.0 + Grid.GAP + (Pick.LEFT if Game.can_act() else 0)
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
		var k: float = SEVERITY.get(str(o.level), 0.0)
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
		p.add(p.pick(row, "order:%d" % list.find(o), "%s, %s" % [Poster.capital(str(o.text)), _target(o)], [_lift(o)] if ours and Game.can_act() else []))

static func _traffic(p: PanelBase, list: Array) -> void:
	var rows: Array = []
	for n in list:
		for x in n.crossings:
			var words := Kit.col(-3)
			var name := Kit.para("%s – %s" % [Game.region_name(int(x.a)), Game.region_name(int(x.b))], 15, Look.RED if x.closed else Look.TEXT)
			words.add_child(name)
			var under := "%s, %s" % [x.mode_text, Game.country_name(int(n.country))]
			if x.closed:
				under += ", " + Kit.t("cross.shut")
			elif x.slowed > 0.0:
				under += ", " + Kit.t("cross.slowed", {"by": I18n.percent(x.slowed, 0)})
			for r in x.reasons:
				under += ". " + (Kit.t("cross.reason", {"text": r.text, "who": Game.country_name(int(r.who)), "date": I18n.date(int(r.since))}) if r.who != null else str(r.text))
			words.add_child(Kit.para(under, 12, Look.TEXT_DIM))
			var acts: Array = []
			if Game.can_act() and x.capacity > 0.0 and (x.ours or not x.closed):
				acts = [Panels.act("nations.crossing", {"crossing": int(x.id), "step": "open" if x.ours else "shut"}, Kit.t("cross.open_it" if x.ours else "cross.shut_it"))]
			var at: String = name.text
			var bar := ScaleBar.of([[clampf(float(x.load), 0.0, 1.0), Look.fill(Look.RED) if x.load > 0.95 else Book.ink("world")]], 1.0, [], 12.0)
			rows.append({"cells": [Cards.attach(words, "border_crossing"), Cards.attach(Kit.text(I18n.local(x.value), 15), "border_crossing"), Cards.attach(bar, "border_crossing")], "by": [name.text, float(x.value), float(x.load)], "wrap": func(line: Control) -> Control: return p.pick(line, "crossing:%d" % int(x.id), at, acts)})
			rows.back().cells[1].horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if rows.is_empty():
		return
	p.section(Kit.t("cross.crossings"), "border_crossing")
	p.add(Ledger.of([{"name": Kit.t("shell.border.place")}, {"name": Kit.t("shell.border.year"), "wide": 112.0, "figure": true, "topic": "border_crossing"}, {"name": Kit.t("shell.border.load"), "wide": 90.0, "topic": "border_crossing"}], rows, 1))

static func _transit(p: PanelBase, x: Dictionary) -> void:
	p.section(Kit.t("cross.transit"))
	if x.value <= 0.0 and x.usual <= 0.0:
		p.add(Poster.note(Kit.t("cross.no_transit")))
		return
	var facts: Array = [Poster.fact(I18n.local(x.value), Kit.t("cross.value"), "transit_value"), Poster.fact(I18n.local(x.usual), Kit.t("cross.usual"), "transit_usual"), Poster.fact(I18n.num(x.kt, 0) + " " + Kit.t("cross.kt"), Kit.t("cross.weight"), "transit_weight")]
	if x.fees > 0.0 or x.fees_year > 0.0:
		facts.append(Poster.fact(I18n.local(x.fees), Kit.t("cross.fees"), "transit_fee_month"))
		facts.append(Poster.fact(I18n.local(x.fees_year), Kit.t("cross.fees_year"), "transit_fee_year"))
	p.add(Poster.facts(facts, 3))
	if x.flows.is_empty():
		return
	p.add(Kit.term(Kit.t("cross.flows"), "transit_flow", 14, Look.TEXT_DIM))
	var most := maxf(float(x.flows[0].value), 1e-9)
	for f in x.flows.slice(0, 8):
		p.add(Kit.row([ForeignPage._who(int(f.from)), Sign.of("onward", 12, Look.TEXT_DIM), ForeignPage._who(int(f.to)), Cards.attach(Poster.hold(ScaleBar.of([[float(f.value), Book.ink("world")]], most, [], 12.0), 110), "transit_flow"), Kit.fixed(Cards.attach(Kit.number(I18n.local(f.value), Look.TEXT, 15), "transit_flow"), 108)], 10))

static func _blockade(p: PanelBase, b: Dictionary) -> Control:
	var c := Kit.col(8)
	c.add_child(Kit.row([ForeignPage._who(int(b.country), 16), Sign.of("gate", 18, Look.RED), ForeignPage._who(int(b.on), 16), Cards.skip(Kit.text(I18n.date(int(b.since)), 14, Look.TEXT_DIM))], 10))
	c.add_child(Cards.attach(Kit.para(Kit.t("cross.blockade", {"group": b.group, "why": b.why}), 16, Look.TEXT, Look.ui_bold), "border_blockade"))
	c.add_child(Cards.skip(Kit.para(", ".join(b.regions.map(func(x: Array) -> String: return "%s – %s" % [Game.region_name(int(x[0])), Game.region_name(int(x[1]))])), 14, Look.TEXT_DIM)))
	c.add_child(Poster.apart(Kit.t("cross.stamina"), ScaleBar.of([[clampf(b.stamina / 3.0, 0.0, 1.0), Look.TEXT]], 1.0, [], 14.0), "", "border_blockade"))
	var ours: bool = int(b.country) == Game.me() and Game.can_act()
	return p.pick(Kit.card(c), "blockade:%d" % int(b.id), str(b.group), ["talk", "police", "wait"].map(func(a: String) -> Control: return Panels.act("nations.blockade", {"blockade": int(b.id), "answer": a}, Kit.t("choice.blockade.answer." + a))) if ours else [])

static func _swap(from: Control, to: Control) -> Array:
	return [from, Sign.of("onward", 13, Look.TEXT_DIM), to]

static func _place(r: Variant) -> Control:
	return Kit.entity("region:%d" % int(r), Game.region_name(int(r)), 15)

static func world(p: PanelBase) -> void:
	var t: Variant = await p.get_data("nations.territory", {"country": Game.me()})
	if t == null:
		return
	if Game.can_act():
		p.offer([Panels.act("nations.request_land"), Panels.act("nations.cede"), Panels.act("nations.swap_land"), Panels.act("nations.unify"), Panels.act("nations.referendum"), Panels.act("nations.land_claim")])
	if t.crises.is_empty() and t.contests.is_empty() and t.claims.is_empty() and t.past.is_empty():
		p.add(Poster.note(Kit.t("land.quiet")))
	if not t.crises.is_empty():
		p.section(Kit.t("land.crises"))
	for x in t.crises:
		p.add(_crisis(p, x))
	if not t.contests.is_empty():
		p.section(Kit.t("land.contests"))
		p.add(Poster.note(Kit.t("shell.land.contest")))
	for x in t.contests:
		p.add(_contest(p, x))
	if not t.claims.is_empty():
		p.section(Kit.t("land.claims"))
	for x in t.claims:
		p.add(Kit.row([Poster.hold(ForeignPage._who(int(x.country)), 170), Sign.of("onward", 13, Look.TEXT_DIM), _place(x.region), Kit.wide(Cards.attach(Kit.para(str(x.text), 14, Look.TEXT_DIM), "land_claim")), Cards.attach(Poster.hold(ScaleBar.of([[float(x.weight), Look.fill(Look.RED)]], 1.0, [], 12.0), 90), "land_claim")], 10))
	if not t.states.is_empty() or not t.exiles.is_empty():
		p.section(Kit.t("land.states"))
	for x in t.states:
		p.add(_state(int(x.country), int(x.recognised), Kit.t("land.state_gone" if x.ended != null else "shell.land.state", {"date": I18n.date(int(x.since)), "parent": Game.country_name(int(x.parent))}), x.ended == null))
	for x in t.exiles:
		p.add(_state(int(x.country), int(x.recognised), Kit.t("shell.land.exile", {"home": Game.country_name(int(x.home)) if x.home != null else "–"}), true))
	if not t.past.is_empty():
		p.section(Kit.t("land.past"))
	for x in t.past:
		p.add(Kit.row([Kit.fixed(Cards.skip(Kit.text(I18n.date(int(x.date)), 14, Look.TEXT_DIM)), 128), Kit.wide(_place(x.region))] + _swap(ForeignPage._who(int(x.from), 14), ForeignPage._who(int(x.to), 14)), 10))

static func _seen(count: int, topic: String) -> Control:
	var all: int = Game.defs.countries.size()
	return Cards.attach(Kit.row([Poster.hold(ScaleBar.of([[float(count), Look.TEXT]], float(all), [], 12.0), 200), Kit.para(I18n.count("shell.land.seen", count, {"n": count, "all": all}), 14)], 12), topic)

static func _state(c: int, count: int, words: String, alive: bool) -> Control:
	var box := Kit.col(4)
	box.add_child(Kit.row([Poster.hold(ForeignPage._who(c, 16), 220), Kit.wide(Cards.attach(Kit.para(words, 14, Look.TEXT_DIM), "land_state"))], 10))
	if alive:
		box.add_child(_seen(count, "land_state"))
	return box

static func _contest(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row(_swap(ForeignPage._who(int(x.loser), 16), ForeignPage._who(int(x.holder), 16)), 10))
	var land := Kit.flow([], 12)
	for r in x.regions:
		land.add_child(_place(r))
	c.add_child(land)
	c.add_child(Cards.attach(Kit.para(Kit.t("shell.land.basis" if x.lawful else "shell.land.unlawful", {"basis": x.basis, "date": I18n.date(int(x.since))}), 14, Look.TEXT if x.lawful else Look.RED), "land_contest"))
	c.add_child(_seen(x.accepted.size(), "land_contest"))
	if not x.accepted.is_empty():
		c.add_child(ForeignPage.members(x.accepted))
	var ours: bool = x.we_accept != null and Game.can_act() and int(x.holder) != Game.me()
	return p.pick(c, "contest:%d/%d" % [int(x.holder), int(x.regions[0])], "%s, %s" % [Game.region_name(int(x.regions[0])), Game.country_name(int(x.holder))], [Panels.act("nations.recognise", {"country": int(x.holder), "step": "revoke" if x.we_accept else "accept"}, Kit.t("land.revoke" if x.we_accept else "land.accept"))] if ours else [])

static func _crisis(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(6)
	var where := int(x.regions[0])
	c.add_child(Kit.row([_place(where), Kit.wide(ForeignPage._who(int(x.country)))], 12))
	c.add_child(Cards.attach(Kit.para(Kit.t("land.crisis." + str(x.stage), {"region": Game.region_name(where), "support": I18n.percent(x.support, 0), "date": I18n.date(int(x.since))}), 16, Look.RED), "land_crisis"))
	c.add_child(Cards.attach(ScaleBar.of([[float(x.support), Look.fill(Look.RED)]], 1.0, [0.5], 14.0), "land_crisis"))
	if x.answer != null:
		c.add_child(Poster.note(Kit.t("land.answered", {"answer": x.answer})))
	var ours: bool = int(x.country) == Game.me() and Game.can_act()
	return p.pick(c, "crisis:%d" % int(x.id), Game.region_name(where), ["autonomy", "referendum", "release", "refuse"].map(func(s: String) -> Control: return Panels.act("nations.crisis", {"crisis": int(x.id), "step": s}, I18n.t("choice.crisis.step." + s))) if ours else [])

static func _target(o: Dictionary) -> String:
	return Game.country_name(int(o.on)) if o.on != null else Kit.t("cross.everyone")

static func _lift(o: Dictionary) -> Button:
	var preset := {"level": "open"}
	if o.on != null:
		preset.country = int(o.on)
	var action := "nations.border"
	match str(o.matter):
		"transit": action = "nations.transit"
		"pipes": action = "nations.pipeline"
		"ports", "air":
			action = "nations.closure"
			preset.matter = o.matter
		_: preset.matter = o.matter
	return Panels.act(action, preset, Kit.t("cross.lift"))
