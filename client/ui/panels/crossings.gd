extends RefCounted

const LANES := ["people", "goods", "transit", "pipes", "ports", "air"]
const SEVERITY := {"open": 0.0, "checks": 0.4, "fee": 0.35, "quota": 0.5, "reduced": 0.6, "closed": 1.0}

static func _color(level: String) -> Color:
	var k: float = SEVERITY.get(level, 0.0)
	return Look.GREEN if k <= 0.0 else (Look.RED if k >= 1.0 else Look.AMBER)

static func _cash(v: float) -> String:
	return I18n.local(v)

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("nations.borders")
	if d == null:
		return
	var acts := Kit.flow([], 6)
	if Game.can_act():
		acts.add_child(Panels.act("nations.border"))
		acts.add_child(Panels.act("nations.transit", {}, Kit.t("cross.all_transit")))
		acts.add_child(Panels.act("nations.pipeline", {}, Kit.t("cross.pipes")))
		acts.add_child(Panels.act("nations.closure", {}, Kit.t("cross.sky")))
	acts.add_child(Kit.on_map(Kit.t("ui.on_map"), "borders"))
	p.add(acts)
	var running: Array = d.blockades.filter(func(b: Dictionary) -> bool: return b.ended == null)
	if not running.is_empty():
		p.section(Kit.t("cross.blockades"))
		for b in running:
			p.add(_blockade(b))
	_against(p, d)
	_transit(p, d.transit)
	p.section(Kit.t("cross.neighbours"))
	if d.neighbours.is_empty():
		p.add(Kit.dim(Kit.t("cross.none"), 15))
	for n in d.neighbours:
		p.add(_neighbour(n))
	p.section(Kit.t("cross.relies"))
	if d.relies_on.is_empty():
		p.add(Kit.dim(Kit.t("cross.relies_none"), 15))
	for x in d.relies_on:
		p.add(Kit.row([Kit.wide(Panels.country(int(x.country), 15)), Cards.attach(Kit.bar(x.share, Look.AMBER if x.share > 0.3 else Look.BLUE), "land_reliance/%d" % int(x.country)), Kit.fixed(Kit.number(I18n.percent(x.share, 0), Look.TEXT, 15, "land_reliance/%d" % int(x.country)), 52)]))
	if not d.exclaves.is_empty():
		p.section(Kit.t("cross.exclaves"))
		for part in d.exclaves:
			var f := Kit.flow([], 8)
			for r in part:
				f.add_child(Kit.entity("region:%d" % int(r), Game.region_name(int(r)), 15))
			p.add(f)
	if not d.past.is_empty():
		p.section(Kit.t("cross.past"))
		for x in d.past:
			var o: Dictionary = x.order
			p.add(Cards.attach(Kit.para("%s: %s (%s) – %s, %s" % [Game.country_name(int(o.by)), o.text, _target(o), x.how, I18n.date(int(x.ended))], 14, Look.TEXT_DIM), "border_order"))

static func _target(o: Dictionary) -> String:
	return Game.country_name(int(o.on)) if o.on != null else Kit.t("cross.everyone")

static func _against(p: PanelBase, d: Dictionary) -> void:
	p.section(Kit.t("cross.against"))
	if d.against.is_empty():
		p.add(Kit.dim(Kit.t("cross.clear"), 15))
	for o in d.against:
		p.add(_order(o, false))
	p.section(Kit.t("cross.orders"))
	if d.orders.is_empty():
		p.add(Kit.dim(Kit.t("cross.free"), 15))
	for o in d.orders:
		p.add(_order(o, true))

static func _order(o: Dictionary, ours: bool) -> Control:
	var c := Kit.col(3)
	var who: Control = Panels.country(int(o.on if ours else o.by), 16) if not ours or o.on != null else Kit.term(Kit.t("cross.everyone"), "border_order", 16)
	var head := Kit.row([Kit.wide(who)])
	if ours and Game.can_act():
		head.add_child(_lift(o))
	c.add_child(head)
	var line: String = str(o.text)
	if o.level == "fee":
		line += ", " + Kit.t("cross.rate", {"rate": I18n.percent(o.rate, 1)})
	if o.level == "quota":
		line += ", " + Kit.t("cross.quota", {"quota": I18n.num(o.quota, 1)})
	if o.region != null:
		line += ", " + Kit.t("cross.region", {"region": Game.region_name(int(o.region))})
	c.add_child(Cards.attach(Kit.para(line, 15, _color(o.level)), "border_order"))
	var why := Kit.t("cross.since", {"date": Kit.t("cross.from_start") if o.inherited else I18n.date(int(o.since)), "why": o.why})
	if o.until != null:
		why += ", " + Kit.t("cross.until", {"date": I18n.date(int(o.until))})
	c.add_child(Cards.attach(Kit.para(why, 14, Look.TEXT_DIM), "border_order"))
	return Kit.card(c)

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

static func _transit(p: PanelBase, x: Dictionary) -> void:
	p.section(Kit.t("cross.transit"))
	if x.value <= 0.0 and x.usual <= 0.0:
		p.add(Kit.dim(Kit.t("cross.no_transit"), 15))
		return
	var stats: Array = [
		Kit.stat(Kit.t("cross.value"), _cash(x.value), Look.RED if x.value < 0.8 * x.usual else Look.TEXT, "", "transit_value"),
		Kit.stat(Kit.t("cross.usual"), _cash(x.usual), Look.TEXT, "", "transit_usual"),
		Kit.stat(Kit.t("cross.weight"), I18n.num(x.kt, 0) + " " + Kit.t("cross.kt"), Look.TEXT, "", "transit_weight"),
	]
	if x.fees > 0.0 or x.fees_year > 0.0:
		stats.append(Kit.stat(Kit.t("cross.fees"), _cash(x.fees), Look.GREEN, "", "transit_fee_month"))
		stats.append(Kit.stat(Kit.t("cross.fees_year"), _cash(x.fees_year), Look.GREEN, "", "transit_fee_year"))
	p.add(Kit.flow(stats, 22))
	if x.flows.is_empty():
		return
	p.add(Kit.term(Kit.t("cross.flows"), "transit_flow", 14, Look.TEXT_DIM))
	for f in x.flows.slice(0, 8):
		p.add(Kit.row([Panels.country(int(f.from), 15), Kit.text("→", 15, Look.TEXT_DIM), Kit.wide(Panels.country(int(f.to), 15)), Kit.number(_cash(f.value), Look.TEXT, 15, "transit_flow")]))

static func _neighbour(n: Dictionary) -> Control:
	var c := Kit.col(6)
	var t := int(n.country)
	c.add_child(Kit.row([Kit.wide(Panels.country(t, 17)), Kit.number(Kit.signed(n.score, false), Look.score(n.score / 60.0), 16, "relation_with/%d" % t), Kit.fixed(Kit.number(I18n.percent(n.trade), Look.TEXT_DIM, 14, "trade_share/%d" % t), 58)]))
	var rows: Array = []
	var lanes: Array = []
	for k: String in LANES:
		var a: Dictionary = n.ours[k]
		var b: Dictionary = n.theirs[k]
		if k == "pipes" and not n.piped:
			continue
		if k in ["ports", "air"] and a.level == "open" and b.level == "open":
			continue
		lanes.append(k)
		rows.append([Kit.text(Kit.t("cross.lane." + k), 14), Kit.text(a.text, 14, _color(a.level)), Kit.text(b.text, 14, _color(b.level))])
	c.add_child(Kit.table(["", Kit.t("cross.ours"), Kit.t("cross.theirs")], rows, [], ["border_rule.{}", "border_rule.{}", "border_rule.{}"], lanes))
	if not n.crossings.is_empty():
		c.add_child(Kit.term(Kit.t("cross.crossings"), "border_crossing", 14, Look.TEXT_DIM))
	var list: Array = n.crossings
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.value > b.value if a.value != b.value else a.id < b.id)
	for x in list:
		c.add_child(_crossing(x))
	if Game.can_act():
		c.add_child(Kit.flow([Panels.act("nations.border", {"country": t}, Kit.t("cross.change")), Panels.act("nations.transit", {"country": t}, Kit.t("cross.all_transit"))], 6))
	return Kit.card(c)

static func _crossing(x: Dictionary) -> Control:
	var c := Kit.col(1)
	var mine: int = int(x.a)
	var other: int = int(x.b)
	var head := Kit.row([Kit.wide(Kit.para("%s – %s" % [Game.region_name(mine), Game.region_name(other)], 15, Look.RED if x.closed else Look.TEXT))])
	if Game.can_act() and x.capacity > 0.0:
		if x.ours:
			head.add_child(Panels.act("nations.crossing", {"crossing": int(x.id), "step": "open"}, Kit.t("cross.open_it")))
		elif not x.closed:
			head.add_child(Panels.act("nations.crossing", {"crossing": int(x.id), "step": "shut"}, Kit.t("cross.shut_it")))
	c.add_child(head)
	var bits: Array[String] = [str(x.mode_text)]
	if x.closed:
		bits.append(Kit.t("cross.shut"))
	elif x.value > 0.0:
		bits.append(Kit.t("cross.worth", {"value": _cash(x.value)}))
		if x.transit > 0.0:
			bits.append(Kit.t("cross.passing", {"value": _cash(x.transit)}))
		bits.append(Kit.t("cross.load", {"load": I18n.percent(x.load, 0)}))
	else:
		bits.append(Kit.t("cross.nothing"))
	if x.slowed > 0.0:
		bits.append(Kit.t("cross.slowed", {"by": I18n.percent(x.slowed, 0)}))
	c.add_child(Cards.attach(Kit.para(", ".join(bits), 13, Look.TEXT_DIM), "border_crossing"))
	for r in x.reasons:
		c.add_child(Cards.attach(Kit.para(Kit.t("cross.reason", {"text": r.text, "who": Game.country_name(int(r.who)), "date": I18n.date(int(r.since))}) if r.who != null else str(r.text), 13, Look.AMBER), "border_crossing"))
	return c

static func _blockade(b: Dictionary) -> Control:
	var c := Kit.col(5)
	c.add_child(Kit.row([Panels.country(int(b.country), 16), Kit.text("–", 16, Look.TEXT_DIM), Kit.wide(Panels.country(int(b.on), 16)), Kit.text(I18n.date(int(b.since)), 14, Look.AMBER)]))
	c.add_child(Kit.para(Kit.t("cross.blockade", {"group": b.group, "why": b.why}), 15))
	var places: Array = b.regions.map(func(x: Array) -> String: return "%s – %s" % [Game.region_name(int(x[0])), Game.region_name(int(x[1]))])
	c.add_child(Kit.para(", ".join(places), 14, Look.TEXT_DIM))
	c.add_child(Kit.meter(Kit.t("cross.stamina"), clampf(b.stamina / 3.0, 0.0, 1.0), Look.AMBER, "", "border_blockade"))
	if int(b.country) == Game.me() and Game.can_act():
		var f := Kit.flow([], 6)
		for a: String in ["talk", "police", "wait"]:
			f.add_child(Panels.act("nations.blockade", {"blockade": int(b.id), "answer": a}, Kit.t("choice.blockade.answer." + a)))
		c.add_child(f)
	return Kit.card(c)
