class_name HealthPage
extends RefCounted

const YEARS := 90.0

static func fill(p: PanelBase) -> void:
	var h: Variant = await p.get_data("society.health")
	if h == null:
		return
	var ink := Book.ink("society")
	if h.body != null:
		_life(p, h.body, ink)
	_plagues(p, h, ink)
	if h.body != null:
		_causes(p, h.body)
		await _roads(p)
		_people(p, h.body, ink)
		_food(p, h.body.food)
		_care(p, h.body, ink)
		_known(p, h.body, ink)
	_ills(p, h.ills)
	if h.body != null:
		_pact(p, h.body.pact, ink)

static func _life(p: PanelBase, b: Dictionary, ink: Color) -> void:
	p.add(Poster.lead(Kit.t("ui.society.life_years", {"n": I18n.num(float(b.life), 1)}), Kit.t("shell.health.lead"), Trend.way("society/health", 0.005), 1, "life_expectancy"))
	var bar := ScaleBar.of([[b.healthy, ink], [float(b.life) - float(b.healthy), Look.TEXT_DIM]], YEARS, [], 24.0, func(v: float) -> String: return I18n.num(v, 0), 9)
	p.add(Cards.attach(bar, "healthy_life"))
	p.add(Cards.attach(Kit.para(Kit.t("shell.health.healthy", {"n": I18n.num(float(b.healthy), 1), "rest": I18n.num(float(b.life) - float(b.healthy), 1)}), 15), "healthy_life"))
	p.add(Poster.facts([
		Poster.fact(I18n.percent(b.mind_mean, 1), Kit.t("ui.society.mind"), "mental_illness"),
		Poster.fact(I18n.num(float(b.suicide_rate), 1), Kit.t("ui.society.suicides"), "suicides"),
		Poster.fact(_shift(float(b.medics) - 1.0), Kit.t("ui.society.medics"), "medics"),
		Poster.fact(_shift(float(b.unfit)), Kit.t("ui.society.unfit"), "unfit"),
	]))
	p.add(Poster.note(Kit.t("ui.society.since_start")))

static func _shift(x: float) -> String:
	return Kit.signed(x) + "%"

static func _plagues(p: PanelBase, h: Dictionary, ink: Color) -> void:
	p.section(Poster.capital(Kit.t("ui.society.plagues")))
	if h.plagues.is_empty():
		p.add(Kit.row([Sign.of("germ", 24, Look.TEXT_DIM), Kit.para(Kit.t("ui.society.no_plague"), 15)], 12))
	else:
		p.add(Poster.facts([
			Poster.fact(I18n.num(float(h.cases), 1) + " " + Kit.t("unit.thousand"), Kit.t("ui.society.cases"), "epidemic_cases"),
			Poster.fact(I18n.num(float(h.dead) * 1000.0, 0), Kit.t("ui.society.dead_month"), "epidemic_deaths"),
			Poster.fact(I18n.percent(h.load, 0), Kit.t("ui.society.hospitals"), "epidemic_beds"),
			Poster.fact(I18n.percent(h.dosed, 0), Kit.t("ui.society.dosed"), "vaccinated"),
			Poster.fact(I18n.percent(h.activity, 0), Kit.t("ui.society.activity"), "epidemic_activity"),
			Poster.fact(I18n.percent(h.compliance, 0), Kit.t("ui.society.compliance"), "compliance"),
			Poster.fact(I18n.percent(h.fatigue, 0), Kit.t("ui.society.fatigue"), "restriction_fatigue"),
			Poster.fact(I18n.num(10.0 * float(h.schools.missed), 1), Kit.t("ui.schools.missed"), "lessons_lost"),
			Poster.fact(I18n.local(float(h.cost)), Kit.t("ui.society.cost"), "epidemic_cost"),
		]))
	for g in h.plagues:
		p.add(_plague(p, g, ink))
	p.section(Poster.capital(Kit.t("ui.society.measures")))
	for k: String in h.levels:
		var now := float(h.levels[k])
		var line := Poster.share(Kit.t("param.society.health_policy." + k), now, Look.fill(Look.RED) if k == "secrecy" else ink, "epidemic_rule." + k)
		p.add(_steps(p, Poster.marked(Emblems.of(Emblems.RULES, k), line, 24.0), "society.health_policy", k, now, 0.3))
	if Game.can_act():
		p.offer([["research", 0.001], ["buy", 0.002], ["share", 0.0005], ["factories", 0.0006], ["release" if float(h.hoard) > 0.0 else "hoard", 0.0]].map(func(m: Array) -> Control: return Panels.act("society.vaccines", {"method": m[0], "budget": m[1]}, Poster.capital(Kit.t("choice.vaccines.method." + str(m[0]))))))

static func _steps(p: PanelBase, line: Control, act: String, key: String, now: float, by: float) -> Control:
	var acts: Array = []
	for to: Array in [["deeds.more", minf(now + by, 1.0)], ["deeds.less", maxf(now - by, 0.0)]]:
		if Game.can_act() and absf(to[1] - now) > 0.001:
			acts.append(Panels.act(act, {key: to[1]}, Kit.t(to[0], {"n": I18n.percent(to[1], 0)})))
	return p.pick(line, "%s/%s" % [act, key], Poster.capital(Kit.t("param.%s.%s" % [act, key])), acts)

static func _plague(p: PanelBase, g: Dictionary, ink: Color) -> Control:
	var c := Kit.col(10)
	var topic := "pathogen/%d" % int(g.id)
	c.add_child(Cards.attach(Kit.row([Sign.of("germ", 32, Look.fill(Look.RED) if g.over == null else Look.TEXT_DIM), Kit.wide(Kit.text(str(g.name), 18, Look.TEXT, Look.hero)), Kit.text(I18n.date(int(g.since)), 15, Look.TEXT_DIM)], 12), topic))
	c.add_child(Kit.dim(str(g.kind_name), 13))
	if g.over != null:
		c.add_child(Kit.para(Kit.t("ui.society.plague_over" if not bool(g.endemic) else "ui.society.plague_endemic"), 15))
	var span := func(r: Array, f: Callable) -> String: return f.call(r[0]) if absf(float(r[1]) - float(r[0])) < 0.02 * absf(float(r[1])) else "%s–%s" % [f.call(r[0]), f.call(r[1])]
	c.add_child(Poster.facts([
		Poster.fact(span.call(g.r0_range, func(x: Variant) -> String: return I18n.num(float(x), 1)), "R0", topic),
		Poster.fact(span.call(g.lethality_range, func(x: Variant) -> String: return I18n.percent(x, 2)), Kit.t("ui.society.lethality"), topic),
		Poster.fact(I18n.num(float(g.dead) * 1000.0, 0), Kit.t("ui.society.dead_total"), topic),
		Poster.fact(str(int(g.countries)), Kit.t("ui.society.countries"), topic),
	]))
	c.add_child(Poster.share(Kit.t("ui.society.knowledge"), g.lore, ink, "pathogen_knowledge"))
	c.add_child(Poster.share(Kit.t("ui.society.world_dosed"), g.world_dosed, ink, topic))
	c.add_child(Kit.row([Kit.term(Poster.capital(Kit.t("ui.society.origin")) + ":", topic), Kit.entity(str(g.origin), str(g.origin_name), 15)]))
	for note: Array in [[bool(g.lab), "ui.society.lab"], [float(g.lore) < 0.6, "ui.society.unsure"]]:
		if note[0]:
			c.add_child(Kit.dim(Kit.t(note[1]), 13))
	if g.known != null:
		c.add_child(Kit.text(Kit.t("ui.society.steps"), 15, Look.TEXT, Look.ui_bold))
		for k: String in ["known", "genome", "test", "trial", "drug", "vaccine", "half"]:
			var done: bool = g[k] != null
			c.add_child(Kit.told([Sign.of("block", 12, ink if done else Look.RULE), Kit.wide(Kit.text(Kit.t("ui.society.step." + k), 15, Look.TEXT if done else Look.TEXT_DIM)), Kit.text(I18n.date(int(g[k])) if done else Kit.t("ui.society.not_yet"), 15, Look.TEXT if done else Look.TEXT_DIM)], topic))
	if g.vaccine != null:
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.vaccine_ready", {"date": I18n.date(int(g.vaccine)), "country": str(g.maker)}), 13), topic))
	else:
		for r in g.race.slice(0, 3):
			c.add_child(Kit.row([Kit.wide(Panels.country(int(str(r.country).get_slice(":", 1)), 15)), Cards.attach(Kit.wide(Poster.level(r.progress, ink)), topic)]))
	for x in g.worst.slice(0, 8):
		c.add_child(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Cards.attach(Kit.text(I18n.num(float(x.new) * 1000.0, 0), 15), topic), Cards.attach(Kit.text(Kit.t("shell.health.per_million", {"n": I18n.num(float(x.per_million), 0)}), 15, Look.TEXT_DIM), topic)], 14))
	return Kit.card(c)

static func _causes(p: PanelBase, b: Dictionary) -> void:
	p.section(Kit.t("ui.society.burden"))
	var sorted: Array = b.causes.duplicate()
	sorted.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.per_100k) > float(y.per_100k))
	var most := maxf(float(sorted[0].per_100k), 1.0)
	p.add(Poster.note(Kit.t("shell.health.causes")))
	for x in sorted:
		var line := Poster.line(Poster.capital(Kit.t("cause_of_death." + str(x.cause))), ScaleBar.of([[x.per_100k, Look.TEXT_DIM]], most, [], 14.0), I18n.num(float(x.per_100k), 1), "death_cause." + str(x.cause))
		line.add_child(Kit.fixed(Kit.text(_shift(float(x.change)), 15, Look.score(-4.0 * float(x.change)) if absf(float(x.change)) >= 0.005 else Look.TEXT_DIM), 56))
		p.add(line)
		var why: Array = x.why.filter(func(w: Array) -> bool: return absf(float(w[1])) >= 0.01).slice(0, 3).map(func(w: Array) -> String: return "[[health_risk.%s|%s]] %s" % [w[0], Kit.t("health_risk." + str(w[0])), _shift(float(w[1]))])
		if not why.is_empty():
			p.add(RichCard.create(" · ".join(why), 13, Look.TEXT_DIM))
	p.section(Kit.t("ui.society.risks"))
	p.add(Poster.note(Kit.t("shell.health.risks")))
	var risks: Array = b.exposure.duplicate()
	risks.sort_custom(func(x: Array, y: Array) -> bool: return float(x[1]) > float(y[1]))
	var reach := Pull.most(risks.map(func(r: Array) -> float: return float(r[1]) - 1.0))
	for r in risks:
		p.add(Poster.line(Poster.capital(Kit.t("health_risk." + str(r[0]))), Pull.of(float(r[1]) - 1.0, reach, -1), _shift(float(r[1]) - 1.0), "health_risk." + str(r[0])))
	p.add(Poster.note(Kit.t("shell.pull", {"n": I18n.percent(reach, 0)})))

static func _roads(p: PanelBase) -> void:
	var s: Variant = await p.get_data("society.roads")
	if s == null:
		return
	p.section(Kit.t("ui.roads"), "road_deaths")
	p.add(Poster.facts([
		Poster.fact(I18n.num(float(s.rate), 1), Kit.t("ui.roads.rate"), "road_deaths"),
		Poster.fact(I18n.num(float(s.killed) * 1000.0, 0), Kit.t("ui.roads.killed"), "road_deaths"),
		Poster.fact(I18n.num(float(s.injured) * 1000.0, 0), Kit.t("ui.roads.injured"), "road_deaths"),
	]))
	p.add(Poster.note(Kit.t("ui.roads.about")))
	var parts: Array = s.parts.filter(func(x: Dictionary) -> bool: return absf(float(x.change)) >= 0.005)
	if parts.is_empty():
		p.add(Poster.note(Kit.t("shell.health.roads.still")))
		return
	parts.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.change) > float(y.change))
	var reach := Pull.most(parts.map(func(x: Dictionary) -> float: return float(x.change)))
	for x in parts:
		p.add(Poster.line(Poster.capital(Kit.t("road_risk." + str(x.risk))), Pull.of(float(x.change), reach, -1), _shift(float(x.change)), "road_deaths"))
	p.add(Poster.note(Kit.t("shell.pull", {"n": I18n.percent(reach, 0)})))

static func _people(p: PanelBase, b: Dictionary, ink: Color) -> void:
	p.section(Kit.t("ui.society.who_ill"))
	p.add(Poster.note(Kit.t("ui.society.who_ill.about")))
	var groups: Array = b.groups.duplicate()
	groups.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.load) > float(y.load))
	for g in groups:
		var both := Kit.col(3)
		both.add_child(ScaleBar.of([[g.load, ink]], float(groups[0].load), [], 14.0))
		both.add_child(Kit.text(Kit.t("ui.society.worst", {"cause": Kit.t("cause_of_death." + str(g.worst))}), 13, Look.TEXT_DIM))
		p.add(Poster.marked(Emblems.of(Emblems.GROUPS, g.kind, "man"), Poster.line(Poster.capital(str(g.name)), both, I18n.num(float(g.load), 0), "group_burden/" + str(g.kind)), 32.0, ink))

static func _food(p: PanelBase, f: Dictionary) -> void:
	p.section(Kit.t("ui.society.food"))
	if f.famine != null:
		p.add(Kit.row([Sign.of("bowl", 30, Look.fill(Look.RED)), Kit.para(Kit.t("ui.society.famine"), 18, Look.TEXT, Look.ui_bold)], 12))
	p.add(Poster.facts([
		Poster.fact(I18n.num(float(f.kcal), 0), Kit.t("ui.society.kcal"), "food_eaten"),
		Poster.fact(I18n.percent(f.hungry, 1), Kit.t("ui.society.hungry"), "hunger"),
		Poster.fact(I18n.num(float(f.relief), 0), Kit.t("ui.society.relief"), "food_aid"),
		Poster.fact(I18n.num(float(f.dead) * 1000.0, 0), Kit.t("ui.society.starved"), "starved"),
	]))

static func _care(p: PanelBase, b: Dictionary, ink: Color) -> void:
	p.section(Kit.t("ui.society.care"))
	p.add(Poster.note(Kit.t("shell.health.care")))
	for x in b.tools:
		var now := float(x.level)
		var line := Poster.line(Kit.t("param.society.health_care." + str(x.id)), Poster.level(now, ink, float(x.start)), I18n.percent(now, 0), "health_tool." + str(x.id))
		p.add(_steps(p, Poster.marked(Emblems.of(Emblems.CARE, x.id), line, 24.0), "society.health_care", str(x.id), now, 0.2))

static func _known(p: PanelBase, b: Dictionary, ink: Color) -> void:
	p.section(Kit.t("ui.society.known"))
	var rows: Array = []
	for x in b.known:
		var name: Control = Kit.term(Poster.capital(Kit.t("disease." + str(x.disease))), "known_disease." + str(x.disease))
		if x.world_gone != null:
			rows.append([name, Kit.dim(Kit.t("ui.society.eradicated"), 13), Kit.text(""), Kit.text("")])
			continue
		rows.append([name, Kit.number(_many(x.cases), Look.RED if x.outbreak != null else Look.TEXT, 15), Kit.number(_many(x.dead), Look.TEXT, 15), Poster.level(x.cover, ink)])
	p.add(p.pick_rows(Kit.table(["", Kit.t("ui.society.known.head.cases"), Kit.t("ui.society.known.head.dead"), Kit.t("shell.health.covered")], rows, [1.2, 1.1, 1.0, 1.0], ["known_disease.{}", "disease_cases/{}", "disease_deaths/{}", "disease_cover/{}"], b.known.map(func(x: Dictionary) -> String: return str(x.disease))), b.known.map(func(x: Dictionary) -> Dictionary: return {"key": "disease:%s" % x.disease, "name": Kit.t("disease." + str(x.disease)), "items": [Panels.act("society.disease_campaign", {"disease": x.disease, "budget": 0.0005}, Kit.t("ui.society.campaign"))] if x.world_gone == null and Game.can_act() else []})))

static func _many(x: Variant) -> String:
	var n := float(x)
	return I18n.num(n / 1000.0, 2) + " " + Kit.t("unit.million") if n >= 1000.0 else (I18n.num(n, 1) + " " + Kit.t("unit.thousand") if n >= 1.0 else I18n.num(n * 1000.0, 0))

static func _ills(p: PanelBase, x: Dictionary) -> void:
	p.section(Poster.capital(Kit.t("ui.society.ills")))
	p.add(Poster.line(Poster.capital(Kit.t("ui.society.addiction")), ScaleBar.of([[x.addiction, Look.TEXT_DIM]], 2.0, [1.0], 14.0), I18n.percent(x.addiction, 0), "addiction"))
	p.add(Poster.share(Poster.capital(Kit.t("ui.society.resistance")), x.resistance, Look.TEXT_DIM, "antibiotic_resistance"))
	p.add(Poster.share(Kit.t("shell.health.elder_care"), clampf(float(x.elder_care), 0.0, 1.0), Look.TEXT_DIM, "elder_care"))
	p.add(Cards.attach(Kit.row([Kit.wide(Kit.text(Poster.capital(Kit.t("ui.society.overdoses")), 15)), Kit.number(I18n.num(float(x.overdoses) * 1000.0, 0), Look.TEXT, 18)]), "overdoses"))

static func _pact(p: PanelBase, x: Dictionary, ink: Color) -> void:
	p.section(Kit.t("ui.society.pact"))
	p.add(Cards.attach(Kit.para(Kit.t("ui.society.pact.in" if bool(x.member) else "ui.society.pact.out", {"n": int(x.members)}), 15), "health_accord"))
	p.add(Poster.share(Kit.t("ui.society.pact.teeth"), x.teeth, ink, "health_accord"))
	p.add(Poster.share(Kit.t("ui.society.pact.poor"), x.doses_poor, ink, "accord_doses"))
	if not x.outside.is_empty():
		p.add(Kit.flow([Kit.text(Kit.t("ui.society.pact.outside") + ":", 15, Look.TEXT_DIM)] + x.outside.map(func(o: Dictionary) -> Control: return Panels.country(int(str(o.country).get_slice(":", 1)), 15)), 8))
	if Game.can_act():
		p.offer((["strengthen", "weaken", "fund", "leave"] if bool(x.member) else ["join"]).map(func(m: String) -> Control: return Panels.act("society.health_pact", {"method": m, "budget": 0.0004} if m == "fund" else {"method": m}, Kit.t("choice.health_pact.method." + m))))
