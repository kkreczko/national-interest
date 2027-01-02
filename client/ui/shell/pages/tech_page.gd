class_name TechPage
extends RefCounted

const LOWER := ["transport.cost", "energy.emissions"]

static func _told(c: Control, id: String, name: String, about: String, value: Variant = null, unit := "", facts: Array = []) -> Control:
	return Cards.tell(c, "own.tech." + id, {"name": name, "about": about, "unit": unit, "value": {} if value == null else {"now": value}, "facts": facts})

static func _figure(s: String, ink := Look.TEXT) -> Control:
	var l := Kit.number(s, ink, 15)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return l

static func _pair(value: String, key: String, tip := "") -> Control:
	var c := Poster.fact(value, Poster.capital(Kit.t(key)))
	return _told(c, key, Poster.capital(Kit.t(key)), Kit.t(tip)) if tip != "" else Cards.skip(c)

static func fields(p: PanelBase) -> void:
	var d: Variant = await p.get_data("tech.overview")
	if d == null:
		return
	var ink := Book.ink("economy")
	var behind: Array = d.fields.duplicate()
	behind.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.gap < b.gap)
	p.add(_told(Poster.lead(p._year(d.average), Kit.t("shell.tech.lead", {"world": p._year(d.world), "n": int(d.rank)})), "average", Poster.capital(Kit.t("ui.tech.average")), Kit.t("shell.tech.average.about")))
	p.section(Kit.t("shell.tech.behind"))
	p.add(Poster.note(Kit.t("shell.tech.behind.about")))
	var most: float = behind.reduce(func(n: float, f: Dictionary) -> float: return maxf(n, float(f.gap)), 1.0)
	for f in behind:
		var front: bool = f.gap < 0.5
		var pace: Array = [] if f.pace == null else [{"name": Kit.t("shell.tech.pace.public"), "value": float(f.pace.public), "unit": "number2"}, {"name": Kit.t("shell.tech.pace.firms"), "value": float(f.pace.firms), "unit": "number2"}, {"name": Kit.t("shell.tech.pace.abroad"), "value": float(f.pace.abroad), "unit": "number2"}]
		var place: String = Kit.t("ui.tech.at_front") if front else Kit.t("ui.tech.behind", {"n": I18n.num(f.gap, 1), "who": f.leader.name, "year": p._year(f.frontier)})
		var middle: Control = Sign.of("banner", 15, ink) if front else ScaleBar.of([[float(f.gap), ink]], most, [], 12.0)
		var row := Kit.row([Kit.fixed(Kit.text(Poster.capital(str(f.name)), 15), 252), Kit.wide(middle), Kit.fixed(_figure(I18n.num(f.gap, 1)), 42), Kit.fixed(_dim("" if front else str(f.leader.name)), 116)], 12)
		var more: String = str(f.about) + "\n" + place + ("" if f.pace == null else "\n" + Kit.t("shell.tech.pace", {"n": I18n.num(f.pace.all, 2)}))
		p.add(_told(row, "field." + str(f.id), Poster.capital(str(f.name)), more, float(f.gap), "number1", pace))
	if d.funding != null:
		p.section(Kit.t("shell.tech.money"))
		var pays: Array = [["public", ink], ["firms", Look.TEXT], ["army", Book.ink("force")]]
		var top: float = pays.reduce(func(n: float, k: Array) -> float: return maxf(n, float(d.funding[k[0]])), 1e-9)
		for k: Array in pays:
			var name := Poster.capital(Kit.t("ui.tech." + k[0]))
			p.add(_told(Poster.line(name, ScaleBar.of([[float(d.funding[k[0]]), k[1]]], top, [], 14.0), I18n.local(d.funding[k[0]])), "pays." + k[0], name, Kit.t("ui.tech.%s_tip" % k[0])))
	p.section(Kit.t("shell.tech.ground"))
	for k: String in ["talent", "institutions", "openness"]:
		var name := Kit.t("ui.tech." + k)
		p.add(_told(Poster.line(name, ScaleBar.of([[clampf(d[k], 0.0, 1.0), Look.TEXT]], 1.0, [], 14.0), I18n.percent(d[k], 0)), k, name, Kit.t("ui.tech.%s_tip" % k), float(d[k]), "percent0"))
	if d.fields[0].focus != null:
		p.section(Kit.t("shell.tech.split"))
		p.add(Poster.note(Kit.t("shell.tech.split.about")))
		for f in d.fields:
			p.add(_slider(p, f, d))
		p._changed(d)
	if Game.can_act():
		p.offer([Panels.act("tech.strategy"), Panels.act("tech.share"), Panels.act("tech.license"), Panels.act("people.steal_tech"), Panels.act("tech.control")])
	if not d.effects.is_empty():
		p.section(Kit.t("ui.tech.effects"))
		var list: Array = d.effects.duplicate()
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(a.value - 1.0) > absf(b.value - 1.0))
		list = list.slice(0, 14)
		var reach := Pull.most(list.map(func(e: Dictionary) -> float: return float(e.value) - 1.0))
		for e in list:
			var name := Poster.capital(str(e.name))
			p.add(_told(Poster.line(name, Pull.of(float(e.value) - 1.0, reach, -1 if e.id in LOWER else 1), Kit.signed(e.value - 1.0) + "%"), "effect." + str(e.id), name, Kit.t("shell.tech.effect.about"), float(e.value) - 1.0, "signed"))
	if not d.licences.is_empty() or not d.get("stolen", []).is_empty() or not d.given.is_empty() or not d.controls.is_empty() or not d.controlled_by.is_empty():
		p.section(Kit.t("ui.tech.exchange"))
	for l in d.licences:
		p.add(_deal(l.from, Kit.t("ui.tech.we_learn", {"field": l.name, "date": I18n.date(int(l.until))}), "gate"))
	for h in d.get("stolen", []):
		p.add(_deal(h.from, Kit.t("ui.tech.we_steal", {"field": h.name, "n": I18n.num(h.months, 1), "date": I18n.date(int(h.until))}), "eye"))
	for l in d.given:
		p.add(_deal(l.to, Kit.t("ui.tech.they_learn", {"field": l.name, "date": I18n.date(int(l.until))}), "gate"))
	for k in d.controls:
		p.add(p.pick(_deal(k.country, Kit.t("ui.tech.we_block", {"n": I18n.percent(k.level, 0)}), "stamp"), "control:%d" % int(k.country.id), Game.country_name(int(k.country.id)), [Panels.act("tech.control", {"country": int(k.country.id), "level": 0.0}, Kit.t("ui.tech.lift"))] if Game.can_act() else []))
	for k in d.controlled_by:
		p.add(_deal(k.country, Kit.t("ui.tech.they_block", {"n": I18n.percent(k.level, 0)}), "stamp"))

static func _dim(s: String) -> Label:
	var l := Kit.text(s, 13, Look.TEXT_DIM)
	l.clip_text = true
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	return l

static func _deal(who: Dictionary, words: String, sign: String) -> Control:
	return Kit.row([Sign.of(sign, 17, Look.TEXT_DIM), Kit.fixed(MarketPage.cut(Panels.country(int(who.id), 15)), 200), Cards.skip(Kit.wide(Kit.para(words, 15)))], 10)

static func _slider(p: PanelBase, f: Dictionary, d: Dictionary) -> Control:
	var now: float = p._shares.get(f.id, f.focus)
	var shown := _figure(I18n.percent(now, 1))
	var bar := Kit.col(0)
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	bar.add_child(ScaleBar.of([[now, Book.ink("economy")]], 0.5, [], 12.0))
	var row := _told(Kit.row([Kit.fixed(Kit.text(Poster.capital(str(f.name)), 15), 252), Kit.wide(bar), Kit.fixed(shown, 58)], 12), "focus." + str(f.id), Poster.capital(str(f.name)), Kit.t("ui.tech.public_tip"))
	if not Game.can_act():
		return row
	var s := HSlider.new()
	s.scrollable = false
	s.max_value = 50.0
	s.step = 0.1
	s.value = now * 100.0
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var wanted := Cards.skip(Kit.number(I18n.percent(now, 1), Look.TEXT, 22))
	s.value_changed.connect(func(v: float) -> void:
		p._shares[f.id] = v / 100.0
		shown.text = I18n.percent(v / 100.0, 1)
		wanted.text = shown.text
		Kit.clear(bar)
		bar.add_child(ScaleBar.of([[v / 100.0, Look.TEXT]], 0.5, [], 12.0)))
	s.drag_ended.connect(func(_x: bool) -> void: p._changed(d))
	var knob := Kit.col(4)
	knob.add_child(Kit.row([Kit.wide(Kit.dim(Kit.t("shell.policies.now", {"n": I18n.percent(f.focus, 1)}), 13)), wanted], 8))
	knob.add_child(s)
	return p.pick(row, "focus:" + str(f.id), str(f.name), [{"control": knob}])

static func _title(name: String, side := "") -> Control:
	var r := Kit.row([Kit.wide(Kit.para(Poster.capital(name), 19, Look.TEXT, Look.ui_bold))], 10)
	if side != "":
		r.add_child(Cards.skip(Kit.text(side, 14, Look.TEXT_DIM)))
	return r

static func _needs(p: PanelBase, x: Dictionary) -> Control:
	var f := Kit.flow([], 18)
	for n in x.needs:
		var ok: bool = n.have >= n.year
		f.add_child(Kit.row([Sign.of("plus" if ok else "minus", 11, Look.GREEN if ok else Look.RED), Kit.text(Kit.t("shell.tech.need", {"field": n.name, "year": int(n.year), "have": p._year(n.have)}), 14)], 6))
	for a in x.get("after", []):
		f.add_child(Kit.row([Sign.of("plus" if a.done else "minus", 11, Look.GREEN if a.done else Look.RED), Kit.text(Poster.capital(str(a.name)), 14)], 6))
	return Cards.skip(f)

static func _gains(p: PanelBase, x: Dictionary) -> Control:
	var s: String = p._gains(x)
	return Cards.skip(Kit.para(s, 14, Look.TEXT, Look.ui_medium)) if s != "" else Kit.gap(0)

static func breaks(p: PanelBase) -> void:
	var d: Variant = await p.get_data("tech.breakthroughs")
	if d == null:
		return
	var done: Array = d.list.filter(func(x: Dictionary) -> bool: return x.stage == "done")
	p.add(Cards.skip(Poster.lead(str(done.size()), Kit.t("shell.breaks.lead", {"all": d.list.size()}))))
	var stages := ["ready", "running", "locked", "done"]
	var pick := Kit.flow([], 6)
	for s: String in stages:
		var n: int = d.list.filter(func(x: Dictionary) -> bool: return x.stage == s).size()
		var b := Kit.button("%s (%d)" % [Kit.t("ui.tech.stage." + s), n], func() -> void:
			p._filter = s
			p.reload())
		b.toggle_mode = true
		b.set_pressed_no_signal(s == p._filter)
		pick.add_child(Cards.skip(b))
	p.add(pick)
	var list: Array = d.list.filter(func(x: Dictionary) -> bool: return x.stage == p._filter)
	if p._filter == "done":
		list.reverse()
	if list.is_empty():
		p.add(Poster.note(Kit.t("ui.tech.empty")))
	for x in list:
		p.add(_break(p, x))

static func _break(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(7)
	c.add_child(_title(str(x.name), str(int(x.date) / 12) if x.date != null else Kit.t("ui.tech.secret") if x.secret else ""))
	c.add_child(Kit.para(x.about, 14, Look.TEXT_DIM))
	c.add_child(_gains(p, x))
	if x.first != null:
		c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("ui.tech.first_was"), 14, Look.TEXT_DIM)), Panels.country(int(x.first.country.id), 14), Cards.skip(Kit.wide(Kit.text(str(int(x.first.date) / 12), 14, Look.TEXT_DIM))), Cards.skip(Kit.text(Kit.t("ui.tech.holders", {"n": int(x.holders)}), 14, Look.TEXT_DIM))], 8))
	elif x.stage != "done":
		c.add_child(Kit.para(Kit.t("ui.tech.nobody"), 14, Look.RED))
	if x.stage == "done":
		return Kit.card(c)
	c.add_child(_needs(p, x))
	if x.stage == "ready":
		c.add_child(Cards.skip(Poster.facts([_pair(I18n.local(x.cost), "ui.tech.cost"), _pair(Kit.t("ui.tech.months", {"n": int(x.months)}), "ui.tech.time"), _pair(I18n.percent(x.chance, 0), "ui.tech.chance")], 3)))
		if Game.can_act():
			return p.pick(Kit.card(c), "break:%s" % x.id, str(x.name), [Panels.act("tech.program", {"breakthrough": x.id, "budget": minf(x.suggested * 1.05, 0.03)}, Kit.t("ui.tech.start"))])
	return Kit.card(c)

static func _venture(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(8)
	c.add_child(_title(str(x.name), I18n.date(int(x.since))))
	c.add_child(Cards.skip(Poster.share(Kit.t("ui.tech.progress"), x.progress, Book.ink("economy"))))
	if x.spent != null:
		var facts: Array = [_pair(I18n.local(x.spent), "ui.tech.spent"), _pair(I18n.local(x.cost), "ui.tech.cost"), _pair(I18n.local(x.monthly), "ui.tech.monthly"), _pair(Kit.t("ui.tech.months", {"n": int(x.months_left)}), "ui.tech.left")]
		if x.kind == "program":
			facts.append(_pair(I18n.percent(x.chance, 0), "ui.tech.chance"))
		c.add_child(Cards.skip(Poster.facts(facts, 3)))
	if int(x.setbacks) > 0:
		c.add_child(Cards.skip(Kit.para(Kit.t("ui.tech.setbacks", {"n": int(x.setbacks)}), 14, Look.RED)))
	if x.margin != null and x.margin < 0.0:
		c.add_child(Cards.skip(Kit.para(Kit.t("ui.tech.stuck", {"n": I18n.num(-x.margin, 1)}), 14, Look.RED)))
	for y in x.partners:
		c.add_child(Kit.row([Kit.wide(Panels.country(int(y.country.id), 14)), Cards.skip(Kit.text(I18n.percent(y.share, 0), 14))]))
	var acts: Array = []
	if Game.can_act():
		var again := {"breakthrough": x.id} if x.kind == "program" else {"megaproject": x.id}
		again.budget = x.budget
		acts = [Panels.act("tech." + str(x.kind), again, Kit.t("ui.tech.budget")), Panels.act("tech.partner", {"venture": x.id}, Kit.t("ui.tech.invite")), Panels.act("tech.stop", {"venture": x.id}, Kit.t("ui.tech.stop"))]
	return p.pick(Kit.card(c), "venture:%s" % x.id, str(x.name), acts)

static func projects(p: PanelBase) -> void:
	var d: Variant = await p.get_data("tech.projects")
	if d == null:
		return
	p.section(Kit.t("ui.tech.running"))
	if d.running.is_empty():
		p.add(Poster.note(Kit.t("ui.tech.none_running")))
	for x in d.running:
		p.add(_venture(p, x))
	for s: String in ["ready", "locked", "done"]:
		var list: Array = d.list.filter(func(x: Dictionary) -> bool: return x.stage == s)
		if list.is_empty():
			continue
		p.section(Kit.t("ui.tech.mega." + s))
		for x in list:
			var c := Kit.col(7)
			c.add_child(_title(str(x.name)))
			c.add_child(Kit.para(x.about, 14, Look.TEXT_DIM))
			c.add_child(_gains(p, x))
			if s == "locked":
				c.add_child(_needs(p, x))
			elif s == "ready":
				c.add_child(Cards.skip(Poster.facts([_pair(I18n.local(x.cost), "ui.tech.cost"), _pair(Kit.t("ui.tech.months", {"n": int(x.months)}), "ui.tech.time"), _pair(I18n.percent(x.suggested, 2), "ui.tech.share_gdp")], 3)))
			p.add(p.pick(Kit.card(c), "mega:%s" % x.id, str(x.name), [Panels.act("tech.project", {"megaproject": x.id, "budget": minf(x.suggested * 1.05, 0.03)}, Kit.t("ui.tech.build"))] if s == "ready" and Game.can_act() else []))

static func races(p: PanelBase) -> void:
	var d: Variant = await p.get_data("tech.races")
	if d == null:
		return
	var ink := Book.ink("economy")
	var list: Array = d.list
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.goal != null and b.goal == null)
	for r in list:
		var c := Kit.col(8)
		var acts: Array = []
		c.add_child(_title(str(r.name)))
		for s in r.stages:
			var line := Kit.row([Sign.of("banner", 14, ink if s.first != null else Look.RULE), Kit.wide(Kit.para(Poster.capital(str(s.name)), 15))], 9)
			if s.first != null:
				line.add_child(Panels.country(int(s.first.country.id), 14))
				line.add_child(Cards.skip(Kit.text(str(int(s.first.date) / 12), 14, Look.TEXT_DIM)))
			else:
				line.add_child(Cards.skip(Kit.text(Kit.t("ui.tech.open"), 14, Look.RED)))
			c.add_child(line)
		if r.goal != null:
			c.add_child(Cards.skip(Kit.para(Kit.t("ui.tech.runners", {"goal": r.goal_name}), 14, Look.TEXT_DIM)))
			for x in r.runners:
				var words: String = Kit.t("ui.tech.works", {"n": I18n.percent(x.progress, 0)}) if x.running else Kit.t("ui.tech.waits")
				if x.margin != null:
					words += " · " + Kit.t("ui.tech.margin", {"n": Kit.signed(x.margin, false)})
				c.add_child(Kit.row([Kit.fixed(MarketPage.cut(Panels.country(int(x.country.id), 15)), 160), Kit.wide(ScaleBar.of([[float(x.progress), ink]], 1.0, [], 12.0) if x.running else Kit.gap(1)), Cards.skip(Kit.fixed(_dim(words), 256))], 12))
			if r.why != null:
				c.add_child(Cards.skip(Kit.para(str(r.why), 14, Look.RED)))
			if Game.can_act() and r.can_join:
				acts = [Panels.act("tech.program", {"breakthrough": r.goal}, Kit.t("ui.tech.join"))]
		elif r.winner != null:
			c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("ui.tech.winner"), 15)), Panels.country(int(r.winner.country.id), 15)]))
		p.add(p.pick(Kit.card(c), "race:%s" % r.name, str(r.name), acts))

static func ranking(p: PanelBase) -> void:
	var d: Variant = await p.get_data("tech.ranking", {"limit": 40})
	if d == null:
		return
	var ink := Book.ink("economy")
	p.add(Poster.note(Kit.t("ui.tech.ranking_help")))
	var top: float = d.list.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.score)), 1e-9)
	var rows: Array = []
	for x in d.list:
		var me: bool = int(x.country.id) == Game.me()
		var bar := ScaleBar.of([[float(x.score), ink if me else Look.TEXT_DIM]], top, [], 12.0)
		bar.custom_minimum_size.x = 60
		rows.append({"cells": [Kit.row([Cards.skip(Kit.fixed(_figure("%d." % int(x.place)), 30)), MarketPage.cut(Panels.country(int(x.country.id), 15))], 8), Cards.skip(Kit.row([Kit.wide(bar), Kit.fixed(_figure(I18n.num(x.score, 1)), 44)], 8)), Cards.skip(_figure(p._year(x.average))), Cards.skip(_figure(str(x.leads.size()))), Cards.skip(_figure(str(int(x.firsts))))],
			"by": [-float(x.place), float(x.score), float(x.average), float(x.leads.size()), float(x.firsts)], "mine": me})
	p.add(Ledger.of([{"name": Kit.t("ui.country")}, {"name": Kit.t("ui.tech.score"), "wide": 110.0}, {"name": Kit.t("ui.tech.level"), "wide": 84.0, "figure": true}, {"name": Kit.t("ui.tech.lead_fields"), "wide": 76.0, "figure": true}, {"name": Kit.t("ui.tech.firsts"), "wide": 98.0, "figure": true}], rows, 1))
