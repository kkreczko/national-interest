extends PanelBase

func title() -> String:
	return Kit.t("panel.society")

func tabs() -> Array:
	return ["opinion", "groups", "services", "population", "faith", "health", "generations"]

func fill(t: String) -> void:
	match t:
		"opinion": await _opinion()
		"groups": await _groups()
		"population": await _population()
		"services": add(Institutions.new())
		"faith": await _faith()
		"health": await _health()
		"generations": await _generations()

func _opinion() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("metric.mood"), I18n.percent(s.mood, 0), Look.score(s.mood * 2 - 1)),
		Kit.stat(Kit.t("metric.trust"), I18n.percent(s.trust, 0), Look.score(s.trust * 2 - 1)),
		Kit.stat(Kit.t("ui.cohesion"), I18n.percent(s.cohesion, 0)),
		Kit.stat(Kit.t("ui.strikes"), I18n.percent(s.strikes, 0), Look.score(-s.strikes)),
	], 28))
	section(Kit.t("ui.approval_why"))
	add(Kit.reasons(s.drivers))
	section(Kit.t("ui.issues"))
	for i in s.issues.slice(0, 8):
		add(Kit.meter(i.text, i.weight, Look.AMBER))
	if not s.unrest.is_empty():
		section(Kit.t("ui.unrest"))
		for u in s.unrest:
			add(Kit.row([Kit.wide(Kit.entity("region:%d" % int(u.region), u.name)), Kit.bar(u.value, Look.RED), Panels.act("society.calm", {"region": int(u.region)}) if not Game.action_def("society.calm").is_empty() else Kit.fill()]))
	add(Kit.flow(_actions("society."), 6))
	add(Kit.flow([_layer("approval"), _layer("mood"), _layer("unrest"), _layer("radicalism")], 6))

func _actions(prefix: String) -> Array:
	return Game.defs.actions.filter(func(a: Dictionary) -> bool: return str(a.id).begins_with(prefix) and not a.editor).map(func(a: Dictionary) -> Button: return Panels.act(a.id))

func _layer(l: String) -> Button:
	return Kit.button(Kit.t("ui.on_map") + ": " + Kit.t("layer." + l), func() -> void: Game.show_layer(l))

func _groups() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.dim(Kit.t("ui.groups.about"), 15))
	for g in s.groups:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.text(g.name, 17, Look.TEXT, Look.ui_bold)), Kit.text(I18n.num(g.size / 1000.0, 1) + " " + Kit.t("unit.million"), 14, Look.TEXT_DIM)]))
		c.add_child(Kit.meter(Kit.t("metric.approval"), g.approval, Look.GREEN if g.approval >= 0.45 else Look.RED))
		c.add_child(Kit.meter(Kit.t("metric.mood"), g.mood))
		c.add_child(Kit.meter(Kit.t("ui.radicalism"), g.radicalism, Look.RED))
		c.add_child(Compass.of(g.views, s.stance))
		add(Kit.card(c))

func _population() -> void:
	var p: Variant = await get_data("society.population")
	if p == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("metric.population"), I18n.num(p.total / 1e3, 2) + " " + Kit.t("unit.million")),
		Kit.stat(Kit.t("ui.births"), I18n.num(p.births, 0) + " " + Kit.t("unit.thousand")),
		Kit.stat(Kit.t("ui.deaths"), I18n.num(p.deaths, 0) + " " + Kit.t("unit.thousand")),
	], 28))
	add(Kit.dim(Kit.t("ui.pyramid.legend")))
	var y := Pyramid.new()
	y.ages = p.ages
	add(y)
	add(Kit.meter(Kit.t("metric.education"), p.education))
	add(Kit.meter(Kit.t("metric.health"), p.health))
	section(Kit.t("ui.graduates"))
	for k in p.graduates:
		add(Kit.row([Kit.wide(Kit.text(Kit.t("graduates." + k))), Kit.number(I18n.num(p.graduates[k], 1) + " " + Kit.t("unit.thousand"))]))
	await _refuge()

func _refuge() -> void:
	var r: Variant = await get_data("society.refuge")
	if r == null:
		return
	section(Kit.t("ui.society.refuge"))
	var mln := func(x: Variant) -> String: return I18n.num(float(x) / 1000.0, 2) + " " + Kit.t("unit.million")
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.displaced"), mln.call(r.displaced), Look.AMBER if float(r.displaced) > 0.0 else Look.TEXT, Kit.t("ui.society.displaced.about")),
		Kit.stat(Kit.t("ui.society.abroad"), mln.call(r.abroad)),
		Kit.stat(Kit.t("ui.society.guests"), mln.call(r.guests)),
		Kit.stat(Kit.t("ui.society.refuge_strain"), _pct(r.strain), Look.score(-float(r.strain))),
	], 26))
	if float(r.cost) > 0.0 or float(r.camps) > 0.0:
		add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.society.refuge_cost"), 15)), Kit.number(I18n.local(float(r.cost)))]))
	if float(r.closed) > 0.05:
		add(Kit.dim(Kit.t("ui.society.border_shut"), 14))
	for x in r.hosted.slice(0, 6):
		add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(mln.call(x.people), Look.TEXT_DIM, 14)]))
	if not r.ours.is_empty():
		add(Kit.dim(Kit.t("ui.society.ours_abroad"), 14))
		for x in r.ours.slice(0, 6):
			add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(mln.call(x.people), Look.TEXT_DIM, 14)]))
	for x in r.danger.slice(0, 5):
		add(Kit.row([Kit.wide(Kit.link(str(x.name), _region.bind(int(str(x.region).get_slice(":", 1))), 15)), Kit.bar(x.danger, Look.RED)]))
	if Game.can_act():
		var acts := Kit.flow([], 6)
		for m in [["open", 0.0], ["camps", 0.003], ["close", 0.0]]:
			acts.add_child(Panels.act("society.refugees", {"method": m[0], "budget": m[1]}, Kit.t("choice.refugees.method." + str(m[0]))))
		add(acts)

func _pct(x: Variant, n := 0) -> String:
	return I18n.percent(float(x), n)

func _signed_change(now: Variant, start: Variant) -> Control:
	var d := float(now) - float(start)
	return Kit.number(Kit.signed(d) + (" pkt" if I18n.lang == "pl" else " pts"), Look.score(-d) if absf(d) > 0.005 else Look.TEXT_DIM, 14)

func _faith() -> void:
	var f: Variant = await get_data("society.faith")
	if f == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.practice"), _pct(f.practice), Look.TEXT, Kit.t("ui.society.practice.about")),
		Kit.stat(Kit.t("ui.society.role"), _pct(f.role)),
		Kit.stat(Kit.t("ui.society.sectarian"), _pct(f.tension), Look.score(-float(f.tension))),
		Kit.stat(Kit.t("ui.society.attacks"), str(int(f.attacks)), Look.RED if int(f.attacks) > 0 else Look.TEXT),
	], 26))
	add(Kit.dim(Kit.t("ui.society.estimated"), 13))
	section(Kit.t("ui.society.faiths"))
	for x in f.faiths:
		var c := Kit.col(4)
		var head: Array = [Kit.wide(Kit.text(x.name, 17, Look.TEXT, Look.ui_bold)), Kit.number(_pct(x.share, 1))]
		if bool(x.main):
			head.insert(1, Kit.dim(Kit.t("ui.society.main"), 13))
		c.add_child(Kit.row(head))
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.society.pressure"), 15)), Kit.signed_bar(-float(x.pressure)), Kit.fixed(Kit.number(Kit.signed(-float(x.pressure)), Look.score(-float(x.pressure)), 14), 52)]))
		if float(x.extremism) > 0.02:
			c.add_child(Kit.meter(Kit.t("ui.society.extremism"), x.extremism, Look.RED))
		if not x.kin.is_empty():
			var names: Array = []
			for k in x.kin:
				names.append("%s (%s)" % [k.name, Kit.signed(float(k.relation))])
			c.add_child(Kit.dim(Kit.t("ui.society.kin") + ": " + ", ".join(names), 13))
		add(Kit.card(c))
	if not f.laws.is_empty():
		section(Kit.t("ui.society.laws"))
		for l in f.laws:
			add(Kit.row([Kit.wide(Kit.para(l.text, 15)), Kit.number(I18n.date(int(l.since)), Look.TEXT_DIM, 14)]))
	section(Kit.t("ui.society.churches"))
	for h in f.churches:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.text(h.name, 17, Look.TEXT, Look.ui_bold)), Kit.number(Kit.t("ui.society.influence") + " " + _pct(h.influence)), _signed_change(h.stance, h.stance_start)]))
		if h.leader != null:
			c.add_child(Kit.row([Kit.entity(str(h.leader), str(h.leader_name))]))
		c.add_child(Kit.meter(Kit.t("ui.society.stance"), (float(h.stance) + 1.0) / 2.0, Look.GREEN if float(h.stance) >= 0.0 else Look.RED))
		if float(h.funding) > 0.0:
			c.add_child(Kit.dim(Kit.t("ui.society.funding") + ": " + I18n.local(float(h.budget)), 13))
		if h.captured != null and float(h.captured) > 0.02:
			c.add_child(Kit.meter(Kit.t("ui.society.captured"), h.captured, Look.AMBER))
		if Game.can_act():
			var fl := Kit.flow([], 6)
			for m in ["dialogue", "fund", "control", "repress"]:
				fl.add_child(Panels.act("society.clergy", {"faith": h.faith, "method": m}, Kit.t("choice.clergy.method." + m)))
			c.add_child(fl)
		add(Kit.card(c))
	if not f.sponsors.is_empty():
		section(Kit.t("ui.society.sponsors"))
		for sp in f.sponsors:
			add(Kit.row([Kit.wide(Kit.text("%s · %s" % [sp.name, sp.faith], 15)), Kit.number(I18n.date(int(sp.until)), Look.TEXT_DIM, 14)]))
	section(Kit.t("ui.society.regions"))
	var rows: Array = []
	for r in f.regions:
		var names: Array = []
		for pair in r.faiths.slice(0, 3):
			names.append("%s %s" % [Kit.t("faith." + str(pair[0])), _pct(pair[1])])
		rows.append([Kit.link(r.name, _region.bind(int(r.id)), 15), Kit.dim(", ".join(names), 13), Kit.bar(r.practice), Kit.bar(r.tension, Look.RED)])
	add(Kit.table([Kit.t("ui.region"), Kit.t("ui.society.faiths"), Kit.t("ui.society.practice"), Kit.t("ui.society.tension")], rows, [1.4, 2.2, 0.8, 0.8]))

func _region(r: int) -> void:
	Game.open_panel.emit("region", {"region": r})

func _health() -> void:
	var h: Variant = await get_data("society.health")
	if h == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.cases"), I18n.num(float(h.cases), 1) + " " + Kit.t("unit.thousand"), Look.RED if float(h.cases) > 0.0 else Look.TEXT),
		Kit.stat(Kit.t("ui.society.dead_month"), I18n.num(float(h.dead) * 1000.0, 0), Look.RED if float(h.dead) > 0.0 else Look.TEXT),
		Kit.stat(Kit.t("ui.society.hospitals"), _pct(h.load), Look.RED if float(h.load) > 1.0 else Look.TEXT),
		Kit.stat(Kit.t("ui.society.dosed"), _pct(h.dosed)),
		Kit.stat(Kit.t("ui.society.activity"), _pct(h.activity), Look.score(float(h.activity) - 1.0)),
	], 26))
	section(Kit.t("ui.society.measures"))
	for k in h.levels:
		var now := float(h.levels[k])
		var cells: Array = [Kit.wide(Kit.text(Kit.t("param.society.health_policy." + k), 15)), Kit.bar(now, Look.RED if k == "secrecy" else Look.BLUE), Kit.fixed(Kit.number(_pct(now), Look.TEXT_DIM, 14), 46)]
		if Game.can_act():
			cells.append(Panels.act("society.health_policy", {k: minf(now + 0.3, 1.0)}, Kit.t("ui.society.raise")))
			if now > 0.0:
				cells.append(Panels.act("society.health_policy", {k: maxf(now - 0.3, 0.0)}, Kit.t("ui.society.lower")))
		add(Kit.row(cells))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.society.compliance"), _pct(h.compliance)),
		Kit.stat(Kit.t("ui.society.fatigue"), _pct(h.fatigue), Look.score(-float(h.fatigue))),
		Kit.stat(Kit.t("ui.society.doubt"), _pct(h.doubt), Look.score(-float(h.doubt))),
		Kit.stat(Kit.t("ui.society.cost"), I18n.local(float(h.cost))),
	], 26))
	if Game.can_act():
		var shots := Kit.flow([], 6)
		for m in [["research", 0.001], ["buy", 0.002], ["share", 0.0005]]:
			shots.add_child(Panels.act("society.vaccines", {"method": m[0], "budget": m[1]}, Kit.t("action.society.vaccines") + ": " + Kit.t("choice.vaccines.method." + str(m[0]))))
		add(shots)
	section(Kit.t("ui.society.plagues"))
	if h.plagues.is_empty():
		add(Kit.dim(Kit.t("ui.society.no_plague"), 15))
	for g in h.plagues:
		add(_plague_card(g))
	section(Kit.t("ui.society.ills"))
	var ills: Dictionary = h.ills
	add(Kit.meter(Kit.t("ui.society.addiction"), clampf(float(ills.addiction) - 0.5, 0.0, 1.0), Look.RED, Kit.t("ui.society.addiction.about")))
	add(Kit.meter(Kit.t("ui.society.resistance"), ills.resistance, Look.RED))
	add(Kit.meter(Kit.t("ui.society.elder_care"), clampf(float(ills.elder_care), 0.0, 1.0), Look.AMBER))
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.society.overdoses"), 15)), Kit.number(I18n.num(float(ills.overdoses) * 1000.0, 0))]))

func _plague_card(g: Dictionary) -> Control:
	var c := Kit.col(6)
	var head: Array = [Kit.text(str(g.name), 18, Look.TEXT, Look.serif_bold), Kit.wide(Kit.dim(str(g.kind_name), 14)), Kit.number(I18n.date(int(g.since)), Look.TEXT_DIM, 14)]
	c.add_child(Kit.row(head))
	if g.over != null:
		c.add_child(Kit.dim(Kit.t("ui.society.plague_over" if not bool(g.endemic) else "ui.society.plague_endemic"), 14))
	c.add_child(Kit.flow([
		Kit.stat("R0", I18n.num(float(g.r0), 2)),
		Kit.stat(Kit.t("ui.society.lethality"), _pct(g.lethality, 2)),
		Kit.stat(Kit.t("ui.society.dead_total"), I18n.num(float(g.dead) * 1000.0, 0), Look.RED),
		Kit.stat(Kit.t("ui.society.countries"), str(int(g.countries))),
		Kit.stat(Kit.t("ui.society.strain"), str(int(g.strain))),
	], 24))
	c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.society.origin") + ": ", 15)), Kit.link(str(g.origin_name), _region.bind(int(str(g.origin).get_slice(":", 1))), 15)]))
	if bool(g.lab):
		c.add_child(Kit.dim(Kit.t("ui.society.lab"), 14))
	if g.vaccine != null:
		c.add_child(Kit.dim(Kit.t("ui.society.vaccine_ready", {"date": I18n.date(int(g.vaccine)), "country": str(g.maker)}), 14))
	elif not g.race.is_empty():
		for r in g.race.slice(0, 3):
			c.add_child(Kit.row([Kit.wide(Panels.country(int(str(r.country).get_slice(":", 1)), 15)), Kit.bar(r.progress, Look.GREEN)]))
	var spots: Array = g.regions
	if not spots.is_empty():
		c.add_child(Kit.dim(Kit.t("ui.society.hotspots") + ": " + str(spots.size()), 13))
	for x in g.worst.slice(0, 8):
		c.add_child(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(I18n.num(float(x.new) * 1000.0, 0), Look.TEXT_DIM, 14), Kit.number(I18n.num(float(x.per_million), 0) + " / mln", Look.RED, 14)]))
	return Kit.card(c)

func _generations() -> void:
	var g: Variant = await get_data("society.generations")
	if g == null:
		return
	add(Kit.dim(Kit.t("ui.society.generations.about"), 15))
	add(Kit.dim(Kit.t("ui.society.estimated"), 13))
	for x in g.cohorts:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.text("%d–%d" % [int(x.born), int(x.until)], 17, Look.TEXT, Look.ui_bold)), Kit.dim(Kit.t("ui.society.age", {"a": int(x.age[0]), "b": int(x.age[1])}), 14), Kit.number(I18n.num(float(x.size) / 1000.0, 2) + " " + Kit.t("unit.million"))]))
		for m in x.marks:
			c.add_child(Kit.row([Kit.wide(Kit.para("%s · %s" % [m.name, m.text] if str(m.text) != "" else str(m.name), 14)), Kit.bar(m.weight, Look.AMBER)]))
		c.add_child(Compass.of(x.views, [0.0, 0.0, 0.0, 0.0]))
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.society.cohort_trust"), 15)), _signed_change(float(x.trust) + 0.5, 0.5), Kit.wide(Kit.text(Kit.t("ui.society.cohort_protest"), 15)), _signed_change(float(x.protest) + 0.5, 0.5)]))
		var votes := Kit.flow([], 8)
		for v in x.votes:
			votes.add_child(Kit.row([Panels.party_tag({"name": v.name, "color": v.color, "short": v.name}), Kit.number(_pct(v.share), Look.TEXT_DIM, 14)], 5))
		c.add_child(votes)
		if not x.foes.is_empty():
			var names: Array = []
			for f in x.foes:
				names.append("%s (%s)" % [f.name, Kit.signed(float(f.feeling))])
			c.add_child(Kit.dim(Kit.t("ui.society.foes") + ": " + ", ".join(names), 13))
		add(Kit.card(c))
	if not g.live.is_empty():
		section(Kit.t("ui.society.live_marks"))
		for l in g.live.slice(0, 10):
			add(Kit.row([Kit.wide(Kit.text("%d · %s" % [int(l.year), str(l.name)], 15)), Kit.bar(l.weight, Look.AMBER)]))
