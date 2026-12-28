extends PanelBase

func title() -> String:
	return Kit.t("panel.society")

func tabs() -> Array:
	return ["opinion", "groups", "services", "population", "faith", "health", "hospitals", "justice", "generations"]

func fill(t: String) -> void:
	match t:
		"opinion": await _opinion()
		"groups": await _groups()
		"population": await _population()
		"services": add(Institutions.new())
		"faith": await _faith()
		"health": await _health()
		"hospitals": await _hospitals()
		"justice": await _justice()
		"generations": await _generations()

func _opinion() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("metric.mood"), I18n.percent(s.mood, 0), Look.score(s.mood * 2 - 1), "", "mood"),
		Kit.stat(Kit.t("metric.trust"), I18n.percent(s.trust, 0), Look.score(s.trust * 2 - 1), "", "trust"),
		Kit.stat(Kit.t("ui.cohesion"), I18n.percent(s.cohesion, 0), Look.TEXT, "", "cohesion"),
		Kit.stat(Kit.t("ui.strikes"), I18n.percent(s.strikes, 0), Look.score(-s.strikes), "", "strikes"),
	], 28))
	section(Kit.t("ui.approval_why"), "approval")
	add(Kit.reasons(s.drivers, 1.0, "approval_driver.{}"))
	section(Kit.t("ui.issues"))
	for i in s.issues.slice(0, 8):
		add(Kit.meter(i.text, i.weight, Look.AMBER, "", "public_issue/" + str(i.key).trim_prefix("issue.")))
	if not s.unrest.is_empty():
		section(Kit.t("ui.unrest"))
		for u in s.unrest:
			add(Kit.row([Kit.wide(Kit.entity("region:%d" % int(u.region), u.name)), Cards.attach(Kit.bar(u.value, Look.RED), "unrest", "region:%d" % int(u.region)), Panels.act("society.calm", {"region": int(u.region)}) if not Game.action_def("society.calm").is_empty() else Kit.fill()]))
	add(Kit.flow(_actions("society."), 6))
	add(Kit.flow([_layer("approval"), _layer("mood"), _layer("unrest"), _layer("radicalism")], 6))

func _actions(prefix: String) -> Array:
	return Game.defs.actions.filter(func(a: Dictionary) -> bool: return str(a.id).begins_with(prefix) and not a.editor).map(func(a: Dictionary) -> Button: return Panels.act(a.id))

func _layer(l: String) -> Button:
	return Kit.on_map(Kit.t("ui.on_map") + ": " + Kit.t("layer." + l), l)

func _groups() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.dim(Kit.t("ui.groups.about"), 15))
	for g in s.groups:
		var c := Kit.col(5)
		c.add_child(Kit.told([Kit.wide(Kit.text(g.name, 17, Look.TEXT, Look.ui_bold)), Kit.text(I18n.num(g.size / 1000.0, 1) + " " + Kit.t("unit.million"), 14, Look.TEXT_DIM)], "group." + str(g.kind)))
		c.add_child(Kit.meter(Kit.t("metric.approval"), g.approval, Look.GREEN if g.approval >= 0.45 else Look.RED, "", "group_approval/" + str(g.kind)))
		c.add_child(Kit.meter(Kit.t("metric.mood"), g.mood, Look.BLUE, "", "group_mood/" + str(g.kind)))
		c.add_child(Kit.meter(Kit.t("ui.radicalism"), g.radicalism, Look.RED, "", "group_radicalism/" + str(g.kind)))
		c.add_child(Compass.of(g.views, s.stance))
		add(Kit.card(c))

func _population() -> void:
	var p: Variant = await get_data("society.population")
	if p == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("metric.population"), _people(p.total), Look.TEXT, "", "population"),
		Kit.stat(Kit.t("ui.births"), _people(p.births), Look.TEXT, "", "births"),
		Kit.stat(Kit.t("ui.deaths"), _people(p.deaths), Look.TEXT, "", "deaths"),
		Kit.stat(Kit.t("ui.people.net"), ("+" if float(p.migration) > 0.0 else "−") + _people(absf(float(p.migration))), Look.TEXT, "", "net_migration"),
		Kit.stat(Kit.t("ui.people.fertility"), I18n.num(float(p.fertility), 2), Look.TEXT, "", "births_per_woman"),
		Kit.stat(Kit.t("ui.people.median"), I18n.num(float(p.median), 1), Look.TEXT, "", "median_age"),
		Kit.stat(Kit.t("ui.people.old"), _pct(p.burden_old), Look.TEXT, "", "old_burden"),
		Kit.stat(Kit.t("ui.people.life_men"), Kit.t("ui.society.life_years", {"n": I18n.num(float(p.life_men), 1)}), Look.TEXT, "", "life_men"),
		Kit.stat(Kit.t("ui.people.life_women"), Kit.t("ui.society.life_years", {"n": I18n.num(float(p.life_women), 1)}), Look.TEXT, "", "life_women"),
		Kit.stat(Kit.t("ui.people.school"), _people(p.school_age), Look.TEXT, "", "school_age"),
		Kit.stat(Kit.t("ui.people.army"), _people(p.army_age), Look.TEXT, "", "army_age"),
	], 26))
	add(Cards.skip(Kit.dim(Kit.t("ui.people.legend"))))
	var y := Pyramid.new()
	y.ages = p.ages
	y.sexes = p.pyramid
	Cards.attach(y, "schooling")
	add(y)
	_births(p)
	_towns(p.towns)
	_moves(p)
	_forecast(p)
	add(Kit.meter(Kit.t("metric.education"), p.education, Look.BLUE, "", "education"))
	add(Kit.meter(Kit.t("metric.health"), p.health, Look.BLUE, "", "health"))
	section(Kit.t("ui.graduates"))
	for k in p.graduates:
		add(Kit.told([Kit.wide(Kit.text(Kit.t("graduates." + k))), Kit.number(I18n.percent(p.graduates[k]))], "graduates/" + str(k)))
	await _refuge()

func _births(p: Dictionary) -> void:
	section(Kit.t("ui.people.why"), "births_per_woman")
	var quiet := true
	for k in p.why_births:
		var x := 100.0 * (exp(float(p.why_births[k])) - 1.0)
		if absf(x) >= 0.5:
			quiet = false
			add(Cards.skip(Kit.row([Kit.wide(Kit.text(Kit.t("ui.people.why." + str(k)), 15)), Kit.signed_bar(clampf(x / 30.0, -1.0, 1.0)), Kit.fixed(Kit.number(_shift(x / 100.0), Look.TEXT, 14), 64)])))
	if quiet:
		add(Kit.dim(Kit.t("ui.people.why.none"), 14))
	section(Kit.t("ui.people.causes"), "deaths")
	var most := 0.001
	for x in p.causes:
		most = maxf(most, float(x.dead))
	for x in p.causes:
		add(Kit.row([Kit.wide(Kit.term(Kit.t("cause_of_death." + str(x.cause)), "death_cause." + str(x.cause)), 1.6), Cards.skip(Kit.folk(Kit.bar(float(x.dead) / most, Look.RED))), Cards.skip(Kit.fixed(Kit.number(_people(x.dead), Look.TEXT, 14), 110))]))

func _towns(t: Dictionary) -> void:
	section(Kit.t("ui.people.towns"), "town_share")
	var moved := float(t.moved)
	add(Kit.flow([
		Kit.stat(Kit.t("ui.people.towns.share"), _pct(t.urban, 1), Look.TEXT, "", "town_share"),
		Kit.stat(Kit.t("ui.people.towns.slums"), _pct(t.slums, 1), Look.score(-float(t.slums)), "", "slum_share"),
	], 26))
	add(Cards.skip(Kit.para(Kit.t("ui.people.towns.moved" if moved >= 0.0 else "ui.people.towns.left", {"n": _people(absf(moved))}), 15)))
	for k in t.why:
		var x := float(t.why[k])
		if absf(x) >= 0.0005:
			add(Cards.skip(Kit.row([Kit.wide(Kit.text(Kit.t("ui.people.towns.why." + str(k)), 15)), Kit.signed_bar(clampf(x / 0.05, -1.0, 1.0)), Kit.fixed(Kit.number(_shift(x), Look.TEXT, 14), 64)])))

func _moves(p: Dictionary) -> void:
	section(Kit.t("ui.people.moves"), "net_migration")
	add(Cards.skip(Kit.para(Kit.t("ui.people.moves.sum", {"a": _people(p.came), "b": _people(p.left), "c": _people(p.abroad)}), 15)))
	for k in ["from", "to"]:
		if p[k].is_empty():
			continue
		var rows: Array = []
		for x in p[k]:
			rows.append([Panels.country(int(str(x.country).get_slice(":", 1)), 14), _plain(_people(x.people)), _plain(_people(x.came)), _plain(_people(x.back))])
		add(Kit.dim(Kit.t("ui.people." + k), 14))
		add(Kit.table([Kit.t("ui.people.head.country"), Kit.t("ui.people.head.people"), Kit.t("ui.people.head.came"), Kit.t("ui.people.head.back")], rows, [1.4, 1.0, 1.0, 1.0], ["net_migration", "net_migration", "net_migration", "net_migration"]))

func _plain(s: String) -> Control:
	return Cards.skip(Kit.number(s, Look.TEXT, 14))

func _forecast(p: Dictionary) -> void:
	if p.forecast.is_empty():
		return
	section(Kit.t("ui.people.forecast"))
	add(Kit.dim(Kit.t("ui.people.forecast.about"), 14))
	var rows: Array = []
	for x in p.forecast:
		rows.append([Cards.skip(Kit.text(str(int(x.year)), 14)), _plain(_people(x.people)), _plain(I18n.num(float(x.fertility), 2)), _plain(_pct(float(x.old) / maxf(float(x.people), 0.001))), _plain(I18n.num(float(x.median), 1)), _plain(I18n.num(float(x.life), 1))])
	add(Kit.table([Kit.t("ui.people.head.year"), Kit.t("ui.people.head.people"), Kit.t("ui.people.head.children"), Kit.t("ui.people.head.old"), Kit.t("ui.people.head.median"), Kit.t("ui.people.head.life")], rows, [0.7, 1.2, 0.9, 0.9, 0.9, 1.0], ["population", "population", "births_per_woman", "old_burden", "median_age", "life_expectancy"]))

func _refuge() -> void:
	var r: Variant = await get_data("society.refuge")
	if r == null:
		return
	section(Kit.t("ui.society.refuge"))
	var mln := func(x: Variant) -> String: return I18n.num(float(x) / 1000.0, 2) + " " + Kit.t("unit.million")
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.displaced"), mln.call(r.displaced), Look.AMBER if float(r.displaced) > 0.0 else Look.TEXT, Kit.t("ui.society.displaced.about"), "displaced"),
		Kit.stat(Kit.t("ui.society.abroad"), mln.call(r.abroad), Look.TEXT, "", "refugees_abroad"),
		Kit.stat(Kit.t("ui.society.guests"), mln.call(r.guests), Look.TEXT, "", "refugees_here"),
		Kit.stat(Kit.t("ui.society.refuge_strain"), _pct(r.strain), Look.score(-float(r.strain)), "", "refuge_strain"),
	], 26))
	if float(r.cost) > 0.0 or float(r.camps) > 0.0:
		add(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.refuge_cost"), 15)), Kit.number(I18n.local(float(r.cost)))], "refuge_cost"))
	if float(r.closed) > 0.05:
		add(Kit.dim(Kit.t("ui.society.border_shut"), 14))
	for x in r.hosted.slice(0, 6):
		add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(mln.call(x.people), Look.TEXT_DIM, 14, "refugees_from/" + str(x.country).get_slice(":", 1))]))
	if not r.ours.is_empty():
		add(Kit.dim(Kit.t("ui.society.ours_abroad"), 14))
		for x in r.ours.slice(0, 6):
			add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(mln.call(x.people), Look.TEXT_DIM, 14, "refugees_to/" + str(x.country).get_slice(":", 1))]))
	for x in r.danger.slice(0, 5):
		add(Kit.row([Kit.wide(Kit.entity(str(x.region), str(x.name), 15)), Cards.attach(Kit.bar(x.danger, Look.RED), "region.danger", str(x.region))]))
	if Game.can_act():
		var acts := Kit.flow([], 6)
		for m in [["open", 0.0], ["camps", 0.003], ["close", 0.0]]:
			acts.add_child(Panels.act("society.refugees", {"method": m[0], "budget": m[1]}, Kit.t("choice.refugees.method." + str(m[0]))))
		add(acts)

func _pct(x: Variant, n := 0) -> String:
	return I18n.percent(float(x), n)

func _signed_change(now: Variant, start: Variant, topic := "") -> Control:
	var d := float(now) - float(start)
	return Kit.number(Kit.signed(d) + (" pkt" if I18n.lang == "pl" else " pts"), Look.score(-d) if absf(d) > 0.005 else Look.TEXT_DIM, 14, topic)

func _faith() -> void:
	var f: Variant = await get_data("society.faith")
	if f == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.practice"), _pct(f.practice), Look.TEXT, Kit.t("ui.society.practice.about"), "religious_practice"),
		Kit.stat(Kit.t("ui.society.role"), _pct(f.role), Look.TEXT, "", "policy.religion_state"),
		Kit.stat(Kit.t("ui.society.sectarian"), _pct(f.tension), Look.score(-float(f.tension)), "", "faith_tension"),
		Kit.stat(Kit.t("ui.society.attacks"), str(int(f.attacks)), Look.RED if int(f.attacks) > 0 else Look.TEXT, "", "faith_attacks"),
	], 26))
	add(Kit.dim(Kit.t("ui.society.estimated"), 13))
	section(Kit.t("ui.society.faiths"))
	for x in f.faiths:
		var c := Kit.col(4)
		var head: Array = [Kit.wide(Kit.text(x.name, 17, Look.TEXT, Look.ui_bold)), Kit.number(_pct(x.share, 1))]
		if bool(x.main):
			head.insert(1, Kit.dim(Kit.t("ui.society.main"), 13))
		c.add_child(Kit.told(head, "faith." + str(x.id)))
		c.add_child(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.pressure"), 15)), Kit.signed_bar(-float(x.pressure)), Kit.fixed(Kit.number(Kit.signed(-float(x.pressure)), Look.score(-float(x.pressure)), 14), 52)], "faith_policy/" + str(x.id)))
		if float(x.extremism) > 0.02:
			c.add_child(Kit.meter(Kit.t("ui.society.extremism"), x.extremism, Look.RED, "", "extremism/" + str(x.id)))
		if not x.kin.is_empty():
			var names: Array = []
			for k in x.kin:
				names.append("%s (%s)" % [k.name, Kit.signed(float(k.relation))])
			c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.kin") + ": " + ", ".join(names), 13), "relation"))
		add(Kit.card(c))
	if not f.laws.is_empty():
		section(Kit.t("ui.society.laws"))
		for l in f.laws:
			add(Kit.told([Kit.wide(Kit.para(l.text, 15)), Kit.number(I18n.date(int(l.since)), Look.TEXT_DIM, 14)], "faith_law"))
	section(Kit.t("ui.society.churches"))
	for h in f.churches:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.term(h.name, "faith." + str(h.faith), 17, Look.TEXT, Look.ui_bold)), Kit.number(Kit.t("ui.society.influence") + " " + _pct(h.influence), Look.TEXT, 16, "clergy_influence/" + str(h.faith))]))
		if h.leader != null:
			c.add_child(Kit.row([Kit.entity(str(h.leader), str(h.leader_name))]))
		c.add_child(Kit.meter(Kit.t("ui.society.stance"), (float(h.stance) + 1.0) / 2.0, Look.GREEN if float(h.stance) >= 0.0 else Look.RED, "", "clergy_stance/" + str(h.faith)))
		c.add_child(Kit.told([Kit.wide(Kit.dim(Kit.t("ui.society.stance_change"), 13)), _signed_change(float(h.stance) * 0.5, float(h.stance_start) * 0.5)], "clergy_stance_change/" + str(h.faith)))
		if float(h.funding) > 0.0:
			c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.funding") + ": " + I18n.local(float(h.budget)), 13), "budget.churches"))
		if h.captured != null and float(h.captured) > 0.02:
			c.add_child(Kit.meter(Kit.t("ui.society.captured"), h.captured, Look.AMBER, "", "clergy_captured/" + str(h.faith)))
		if Game.can_act():
			var fl := Kit.flow([], 6)
			for m in ["dialogue", "fund", "control", "repress"]:
				fl.add_child(Panels.act("society.clergy", {"faith": h.faith, "method": m}, Kit.t("choice.clergy.method." + m)))
			c.add_child(fl)
		add(Kit.card(c))
	if not f.sponsors.is_empty():
		section(Kit.t("ui.society.sponsors"))
		for sp in f.sponsors:
			add(Kit.told([Kit.wide(Kit.text("%s · %s" % [sp.name, sp.faith], 15)), Kit.number(I18n.date(int(sp.until)), Look.TEXT_DIM, 14)], "faith_sponsor"))
	section(Kit.t("ui.society.regions"))
	var rows: Array = []
	for r in f.regions:
		var names: Array = []
		for pair in r.faiths.slice(0, 3):
			names.append("%s %s" % [Kit.t("faith." + str(pair[0])), _pct(pair[1])])
		var here := "region:%d" % int(r.id)
		rows.append([Kit.entity(here, r.name, 15), Cards.attach(Kit.dim(", ".join(names), 13), "faith." + str(r.faiths[0][0]) if not r.faiths.is_empty() else "religious_practice", here), Cards.attach(Kit.bar(r.practice), "religious_practice", here), Cards.attach(Kit.bar(r.tension, Look.RED), "faith_tension", here)])
	add(Kit.table([Kit.t("ui.region"), Kit.t("ui.society.faiths"), Kit.t("ui.society.practice"), Kit.t("ui.society.tension")], rows, [1.4, 2.2, 0.8, 0.8], ["", "faith_mix", "religious_practice", "faith_tension"]))

func _health() -> void:
	var h: Variant = await get_data("society.health")
	if h == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.cases"), I18n.num(float(h.cases), 1) + " " + Kit.t("unit.thousand"), Look.RED if float(h.cases) > 0.0 else Look.TEXT, "", "epidemic_cases"),
		Kit.stat(Kit.t("ui.society.dead_month"), I18n.num(float(h.dead) * 1000.0, 0), Look.RED if float(h.dead) > 0.0 else Look.TEXT, "", "epidemic_deaths"),
		Kit.stat(Kit.t("ui.society.hospitals"), _pct(h.load), Look.RED if float(h.load) > 1.0 else Look.TEXT, "", "epidemic_beds"),
		Kit.stat(Kit.t("ui.society.dosed"), _pct(h.dosed), Look.TEXT, "", "vaccinated"),
		Kit.stat(Kit.t("ui.society.activity"), _pct(h.activity), Look.score(float(h.activity) - 1.0), "", "epidemic_activity"),
	], 26))
	if h.body != null:
		_burden(h.body)
	section(Kit.t("ui.society.measures"))
	for k in h.levels:
		var now := float(h.levels[k])
		var cells: Array = [Kit.wide(Kit.told([Kit.wide(Kit.text(Kit.t("param.society.health_policy." + k), 15)), Kit.bar(now, Look.RED if k == "secrecy" else Look.BLUE), Kit.fixed(Kit.number(_pct(now), Look.TEXT_DIM, 14), 46)], "epidemic_rule." + str(k)))]
		if Game.can_act():
			cells.append(Panels.act("society.health_policy", {k: minf(now + 0.3, 1.0)}, Kit.t("ui.society.raise")))
			if now > 0.0:
				cells.append(Panels.act("society.health_policy", {k: maxf(now - 0.3, 0.0)}, Kit.t("ui.society.lower")))
		add(Kit.row(cells))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.compliance"), _pct(h.compliance), Look.TEXT, "", "compliance"),
		Kit.stat(Kit.t("ui.schools.missed"), I18n.num(10.0 * float(h.schools.missed), 1), Look.score(-float(h.schools.missed)), "", "lessons_lost"),
		Kit.stat(Kit.t("ui.society.fatigue"), _pct(h.fatigue), Look.score(-float(h.fatigue)), "", "restriction_fatigue"),
		Kit.stat(Kit.t("ui.society.doubt"), _pct(h.doubt), Look.score(-float(h.doubt)), "", "vaccine_doubt"),
		Kit.stat(Kit.t("ui.society.cost"), I18n.local(float(h.cost)), Look.TEXT, "", "epidemic_cost"),
	], 26))
	if Game.can_act():
		var shots := Kit.flow([], 6)
		for m in [["research", 0.001], ["buy", 0.002], ["share", 0.0005], ["factories", 0.0006], ["release" if float(h.hoard) > 0.0 else "hoard", 0.0]]:
			shots.add_child(Panels.act("society.vaccines", {"method": m[0], "budget": m[1]}, Kit.t("action.society.vaccines") + ": " + Kit.t("choice.vaccines.method." + str(m[0]))))
		add(shots)
	section(Kit.t("ui.society.plagues"))
	if h.plagues.is_empty():
		add(Kit.dim(Kit.t("ui.society.no_plague"), 15))
	for g in h.plagues:
		add(_plague_card(g))
	section(Kit.t("ui.society.ills"))
	var ills: Dictionary = h.ills
	add(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.addiction"), 15)), Kit.bar(clampf(float(ills.addiction) * 0.5, 0.0, 1.0), Look.RED, 8, 120), Kit.fixed(Kit.number(_pct(ills.addiction)), 46)], "addiction"))
	add(Kit.meter(Kit.t("ui.society.resistance"), ills.resistance, Look.RED, "", "antibiotic_resistance"))
	add(Kit.meter(Kit.t("ui.society.elder_care"), clampf(float(ills.elder_care), 0.0, 1.0), Look.AMBER, "", "elder_care"))
	add(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.overdoses"), 15)), Kit.number(I18n.num(float(ills.overdoses) * 1000.0, 0))], "overdoses"))

func _burden(b: Dictionary) -> void:
	var years := func(x: Variant) -> String: return Kit.t("ui.society.life_years", {"n": I18n.num(float(x), 1)})
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.life"), years.call(b.life), Look.TEXT, "", "life_expectancy"),
		Kit.stat(Kit.t("ui.society.healthy"), years.call(b.healthy), Look.TEXT, "", "healthy_life"),
		Kit.stat(Kit.t("ui.society.mind"), _pct(b.mind_mean, 1), Look.TEXT, "", "mental_illness"),
		Kit.stat(Kit.t("ui.society.suicides"), I18n.num(float(b.suicide_rate), 1), Look.TEXT, "", "suicides"),
		Kit.stat(Kit.t("ui.society.medics"), _shift(float(b.medics) - 1.0), Look.score(float(b.medics) - 1.0), "", "medics"),
		Kit.stat(Kit.t("ui.society.unfit"), _shift(float(b.unfit)), Look.score(-20.0 * float(b.unfit)), "", "unfit"),
	], 26))
	add(Kit.dim(Kit.t("ui.society.since_start"), 13))
	section(Kit.t("ui.society.burden"))
	add(Cards.skip(Kit.dim(Kit.t("ui.society.burden.about"), 14)))
	var most := 1.0
	for x in b.causes:
		most = maxf(most, float(x.per_100k))
	var sorted: Array = b.causes.duplicate()
	sorted.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.per_100k) > float(y.per_100k))
	for x in sorted:
		add(Kit.told([Kit.wide(Kit.text(Kit.t("cause_of_death." + str(x.cause)), 15), 1.6), Kit.bar(float(x.per_100k) / most, Look.RED), Kit.fixed(Kit.number(I18n.num(float(x.per_100k), 1), Look.TEXT, 14), 60), Kit.fixed(Kit.number(_shift(float(x.change)), Look.score(-4.0 * float(x.change)), 14), 64)], "death_cause." + str(x.cause)))
		var why: Array = []
		for w in x.why:
			if absf(float(w[1])) >= 0.01:
				why.append("[[health_risk.%s|%s]] %s" % [w[0], Kit.t("health_risk." + str(w[0])), _shift(float(w[1]))])
		if not why.is_empty():
			add(RichCard.create(" · ".join(why.slice(0, 3)), 13, Look.TEXT_DIM))
	section(Kit.t("ui.society.risks"))
	for r in b.exposure:
		add(Kit.told([Kit.wide(Kit.text(Kit.t("health_risk." + str(r[0])), 15), 1.6), Kit.signed_bar(clampf(1.0 - float(r[1]), -1.0, 1.0)), Kit.fixed(Kit.number(_shift(float(r[1]) - 1.0), Look.score(-3.0 * (float(r[1]) - 1.0)), 14), 64)], "health_risk." + str(r[0])))
	section(Kit.t("ui.society.who_ill"))
	add(Cards.skip(Kit.dim(Kit.t("ui.society.who_ill.about"), 14)))
	var top := 1.0
	for g in b.groups:
		top = maxf(top, float(g.load))
	for g in b.groups:
		add(Kit.told([Kit.wide(Kit.text(str(g.name), 15)), Kit.wide(Kit.dim(Kit.t("ui.society.worst", {"cause": Kit.t("cause_of_death." + str(g.worst))}), 13), 1.6), Kit.bar(float(g.load) / top, Look.AMBER), Kit.fixed(Kit.number(I18n.num(float(g.load), 0), Look.TEXT_DIM, 14), 46)], "group_burden/" + str(g.kind)))
	section(Kit.t("ui.society.food"))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.kcal"), I18n.num(float(b.food.kcal), 0), Look.score(float(b.food.kcal) / maxf(float(b.food.kcal_start), 1.0) - 1.0), "", "food_eaten"),
		Kit.stat(Kit.t("ui.society.hungry"), _pct(b.food.hungry, 1), Look.score(-5.0 * (float(b.food.hungry) - float(b.food.hungry_start))), "", "hunger"),
		Kit.stat(Kit.t("ui.society.relief"), I18n.num(float(b.food.relief), 0), Look.TEXT, "", "food_aid"),
		Kit.stat(Kit.t("ui.society.starved"), I18n.num(float(b.food.dead) * 1000.0, 0), Look.RED if float(b.food.dead) > 0.1 else Look.TEXT, "", "starved"),
	], 26))
	if b.food.famine != null:
		add(Kit.text(Kit.t("ui.society.famine"), 15, Look.RED))
	section(Kit.t("ui.society.care"))
	add(Kit.dim(Kit.t("ui.society.care.about"), 14))
	for x in b.tools:
		var now := float(x.level)
		var cells: Array = [Kit.wide(Kit.told([Kit.wide(Kit.text(Kit.t("param.society.health_care." + str(x.id)), 15)), Kit.bar(now, Look.BLUE), Kit.fixed(Kit.number(_pct(now), Look.TEXT_DIM, 14), 46), Kit.fixed(Kit.number(_shift(now - float(x.start)), Look.TEXT_DIM, 13), 64)], "health_tool." + str(x.id)))]
		if Game.can_act():
			cells.append(Panels.act("society.health_care", {x.id: minf(now + 0.2, 1.0)}, "+"))
			if now > 0.0:
				cells.append(Panels.act("society.health_care", {x.id: maxf(now - 0.2, 0.0)}, "−"))
		add(Kit.row(cells))
	section(Kit.t("ui.society.known"))
	var rows: Array = []
	for x in b.known:
		var name: Control = Kit.term(Kit.t("disease." + str(x.disease)), "known_disease." + str(x.disease))
		if x.world_gone != null:
			rows.append([name, Kit.dim(Kit.t("ui.society.eradicated"), 13), Kit.text(""), Kit.text(""), Kit.text("")])
			continue
		rows.append([name, Kit.number(_people(x.cases), Look.RED if x.outbreak != null else Look.TEXT, 14), Kit.number(_people(x.dead), Look.TEXT, 14), Kit.bar(x.cover, Look.GREEN), Panels.act("society.disease_campaign", {"disease": x.disease, "budget": 0.0005}, Kit.t("ui.society.campaign")) if Game.can_act() else Kit.text("")])
	add(Kit.table([Kit.t("ui.society.known"), Kit.t("ui.society.known.head.cases"), Kit.t("ui.society.known.head.dead"), Kit.t("ui.society.known.head.cover"), ""], rows, [1.3, 1.1, 1.0, 0.9, 1.0], ["known_disease.{}", "disease_cases/{}", "disease_deaths/{}", "disease_cover/{}"], b.known.map(func(x: Dictionary) -> String: return str(x.disease))))
	section(Kit.t("ui.society.pact"))
	var p: Dictionary = b.pact
	add(Cards.attach(Kit.dim(Kit.t("ui.society.pact.in" if bool(p.member) else "ui.society.pact.out", {"n": int(p.members)}), 14), "health_accord"))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.pact.teeth"), _pct(p.teeth), Look.TEXT, "", "health_accord"),
		Kit.stat(Kit.t("ui.society.pact.poor"), _pct(p.doses_poor), Look.TEXT, "", "accord_doses"),
	], 26))
	if not p.outside.is_empty():
		var out := Kit.flow([Kit.dim(Kit.t("ui.society.pact.outside") + ":", 14)], 8)
		for o in p.outside:
			out.add_child(Panels.country(int(str(o.country).get_slice(":", 1)), 14))
		add(out)
	if Game.can_act():
		var acts := Kit.flow([], 6)
		for m in (["strengthen", "weaken", "fund", "leave"] if bool(p.member) else ["join"]):
			acts.add_child(Panels.act("society.health_pact", {"method": m, "budget": 0.0004} if m == "fund" else {"method": m}, Kit.t("choice.health_pact.method." + m)))
		add(acts)

func _hospitals() -> void:
	var s: Variant = await get_data("society.hospitals")
	if s == null:
		add(Kit.para(Kit.t("ui.hospitals.early"), 15))
		return
	var one := func(x: Variant) -> String: return I18n.num(float(x), 1)
	var cell := func(x: String, color := Look.TEXT) -> Control: return Cards.skip(Kit.number(x, color, 14))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.hospitals.load"), _pct(s.load), Look.score(4.0 * (0.95 - float(s.load))), "", "hospital_load"),
		Kit.stat(Kit.t("ui.hospitals.wait"), Kit.t("ui.hospitals.weeks", {"n": one.call(s.wait)}), Look.score(float(s.wait_start) / maxf(float(s.wait), 0.1) - 1.0), "", "hospital_wait"),
		Kit.stat(Kit.t("ui.hospitals.queue"), _people(s.queue), Look.TEXT, "", "waiting_list"),
		Kit.stat(Kit.t("ui.hospitals.avoidable"), I18n.num(float(s.avoidable_per_100k), 0), Look.score(1.0 - float(s.avoidable_per_100k) / maxf(float(s.avoidable_per_100k_start), 1.0)), "", "avoidable_deaths"),
		Kit.stat(Kit.t("ui.hospitals.beds"), one.call(s.beds_per_1000), Look.TEXT, "", "hospital_beds"),
		Kit.stat(Kit.t("ui.hospitals.minutes"), Kit.t("ui.hospitals.min", {"n": I18n.num(float(s.minutes), 0)}), Look.TEXT, "", "rescue_minutes"),
		Kit.stat(Kit.t("ui.hospitals.medicines"), _pct(s.medicines), Look.score(4.0 * (float(s.medicines) - 0.95)), "", "medicine_supply"),
		Kit.stat(Kit.t("ui.hospitals.private"), _pct(s["private"]), Look.TEXT, "", "private_care"),
	], 26))
	add(Cards.skip(Kit.dim(Kit.t("ui.hospitals.start", {"beds": one.call(s.beds_per_1000_start), "wait": one.call(s.wait_start), "lost": I18n.num(float(s.avoidable_per_100k_start), 0)}), 14)))
	if float(s.strike) > 0.0:
		add(Kit.para(Kit.t("ui.hospitals.strike", {"n": _pct(s.strike)}), 15, Look.RED))
	section(Kit.t("ui.hospitals.staff"))
	var staff: Array = []
	for x in s.staff:
		staff.append([Kit.term(Kit.t("ui.hospitals.kind." + str(x.kind)), "medical_staff"), cell.call(one.call(x.per_1000), Look.TEXT), cell.call(one.call(x.per_1000_start), Look.TEXT_DIM), cell.call(_pct(maxf(float(x.vacant), 0.0)), Look.TEXT), cell.call(I18n.num(float(x["new"]), 0), Look.TEXT), cell.call(I18n.num(float(x.left), 0), Look.TEXT), cell.call(I18n.num(float(x.came), 0), Look.TEXT)])
	add(Kit.table(["", Kit.t("ui.hospitals.head.per"), Kit.t("ui.hospitals.head.start"), Kit.t("ui.hospitals.head.vacant"), Kit.t("ui.hospitals.head.new"), Kit.t("ui.hospitals.head.left"), Kit.t("ui.hospitals.head.came")], staff, [1.3, 0.8, 0.9, 0.9, 0.9, 1.0, 1.1], ["", "medical_staff", "medical_staff", "medical_staff", "medical_staff", "medical_staff", "medical_staff"]))
	add(Kit.meter(Kit.t("ui.hospitals.pay"), clampf(float(s.pay) / maxf(float(s.pay_expected), 0.01), 0.0, 1.0), Look.BLUE, "", "medical_pay"))
	add(Kit.meter(Kit.t("ui.hospitals.anger"), s.anger, Look.RED, "", "medical_anger"))
	if not s.gone_to.is_empty() and float(s.staff[0].left) >= 1.0:
		var to := Kit.flow([Cards.attach(Kit.text(Kit.t("ui.hospitals.gone_to"), 14, Look.TEXT_DIM), "medical_staff")], 8)
		for x in s.gone_to:
			to.add_child(Cards.skip(Kit.text("%s %s" % [Game.country_name(int(x.country)), I18n.num(float(x.people), 0)], 14, Look.TEXT_DIM)))
		add(to)
	section(Kit.t("ui.hospitals.causes"))
	add(Cards.skip(Kit.dim(Kit.t("ui.hospitals.causes.about"), 14)))
	var causes: Array = s.causes.duplicate()
	causes.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.per_100k) > float(y.per_100k))
	for x in causes:
		add(Kit.row([Kit.wide(Kit.term(Kit.t("cause_of_death." + str(x.cause)), "death_cause." + str(x.cause)), 1.6), Cards.skip(Kit.bar(float(x.per_100k) / maxf(float(causes[0].per_100k), 0.1), Look.RED)), Kit.fixed(cell.call(one.call(x.per_100k), Look.TEXT), 60)]))
	section(Kit.t("ui.hospitals.regions"))
	var regions: Array = s.regions.duplicate()
	regions.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.load) > float(y.load))
	var rows: Array = []
	for x in regions.slice(0, 40):
		rows.append([Kit.entity("region:%d" % int(x.id), str(x.name)), cell.call(one.call(x.beds), Look.TEXT), cell.call(_pct(x.load), Look.score(4.0 * (0.95 - float(x.load)))), cell.call(one.call(x.wait), Look.TEXT), cell.call(Kit.t("ui.hospitals.min", {"n": I18n.num(float(x.minutes), 0)}), Look.TEXT), cell.call(I18n.num(float(x.avoidable_per_100k), 0), Look.TEXT), Panels.act("economy.project", {"region": int(x.id), "kind": "hospital", "size": 800}, Kit.t("ui.hospitals.build")) if Game.can_act() else Kit.text("")])
	add(Kit.table([Kit.t("ui.hospitals.head.region"), Kit.t("ui.hospitals.head.beds"), Kit.t("ui.hospitals.head.load"), Kit.t("ui.hospitals.head.wait"), Kit.t("ui.hospitals.head.minutes"), Kit.t("ui.hospitals.head.lost"), ""], rows, [1.5, 0.7, 0.8, 0.8, 0.8, 1.0, 1.1], ["", "hospital_beds", "hospital_load", "hospital_wait", "rescue_minutes", "avoidable_deaths", ""]))
	await _roads()
	await _insurers()
	section(Kit.t("ui.hospitals.access"))
	add(Kit.dim(Kit.t("ui.hospitals.access.about"), 14))
	var folk: Array = []
	for x in s.groups:
		folk.append([Cards.skip(Kit.text(str(x.name), 15)), cell.call(_pct(x.insured), Look.TEXT), cell.call(_pct(x.pays), Look.TEXT), cell.call(_pct(x.without), Look.score(-3.0 * float(x.without)))])
	add(Kit.table(["", Kit.t("ui.hospitals.head.insured"), Kit.t("ui.hospitals.head.pays"), Kit.t("ui.hospitals.head.without")], folk, [1.6, 0.8, 0.8, 0.9], ["", "private_care", "private_care", "private_care"]))
	if Game.can_act():
		section(Kit.t("ui.hospitals.act"))
		add(Kit.flow([Panels.act("society.health_care", {"pay": minf(float(s.tools.pay) + 0.2, 1.0)}, Kit.t("param.society.health_care.pay") + " +"), Panels.act("society.health_care", {"training": minf(float(s.tools.training) + 0.2, 1.0)}, Kit.t("param.society.health_care.training") + " +")], 6))

func _roads() -> void:
	var s: Variant = await get_data("society.roads")
	if s == null:
		return
	section(Kit.t("ui.roads"))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.roads.rate"), I18n.num(float(s.rate), 1), Look.score(1.0 - float(s.rate) / maxf(float(s.rate_start), 0.1)), "", "road_deaths"),
		Cards.skip(Kit.stat(Kit.t("ui.roads.killed"), I18n.num(float(s.killed) * 1000.0, 0))),
		Cards.skip(Kit.stat(Kit.t("ui.roads.injured"), I18n.num(float(s.injured) * 1000.0, 0))),
	], 26))
	add(Cards.skip(Kit.dim(Kit.t("ui.roads.about"), 14)))
	for x in s.parts:
		add(Cards.skip(Kit.row([Kit.wide(Kit.text(Kit.t("road_risk." + str(x.risk)), 15)), Kit.signed_bar(clampf(-float(x.change), -1.0, 1.0)), Kit.fixed(Kit.number(I18n.percent(float(x.change), 0), Look.score(-3.0 * float(x.change)), 14), 60)])))

func _insurers() -> void:
	var s: Variant = await get_data("society.insurers")
	if s == null:
		return
	section(Kit.t("ui.insurers"))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.insurers.price"), I18n.local(float(s.price)), Look.TEXT, "", "health_premium"),
		Kit.stat(Kit.t("ui.insurers.without"), _pct(s.without, 1), Look.score(-5.0 * float(s.without)), "", "uninsured"),
		Cards.skip(Kit.stat(Kit.t("ui.insurers.premiums"), I18n.local(float(s.premiums) * 1e9))),
		Cards.skip(Kit.stat(Kit.t("ui.insurers.claims"), I18n.local(float(s.claims) * 1e9))),
		Cards.skip(Kit.stat(Kit.t("ui.insurers.balance"), I18n.local(float(s.balance) * 1e9))),
		Cards.skip(Kit.stat(Kit.t("ui.insurers.months"), I18n.num(float(s.months), 1))),
	], 26))
	if float(s.unpaid) > 0.01:
		add(Cards.skip(Kit.para(Kit.t("ui.insurers.unpaid", {"n": _pct(s.unpaid)}), 15, Look.RED)))
	var rows: Array = []
	for x in s.groups:
		rows.append([Cards.skip(Kit.text(str(x.name), 15)), Kit.text(_pct(x.state), 15), Kit.text(_pct(x.insured), 15), Kit.text(_pct(x.without), 15)])
	add(Kit.table(["", Kit.t("ui.insurers.head.state"), Kit.t("ui.insurers.head.insured"), Kit.t("ui.insurers.head.without")], rows, [1.6, 0.8, 0.8, 0.9], ["", "uninsured", "uninsured", "uninsured"]))

func _justice() -> void:
	var now := serial()
	var s: Variant = await get_data("society.prisons")
	if s == null:
		if now == serial():
			add(Cards.skip(Kit.dim(Kit.t("ui.justice.none"), 15)))
		return
	var many := func(x: Variant) -> String: return _people(float(x) / 1000.0)
	add(Kit.flow([
		Kit.stat(Kit.t("ui.justice.inmates"), many.call(s.inmates), Look.TEXT, "", "inmates"),
		Kit.stat(Kit.t("ui.justice.rate"), I18n.num(float(s.rate), 0), Look.TEXT, "", "prisoners"),
		Kit.stat(Kit.t("ui.justice.places"), many.call(s.capacity), Look.TEXT, "", "prison_places"),
		Kit.stat(Kit.t("ui.justice.crowding"), _pct(s.crowding), Look.score(4.0 * (1.0 - maxf(float(s.crowding), 1.0))), "", "prison_crowding"),
		Kit.stat(Kit.t("ui.justice.cost"), I18n.local(float(s.cost)), Look.TEXT, "", "prison_bill"),
		Kit.stat(Kit.t("ui.justice.term"), Kit.t("ui.justice.months", {"n": I18n.num(float(s.stay), 1)}), Look.TEXT, "", "prison_term"),
		Kit.stat(Kit.t("ui.justice.reoffend"), _pct(s.reoffend), Look.TEXT, "", "reoffending"),
	], 26))
	add(Cards.attach(Kit.dim(Kit.t("ui.justice.flow", {"a": many.call(s.entered), "b": many.call(s.left)}), 14), "inmate_make_up"))
	if absf(float(s.crime_effect)) >= 0.005:
		add(Cards.attach(Kit.para(Kit.t("ui.justice.effect_more" if float(s.crime_effect) < 0.0 else "ui.justice.effect_less", {"n": _pct(absf(float(s.crime_effect)), 1)}), 15), "prisoners"))
	if int(s.riots) > 0:
		add(Cards.attach(Kit.para(Kit.t("ui.justice.riots", {"n": int(s.riots), "date": I18n.date(int(s.riot))}), 15, Look.RED), "prison_crowding"))
	if int(s.named) > 0:
		add(Cards.attach(Kit.dim(Kit.t("ui.justice.named", {"n": int(s.named)}), 14), "inmate_make_up"))
	if s.ruling != null:
		add(Cards.attach(Kit.para(Kit.t("ui.justice.ruling", {"date": I18n.date(int(s.ruling)), "n": I18n.local(float(s.redress))}), 15, Look.RED), "prison_crowding"))
	section(Kit.t("ui.justice.by_cause"))
	add(Cards.attach(Kit.dim(Kit.t("ui.justice.by_cause.about", {"n": _pct(s.remand)}), 14), "inmate_make_up"))
	for x in s.causes:
		var term := Kit.t("ui.justice.months", {"n": I18n.num(float(x.months), 0)}) if float(x.months) > 0.0 else ""
		add(Cards.attach(Kit.row([Kit.wide(Kit.para(Kit.t("freed." + str(x.id)), 15), 1.6), Kit.bar(float(x.inmates) / maxf(float(s.inmates), 1.0), Look.AMBER), Kit.fixed(Kit.number(many.call(x.inmates), Look.TEXT, 14), 90), Kit.fixed(Kit.number(term, Look.TEXT_DIM, 13), 80), Kit.fixed(Kit.text(Kit.t("ui.justice.returns", {"n": _pct(x.returns)}) if float(x.returns) > 0.0 else "", 13, Look.TEXT_DIM), 100)]), "prison_cause/" + str(x.id)))
	if not bool(s.causes_known):
		add(Cards.attach(Kit.dim(Kit.t("ui.justice.mix_estimate"), 14), "inmate_make_up"))
	section(Kit.t("ui.justice.made"))
	add(Cards.attach(Kit.dim(Kit.t("ui.justice.made.about"), 14), "inmate_make_up"))
	var made := Kit.flow([], 26)
	for x in s.made:
		made.add_child(Kit.stat(Kit.t("ui.justice.made." + str(x.id)), _pct(x.share) if bool(x.known) else Kit.t("ui.justice.about", {"n": _pct(x.share)})))
	made.add_child(Kit.stat(Kit.t("ui.justice.staff"), many.call(s.staff.people)))
	made.add_child(Kit.stat(Kit.t("ui.justice.deaths"), many.call(s.deaths)))
	add(Cards.attach(made, "inmate_make_up"))
	if float(s.staff.people) < 0.97 * float(s.staff.needed):
		add(Cards.attach(Kit.para(Kit.t("ui.justice.staff.short", {"n": many.call(float(s.staff.needed) - float(s.staff.people))}), 15, Look.RED), "inmate_make_up"))
	section(Kit.t("ui.justice.courts"))
	var wait := func(x: Variant) -> String: return Kit.t("ui.justice.months", {"n": I18n.num(float(x), 1)})
	add(Kit.flow([
		Kit.stat(Kit.t("ui.justice.backlog"), wait.call(s.courts.backlog) if bool(s.courts.known) else Kit.t("ui.justice.about", {"n": wait.call(s.courts.backlog)}), Look.TEXT, "", "court_backlog"),
		Kit.stat(Kit.t("ui.justice.wait"), wait.call(s.courts.remand_months), Look.TEXT, "", "remand_wait"),
	], 26))
	var queue := float(s.courts.backlog) / maxf(float(s.courts.backlog_start), 0.1)
	if absf(queue - 1.0) > 0.1:
		add(Cards.attach(Kit.para(Kit.t("ui.justice.courts.longer" if queue > 1.0 else "ui.justice.courts.shorter", {"n": I18n.num(float(s.courts.backlog_start), 1)}), 15), "court_backlog"))
	section(Kit.t("ui.justice.amnesty"))
	add(Kit.dim(Kit.t("ui.justice.amnesty.about"), 14))
	var draft := Kit.col(6)
	var rows: Array = []
	for x in s.options:
		if float(x.share) < 0.0005:
			continue
		var name := Kit.t("freed." + str(x.who))
		if int(x.months) > 0:
			name = Kit.t("ui.justice.short", {"n": int(x.months)})
		var act: Control = Kit.text("")
		if Game.can_act():
			if bool(x.by_law):
				act = Kit.row([Panels.act("society.amnesty", {"who": x.who, "months": int(x.months), "share": floorf(1000.0 * float(s.pardon_limit) / float(x.share)) / 1000.0}, Kit.t("ui.justice.pardon")), Cards.attach(_bill(x, name, draft), "amnesty_forecast")], 4)
			else:
				act = Panels.act("society.amnesty", {"who": x.who, "months": int(x.months), "share": 1.0}, Kit.t("ui.justice.release"))
		rows.append([Kit.text(name, 15), Kit.number(many.call(x.freed), Look.TEXT, 14), Kit.number(_shift(float(x.crime)), Look.score(-5.0 * float(x.crime)), 14), act])
	add(Cards.attach(Kit.table([Kit.t("ui.justice.amnesty.head.who"), Kit.t("ui.justice.amnesty.head.freed"), Kit.t("ui.justice.amnesty.head.crime"), ""], rows, [1.0, 0.0, 0.0, 0.0]), "amnesty_forecast"))
	add(draft)

func _bill(x: Dictionary, name: String, out: Control) -> Button:
	return Cards.attach(Kit.button(Kit.t("ui.justice.bill"), func() -> void:
		Kit.clear(out)
		out.add_child(LawVote.create({"title": Kit.t("ui.justice.amnesty") + ": " + name, "text": "", "ops": [{"op": "amnesty", "who": x.who, "share": 1.0, "months": int(x.months)}], "changes": []}))), "amnesty")

func _shift(x: float) -> String:
	return Kit.signed(x) + "%"

func _people(x: Variant) -> String:
	var n := float(x)
	return I18n.num(n / 1000.0, 2) + " " + Kit.t("unit.million") if n >= 1000.0 else (I18n.num(n, 1) + " " + Kit.t("unit.thousand") if n >= 1.0 else I18n.num(n * 1000.0, 0))

func _plague_card(g: Dictionary) -> Control:
	var c := Kit.col(6)
	var topic := "pathogen/%d" % int(g.id)
	var head: Array = [Kit.text(str(g.name), 18, Look.TEXT, Look.serif_bold), Kit.wide(Kit.dim(str(g.kind_name), 14)), Kit.number(I18n.date(int(g.since)), Look.TEXT_DIM, 14)]
	c.add_child(Kit.told(head, topic))
	if g.over != null:
		c.add_child(Kit.dim(Kit.t("ui.society.plague_over" if not bool(g.endemic) else "ui.society.plague_endemic"), 14))
	var span := func(r: Array, f: Callable) -> String: return f.call(r[0]) if absf(float(r[1]) - float(r[0])) < 0.02 * absf(float(r[1])) else "%s – %s" % [f.call(r[0]), f.call(r[1])]
	c.add_child(Kit.flow([
		Kit.stat("R0", span.call(g.r0_range, func(x: Variant) -> String: return I18n.num(float(x), 1)), Look.TEXT, "", topic),
		Kit.stat(Kit.t("ui.society.lethality"), span.call(g.lethality_range, func(x: Variant) -> String: return _pct(x, 2)), Look.TEXT, "", topic),
		Kit.stat(Kit.t("ui.society.knowledge"), _pct(g.lore), Look.TEXT, "", "pathogen_knowledge"),
		Kit.stat(Kit.t("ui.society.world_dosed"), _pct(g.world_dosed), Look.TEXT, "", topic),
		Kit.stat(Kit.t("ui.society.dead_total"), I18n.num(float(g.dead) * 1000.0, 0), Look.RED, "", topic),
		Kit.stat(Kit.t("ui.society.countries"), str(int(g.countries)), Look.TEXT, "", topic),
		Kit.stat(Kit.t("ui.society.strain"), str(int(g.strain)), Look.TEXT, "", topic),
	], 24))
	c.add_child(Kit.row([Kit.wide(Kit.term(Kit.t("ui.society.origin") + ": ", topic)), Kit.entity(str(g.origin), str(g.origin_name), 15)]))
	if bool(g.lab):
		c.add_child(Kit.dim(Kit.t("ui.society.lab"), 14))
	if float(g.lore) < 0.6:
		c.add_child(Kit.dim(Kit.t("ui.society.unsure"), 14))
	if g.known != null:
		c.add_child(Kit.dim(Kit.t("ui.society.steps"), 14))
		for k in ["known", "genome", "test", "trial", "drug", "vaccine", "half"]:
			var done: bool = g[k] != null
			c.add_child(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.step." + k), 15, Look.TEXT if done else Look.TEXT_DIM)), Kit.number(I18n.date(int(g[k])) if done else Kit.t("ui.society.not_yet"), Look.GREEN if done else Look.TEXT_DIM, 14)], topic))
		if int(g.team) > 1 and g.vaccine == null:
			c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.team", {"n": int(g.team)}), 14), topic))
	if g.vaccine != null:
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.vaccine_ready", {"date": I18n.date(int(g.vaccine)), "country": str(g.maker)}), 14), topic))
	elif not g.race.is_empty():
		for r in g.race.slice(0, 3):
			c.add_child(Kit.row([Kit.wide(Panels.country(int(str(r.country).get_slice(":", 1)), 15)), Cards.attach(Kit.bar(r.progress, Look.GREEN), topic)]))
	var spots: Array = g.regions
	if not spots.is_empty():
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.hotspots") + ": " + str(spots.size()), 13), topic))
	for x in g.worst.slice(0, 8):
		c.add_child(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(I18n.num(float(x.new) * 1000.0, 0), Look.TEXT_DIM, 14, topic), Kit.number(I18n.num(float(x.per_million), 0) + " / mln", Look.RED, 14, topic)]))
	return Kit.card(c)

func _generations() -> void:
	var g: Variant = await get_data("society.generations")
	if g == null:
		return
	add(Kit.dim(Kit.t("ui.society.generations.about"), 15))
	add(Kit.dim(Kit.t("ui.society.estimated"), 13))
	for x in g.cohorts:
		var c := Kit.col(5)
		c.add_child(Kit.told([Kit.wide(Kit.text("%d–%d" % [int(x.born), int(x.until)], 17, Look.TEXT, Look.ui_bold)), Kit.dim(Kit.t("ui.society.age", {"a": int(x.age[0]), "b": int(x.age[1])}), 14), Kit.number(I18n.num(float(x.size) / 1000.0, 2) + " " + Kit.t("unit.million"))], "generation/%d" % int(x.born)))
		for m in x.marks:
			c.add_child(Kit.told([Kit.wide(Kit.para("%s · %s" % [m.name, m.text] if str(m.text) != "" else str(m.name), 14)), Kit.bar(m.weight, Look.AMBER)], "mark." + str(m.kind)))
		c.add_child(Compass.of(x.views, [0.0, 0.0, 0.0, 0.0]))
		c.add_child(Kit.row([Kit.wide(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.cohort_trust"), 15)), _signed_change(x.trust, 0.0)], "generation_trust/%d" % int(x.born))), Kit.wide(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.cohort_protest"), 15)), _signed_change(x.protest, 0.0)], "generation_protest/%d" % int(x.born)))]))
		var votes := Kit.flow([], 8)
		for v in x.votes:
			votes.add_child(Kit.row([Panels.party_tag({"name": v.name, "color": v.color, "short": v.name, "ref": v.party}), Kit.number(_pct(v.share), Look.TEXT_DIM, 14, "generation_votes")], 5))
		c.add_child(votes)
		if not x.foes.is_empty():
			var names: Array = []
			for f in x.foes:
				names.append("%s (%s)" % [f.name, Kit.signed(float(f.feeling))])
			c.add_child(Cards.attach(Kit.dim(Kit.t("ui.society.foes") + ": " + ", ".join(names), 13), "generation_foes"))
		add(Kit.card(c))
	if not g.live.is_empty():
		section(Kit.t("ui.society.live_marks"))
		for l in g.live.slice(0, 10):
			add(Kit.told([Kit.wide(Kit.text("%d · %s" % [int(l.year), str(l.name)], 15)), Kit.bar(l.weight, Look.AMBER)], "mark." + str(l.kind)))
