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
