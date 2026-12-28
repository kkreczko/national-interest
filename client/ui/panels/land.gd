extends RefCounted

const OWN := ["nations.autonomy", "nations.referendum", "nations.cede", "nations.release_region"]
const ALL := ["nations.autonomy", "nations.referendum", "nations.cede", "nations.release_region", "nations.request_land", "nations.swap_land", "nations.land_claim", "nations.recognise", "nations.crisis", "nations.unify"]

static func _date(d: Variant) -> String:
	return I18n.date(int(d)) if d != null else ""

static func region(p: PanelBase, id: int) -> void:
	var r: Variant = await p.get_data("nations.land", {"region": id})
	if r == null:
		return
	var owner := int(r.country)
	var mine := owner == Game.me()
	p.section(Kit.t("land.title"))
	if r.moving != null:
		p.add(Kit.para(Kit.t("land.moving", {"kind": r.moving.kind, "date": _date(r.moving.due)}), 15, Look.AMBER))
	if r.held.size() > 1:
		for h in r.held:
			var span := ("%s – %s" % [_date(h.since) if h.since != null else "…", _date(h.until) if h.until != null else ""]).strip_edges()
			p.add(Kit.row([Panels.country(int(h.country), 15), Kit.text(span, 13, Look.TEXT_DIM)]))
		var last: Dictionary = r.held[-1]
		var why := "%s, %s" % [last.kind, last.basis]
		p.add(Kit.dim(why.left(1).to_upper() + why.substr(1) + (". " + str(last.cause) if last.cause != null else ""), 14))
	else:
		p.add(Kit.dim(Kit.t("land.unchanged"), 14))
	if r.contest != null:
		contest(p, r.contest)
	for c in r.claims:
		p.add(Kit.row([Panels.country(int(c.country), 15), Kit.wide(Kit.term(Kit.t("land.claims_it", {"why": c.text}), "land_claim", 14, Look.TEXT_DIM)), Cards.attach(Kit.bar(c.weight, Look.AMBER), "land_claim")]))
	if r.autonomy > 0.01:
		p.add(Kit.meter(Kit.t("land.autonomy"), r.autonomy, Look.BLUE, "", "autonomy"))
	if r.crisis != null:
		crisis(p, r.crisis)
	if r.independence != null and (r.movement != null or r.independence.yes > 0.25 or mine):
		var line := Kit.meter(Kit.t("land.independence"), r.independence.yes, Look.AMBER if r.independence.yes < 0.5 else Look.RED, "", "independence_support")
		line.tooltip_text = "\n".join(r.independence.why.map(func(x: Dictionary) -> String: return "%s %s" % [Kit.signed(x.value), x.text]))
		line.mouse_filter = Control.MOUSE_FILTER_STOP
		p.add(line)
	for x in r.polls:
		poll(p, x)
	if not Game.can_act():
		return
	var f := Kit.flow([], 6)
	if mine:
		for a: String in OWN:
			f.add_child(Panels.act(a, {"region": id}))
	else:
		f.add_child(Panels.act("nations.request_land", {"country": owner, "region": id}))
		f.add_child(Panels.act("nations.swap_land", {"country": owner, "other": id}))
		f.add_child(Panels.act("nations.land_claim", {"region": id, "step": "raise"}))
	p.add(f)

static func contest(p: PanelBase, x: Dictionary) -> void:
	p.add(Cards.attach(Kit.para(Kit.t("land.disputed", {"holder": Game.country_name(int(x.holder)), "count": x.accepted.size(), "total": int(x.total), "basis": x.basis}), 15, Look.TEXT if x.lawful else Look.RED), "land_contest"))
	if x.we_accept != null and Game.can_act() and int(x.holder) != Game.me():
		p.add(Kit.flow([Panels.act("nations.recognise", {"country": int(x.holder), "step": "revoke" if x.we_accept else "accept"}, Kit.t("land.revoke" if x.we_accept else "land.accept"))], 6))

static func crisis(p: PanelBase, x: Dictionary) -> void:
	p.add(Cards.attach(Kit.para(Kit.t("land.crisis." + str(x.stage), {"region": Game.region_name(int(x.regions[0])), "support": I18n.percent(x.support, 0), "date": _date(x.since)}), 15, Look.RED), "land_crisis"))
	if x.answer != null:
		p.add(Kit.dim(Kit.t("land.answered", {"answer": x.answer}), 14))
	if int(x.country) == Game.me() and Game.can_act():
		var f := Kit.flow([], 6)
		for s in ["autonomy", "referendum", "release", "refuse"]:
			f.add_child(Panels.act("nations.crisis", {"crisis": int(x.id), "step": s}, I18n.t("choice.crisis.step." + s)))
		p.add(f)

static func poll(p: PanelBase, x: Dictionary) -> void:
	var about := Kit.t("land.poll_held" if x.held else "land.poll_set", {"question": x.question, "date": _date(x.on), "yes": I18n.percent(x.yes, 1), "turnout": I18n.percent(x.turnout, 0)})
	var line := Kit.para(about, 15)
	if x.held:
		line.tooltip_text = "\n".join(x.why.map(func(k: Dictionary) -> String: return "%s %s" % [Kit.signed(k.value), k.text]))
	p.add(line)

static func world(p: PanelBase) -> void:
	var t: Variant = await p.get_data("nations.territory", {"country": Game.me()})
	if t == null:
		return
	if Game.can_act():
		p.add(Kit.flow([Panels.act("nations.request_land"), Panels.act("nations.cede"), Panels.act("nations.swap_land"), Panels.act("nations.unify"), Panels.act("nations.referendum"), Panels.act("nations.land_claim")], 6))
	if not t.crises.is_empty():
		p.section(Kit.t("land.crises"))
		for x in t.crises:
			p.add(Kit.row([Panels.country(int(x.country), 15), Kit.entity("region:%d" % int(x.regions[0]), Game.region_name(int(x.regions[0])))]))
			crisis(p, x)
	if not t.contests.is_empty():
		p.section(Kit.t("land.contests"))
		for x in t.contests:
			p.add(Kit.row([Panels.country(int(x.holder), 15), Kit.text("←", 15, Look.TEXT_DIM), Panels.country(int(x.loser), 15), Kit.term(", ".join(x.regions.slice(0, 3).map(func(r: float) -> String: return Game.region_name(int(r)))), "land_contest", 14, Look.TEXT_DIM)]))
			contest(p, x)
	if not t.claims.is_empty():
		p.section(Kit.t("land.claims"))
		for x in t.claims:
			p.add(Kit.row([Panels.country(int(x.country), 15), Kit.text("→", 15, Look.TEXT_DIM), Kit.entity("region:%d" % int(x.region), Game.region_name(int(x.region))), Kit.wide(Kit.term(x.text, "land_claim", 14, Look.TEXT_DIM)), Cards.attach(Kit.bar(x.weight, Look.AMBER), "land_claim")]))
	if not t.states.is_empty() or not t.exiles.is_empty():
		p.section(Kit.t("land.states"))
		for x in t.states:
			p.add(Kit.row([Panels.country(int(x.country), 15), Kit.wide(Kit.term(Kit.t("land.state_gone" if x.ended != null else "land.state", {"date": _date(x.since), "parent": Game.country_name(int(x.parent)), "count": int(x.recognised)}), "land_state", 14, Look.TEXT_DIM))]))
		for x in t.exiles:
			p.add(Kit.row([Panels.country(int(x.country), 15), Kit.wide(Kit.term(Kit.t("land.exile", {"home": Game.country_name(int(x.home)) if x.home != null else "–", "count": int(x.recognised)}), "land_state", 14, Look.TEXT_DIM))]))
	if not t.past.is_empty():
		p.section(Kit.t("land.past"))
		for x in t.past:
			p.add(Kit.row([Kit.text(_date(x.date), 13, Look.TEXT_DIM), Kit.entity("region:%d" % int(x.region), Game.region_name(int(x.region))), Panels.country(int(x.from), 14), Kit.text("→", 14, Look.TEXT_DIM), Panels.country(int(x.to), 14)]))
	if t.crises.is_empty() and t.contests.is_empty() and t.claims.is_empty() and t.past.is_empty():
		p.add(Kit.dim(Kit.t("land.quiet"), 15))
