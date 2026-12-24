extends PanelBase

var _shares := {}
var _filter := "ready"

func title() -> String:
	return Kit.t("panel.tech")

func tabs() -> Array:
	return ["tech_fields", "tech_breaks", "tech_projects", "tech_races", "tech_ranking"]

func fill(t: String) -> void:
	match t:
		"tech_fields": await _fields()
		"tech_breaks": await _breaks()
		"tech_projects": await _projects()
		"tech_races": await _races()
		"tech_ranking": await _ranking()

func _year(x: float) -> String:
	return String.num(x, 1).pad_decimals(1).replace(".", "," if I18n.lang == "pl" else ".")

func _gap_color(gap: float) -> Color:
	return Look.GREEN if gap < 1.0 else (Look.TEXT if gap < 8.0 else (Look.AMBER if gap < 18.0 else Look.RED))

func _fields() -> void:
	var d: Variant = await get_data("tech.overview")
	if d == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.tech.rank"), "%d." % int(d.rank)),
		Kit.stat(Kit.t("ui.tech.average"), _year(d.average)),
		Kit.stat(Kit.t("ui.tech.world"), _year(d.world)),
		Kit.stat(Kit.t("ui.tech.leads"), str(d.fields.filter(func(f: Dictionary) -> bool: return f.gap < 0.5).size())),
	], 26))
	if d.funding != null:
		add(Kit.flow([
			Kit.stat(Kit.t("ui.tech.public"), I18n.local(d.funding.public), Look.TEXT, Kit.t("ui.tech.public_tip")),
			Kit.stat(Kit.t("ui.tech.firms"), I18n.local(d.funding.firms), Look.TEXT, Kit.t("ui.tech.firms_tip")),
			Kit.stat(Kit.t("ui.tech.army"), I18n.local(d.funding.army), Look.TEXT, Kit.t("ui.tech.army_tip")),
		], 26))
	add(Kit.meter(Kit.t("ui.tech.talent"), minf(d.talent, 1.0), Look.BLUE, Kit.t("ui.tech.talent_tip")))
	add(Kit.meter(Kit.t("ui.tech.institutions"), d.institutions, Look.BLUE, Kit.t("ui.tech.institutions_tip")))
	add(Kit.meter(Kit.t("ui.tech.openness"), d.openness, Look.BLUE, Kit.t("ui.tech.openness_tip")))
	section(Kit.t("ui.tech.funding_split"))
	add(Kit.dim(Kit.t("ui.tech.split_help"), 14))
	var changed := Kit.col(8)
	for f in d.fields:
		add(_field(f, d, changed))
	add(changed)
	_changed(changed, d)
	if Game.can_act():
		add(Kit.flow([Panels.act("tech.strategy"), Panels.act("tech.share"), Panels.act("tech.license"), Panels.act("tech.control")]))
	if not d.effects.is_empty():
		section(Kit.t("ui.tech.effects"))
		var list: Array = d.effects
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(a.value - 1.0) > absf(b.value - 1.0))
		for e in list.slice(0, 14):
			add(Kit.row([Kit.wide(Kit.text(_big(e.name), 15)), Kit.number(Kit.signed(e.value - 1.0) + "%", Look.score(signf(e.value - 1.0) * (-1.0 if e.id in ["transport.cost", "energy.emissions"] else 1.0)), 15)]))
	if not d.licences.is_empty() or not d.given.is_empty() or not d.controls.is_empty() or not d.controlled_by.is_empty():
		section(Kit.t("ui.tech.exchange"))
	for l in d.licences:
		add(Kit.row([Kit.wide(Panels.country(int(l.from.id), 15)), Kit.para(Kit.t("ui.tech.we_learn", {"field": l.name, "date": I18n.date(int(l.until))}), 14, Look.TEXT_DIM)]))
	for l in d.given:
		add(Kit.row([Kit.wide(Panels.country(int(l.to.id), 15)), Kit.para(Kit.t("ui.tech.they_learn", {"field": l.name, "date": I18n.date(int(l.until))}), 14, Look.TEXT_DIM)]))
	for k in d.controls:
		add(Kit.row([Kit.wide(Panels.country(int(k.country.id), 15)), Kit.para(Kit.t("ui.tech.we_block", {"n": I18n.percent(k.level, 0)}), 14, Look.TEXT_DIM), Panels.act("tech.control", {"country": int(k.country.id), "level": 0.0}, Kit.t("ui.tech.lift"))]))
	for k in d.controlled_by:
		add(Kit.row([Kit.wide(Panels.country(int(k.country.id), 15)), Kit.para(Kit.t("ui.tech.they_block", {"n": I18n.percent(k.level, 0)}), 14, Look.RED)]))

func _big(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1)

func _field(f: Dictionary, d: Dictionary, changed: VBoxContainer) -> Control:
	var c := Kit.col(4)
	var head := Kit.row([Kit.wide(Kit.text(f.name, 17, Look.TEXT, Look.ui_bold)), Kit.number(_year(f.year), _gap_color(f.gap), 19)])
	head.tooltip_text = f.about
	c.add_child(head)
	var line := Kit.t("ui.tech.at_front") if f.gap < 0.5 else Kit.t("ui.tech.behind", {"n": I18n.num(f.gap, 1), "who": f.leader.name, "year": _year(f.frontier)})
	var under := Kit.row([Kit.para(line, 14, Look.TEXT_DIM)])
	if f.pace != null and f.pace.all > 0.0:
		var pace := Kit.number(Kit.t("ui.tech.pace", {"n": I18n.num(f.pace.all, 2)}), Look.TEXT_DIM, 14)
		pace.tooltip_text = Kit.t("ui.tech.pace_tip", {"public": I18n.num(f.pace.public, 2), "firms": I18n.num(f.pace.firms, 2), "abroad": I18n.num(f.pace.abroad, 2)})
		pace.mouse_filter = Control.MOUSE_FILTER_STOP
		under.add_child(pace)
	c.add_child(under)
	if f.focus != null:
		var now: float = _shares.get(f.id, f.focus)
		var shown := Kit.fixed(Kit.number(I18n.percent(now, 1), Look.TEXT, 15), 62)
		var s := HSlider.new()
		s.max_value = 50.0
		s.step = 0.1
		s.value = now * 100.0
		s.editable = Game.can_act()
		s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		s.value_changed.connect(func(v: float) -> void:
			_shares[f.id] = v / 100.0
			shown.text = I18n.percent(v / 100.0, 1))
		s.drag_ended.connect(func(_x: bool) -> void: _changed(changed, d))
		c.add_child(Kit.row([Kit.wide(s), shown]))
	return Kit.card(c)

func _changed(box: VBoxContainer, d: Dictionary) -> void:
	Kit.clear(box)
	if _shares.is_empty() or not Game.can_act():
		return
	var all := {}
	var sum := 0.0
	for f in d.fields:
		all[f.id] = _shares.get(f.id, f.focus)
		sum += all[f.id]
	if sum <= 0.0:
		return
	box.add_child(Kit.para(Kit.t("ui.tech.new_split", {"n": I18n.percent(sum, 0)}), 15, Look.AMBER))
	var first: String = _shares.keys()[0]
	box.add_child(Kit.flow([
		Kit.button(Kit.t("ui.tech.apply"), func() -> void:
			var r: Dictionary = await Game.act("tech.focus", {"field": first, "share": minf(all[first] / sum, 0.7), "shares": all})
			if r.get("ok", false):
				_shares.clear()
			reload(), true),
		Kit.button(Kit.t("ui.tech.reset"), func() -> void:
			_shares.clear()
			reload())]))

func _needs(x: Dictionary) -> Control:
	var f := Kit.flow([], 14)
	for n in x.needs:
		var ok: bool = n.have >= n.year
		f.add_child(Kit.text("%s %d (%s)" % [n.name, int(n.year), _year(n.have)], 14, Look.GREEN if ok else Look.AMBER))
	for a in x.get("after", []):
		f.add_child(Kit.text(_big(a.name), 14, Look.GREEN if a.done else Look.RED))
	return f

func _gains(x: Dictionary) -> String:
	var out: Array = []
	for b in x.get("boost", []):
		out.append(Kit.t("ui.tech.years", {"field": b.name, "n": I18n.num(b.years, 1)}))
	for e in x.effects:
		out.append("%s %s%%" % [_big(e.name), Kit.signed(e.change)])
	if x.prestige >= 0.3:
		out.append(Kit.t("ui.tech.prestige", {"n": I18n.num(x.prestige, 1)}))
	return " · ".join(out)

func _breaks() -> void:
	var d: Variant = await get_data("tech.breakthroughs")
	if d == null:
		return
	var pick := Kit.flow([], 6)
	for s in ["ready", "running", "locked", "done"]:
		var n: int = d.list.filter(func(x: Dictionary) -> bool: return x.stage == s).size()
		var b := Kit.button("%s (%d)" % [Kit.t("ui.tech.stage." + s), n], func() -> void:
			_filter = s
			reload())
		b.toggle_mode = true
		b.set_pressed_no_signal(s == _filter)
		pick.add_child(b)
	add(pick)
	var list: Array = d.list.filter(func(x: Dictionary) -> bool: return x.stage == _filter)
	if _filter == "done":
		list.reverse()
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.tech.empty"), 15))
	for x in list:
		add(_break(x))

func _break(x: Dictionary) -> Control:
	var c := Kit.col(5)
	var head := Kit.row([Kit.para(_big(x.name), 18, Look.TEXT, Look.serif_bold)])
	if x.date != null:
		head.add_child(Kit.number(str(int(x.date) / 12), Look.TEXT_DIM, 15))
	elif x.secret:
		head.add_child(Kit.number(Kit.t("ui.tech.secret"), Look.TEXT_DIM, 13))
	c.add_child(head)
	c.add_child(Kit.para(x.about, 14, Look.TEXT_DIM))
	var gains := _gains(x)
	if gains != "":
		c.add_child(Kit.para(gains, 14))
	if x.first != null:
		c.add_child(Kit.row([Kit.text(Kit.t("ui.tech.first_was"), 14, Look.TEXT_DIM), Panels.country(int(x.first.country.id), 14), Kit.text(str(int(x.first.date) / 12), 14, Look.TEXT_DIM), Kit.wide(Kit.number(Kit.t("ui.tech.holders", {"n": int(x.holders)}), Look.TEXT_DIM, 14))]))
	elif x.stage != "done":
		c.add_child(Kit.text(Kit.t("ui.tech.nobody"), 14, Look.AMBER))
	if x.stage == "done":
		return Kit.card(c)
	c.add_child(_needs(x))
	if x.stage == "ready":
		c.add_child(Kit.flow([
			Kit.stat(Kit.t("ui.tech.cost"), I18n.local(x.cost)),
			Kit.stat(Kit.t("ui.tech.time"), Kit.t("ui.tech.months", {"n": int(x.months)})),
			Kit.stat(Kit.t("ui.tech.chance"), I18n.percent(x.chance, 0), Look.score(float(x.chance) * 2 - 1)),
		], 24))
		if Game.can_act():
			c.add_child(Kit.flow([Panels.act("tech.program", {"breakthrough": x.id, "budget": minf(x.suggested * 1.05, 0.03)}, Kit.t("ui.tech.start"))]))
	return Kit.card(c)

func _venture(x: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.para(_big(x.name), 18, Look.TEXT, Look.serif_bold), Kit.number(I18n.date(int(x.since)), Look.TEXT_DIM, 14)]))
	c.add_child(Kit.meter(Kit.t("ui.tech.progress"), x.progress, Look.GREEN))
	if x.spent != null:
		c.add_child(Kit.flow([
			Kit.stat(Kit.t("ui.tech.spent"), I18n.local(x.spent)),
			Kit.stat(Kit.t("ui.tech.cost"), I18n.local(x.cost)),
			Kit.stat(Kit.t("ui.tech.monthly"), I18n.local(x.monthly)),
			Kit.stat(Kit.t("ui.tech.left"), Kit.t("ui.tech.months", {"n": int(x.months_left)})),
			Kit.stat(Kit.t("ui.tech.chance"), I18n.percent(x.chance, 0)) if x.kind == "program" else Kit.gap(1),
		], 22))
	if int(x.setbacks) > 0:
		c.add_child(Kit.text(Kit.t("ui.tech.setbacks", {"n": int(x.setbacks)}), 14, Look.AMBER))
	if x.margin != null and x.margin < 0.0:
		c.add_child(Kit.para(Kit.t("ui.tech.stuck", {"n": I18n.num(-x.margin, 1)}), 14, Look.AMBER))
	for p in x.partners:
		c.add_child(Kit.row([Kit.wide(Panels.country(int(p.country.id), 14)), Kit.number(I18n.percent(p.share, 0), Look.TEXT_DIM, 14)]))
	if Game.can_act():
		var again := {"breakthrough": x.id} if x.kind == "program" else {"megaproject": x.id}
		again.budget = x.budget
		c.add_child(Kit.flow([Panels.act("tech." + str(x.kind), again, Kit.t("ui.tech.budget")), Panels.act("tech.partner", {"venture": x.id}, Kit.t("ui.tech.invite")), Panels.act("tech.stop", {"venture": x.id}, Kit.t("ui.tech.stop"))]))
	return Kit.card(c)

func _projects() -> void:
	var d: Variant = await get_data("tech.projects")
	if d == null:
		return
	section(Kit.t("ui.tech.running"))
	if d.running.is_empty():
		add(Kit.dim(Kit.t("ui.tech.none_running"), 15))
	for x in d.running:
		add(_venture(x))
	for s in ["ready", "locked", "done"]:
		var list: Array = d.list.filter(func(x: Dictionary) -> bool: return x.stage == s)
		if list.is_empty():
			continue
		section(Kit.t("ui.tech.mega." + s))
		for x in list:
			var c := Kit.col(5)
			c.add_child(Kit.para(_big(x.name), 18, Look.TEXT, Look.serif_bold))
			c.add_child(Kit.para(x.about, 14, Look.TEXT_DIM))
			c.add_child(Kit.para(_gains(x), 14))
			if s == "locked":
				c.add_child(_needs(x))
			elif s == "ready":
				c.add_child(Kit.flow([Kit.stat(Kit.t("ui.tech.cost"), I18n.local(x.cost)), Kit.stat(Kit.t("ui.tech.time"), Kit.t("ui.tech.months", {"n": int(x.months)})), Kit.stat(Kit.t("ui.tech.share_gdp"), I18n.percent(x.suggested, 2))], 24))
				if Game.can_act():
					c.add_child(Kit.flow([Panels.act("tech.project", {"megaproject": x.id, "budget": minf(x.suggested * 1.05, 0.03)}, Kit.t("ui.tech.build"))]))
			add(Kit.card(c))

func _races() -> void:
	var d: Variant = await get_data("tech.races")
	if d == null:
		return
	var list: Array = d.list
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return (a.goal != null) and (b.goal == null))
	for r in list:
		var c := Kit.col(6)
		c.add_child(Kit.para(_big(r.name), 19, Look.TEXT, Look.serif_bold))
		for s in r.stages:
			var line := Kit.row([Kit.para(_big(s.name), 15)])
			if s.first != null:
				line.add_child(Panels.country(int(s.first.country.id), 14))
				line.add_child(Kit.number(str(int(s.first.date) / 12), Look.TEXT_DIM, 14))
			else:
				line.add_child(Kit.text(Kit.t("ui.tech.open"), 14, Look.AMBER))
			c.add_child(line)
		if r.goal != null:
			c.add_child(Kit.dim(Kit.t("ui.tech.runners", {"goal": r.goal_name})))
			for x in r.runners:
				var state: String = Kit.t("ui.tech.works", {"n": I18n.percent(x.progress, 0)}) if x.running else Kit.t("ui.tech.waits")
				var margin := "" if x.margin == null else Kit.t("ui.tech.margin", {"n": Kit.signed(x.margin, false)})
				c.add_child(Kit.row([Kit.wide(Panels.country(int(x.country.id), 15)), Kit.number(state, Look.GREEN if x.running else Look.TEXT_DIM, 14), Kit.fixed(Kit.number(margin, Look.TEXT_DIM, 14), 130)]))
			var goal: String = r.goal
			if r.why != null:
				c.add_child(Kit.para(str(r.why), 14, Look.AMBER))
			if Game.can_act() and r.can_join:
				c.add_child(Kit.flow([Panels.act("tech.program", {"breakthrough": goal}, Kit.t("ui.tech.join"))]))
		elif r.winner != null:
			c.add_child(Kit.row([Kit.text(Kit.t("ui.tech.winner"), 15), Panels.country(int(r.winner.country.id), 15)]))
		add(Kit.card(c))

func _ranking() -> void:
	var d: Variant = await get_data("tech.ranking", {"limit": 40})
	if d == null:
		return
	add(Kit.dim(Kit.t("ui.tech.ranking_help"), 14))
	var rows: Array = []
	for x in d.list:
		var me: bool = int(x.country.id) == Game.me()
		rows.append([Kit.row([Kit.fixed(Kit.number("%d." % int(x.place), Look.AMBER if me else Look.TEXT_DIM, 15), 34), Panels.country(int(x.country.id), 15)]), Kit.number(I18n.num(x.score, 1), Look.AMBER if me else Look.TEXT), Kit.number(_year(x.average)), Kit.number(str(x.leads.size())), Kit.number(str(int(x.firsts)))])
	add(Kit.table([Kit.t("ui.country"), Kit.t("ui.tech.score"), Kit.t("ui.tech.level"), Kit.t("ui.tech.lead_fields"), Kit.t("ui.tech.firsts")], rows, [2.0, 0.0, 0.0, 0.0, 0.0]))
