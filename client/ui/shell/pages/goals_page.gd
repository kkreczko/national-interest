class_name GoalsPage
extends RefCounted

const TERMS := [0, 12, 24]

static func fill(p: PanelBase) -> void:
	if Game.mode() != "play":
		p.add(Poster.note(Kit.t("goals.play")))
		return
	var d: Variant = await p.get_data("guide.goals", {"lang": I18n.lang})
	if d == null:
		return
	var open: Array = d.goals.filter(func(x: Dictionary) -> bool: return x.kept == null)
	var done: Array = d.goals.filter(func(x: Dictionary) -> bool: return x.kept != null)
	p.add(Cards.skip(Poster.lead(str(open.size()), I18n.count("goals.lead", open.size()))))
	p.add(Poster.note(Kit.t("goals.about", {"date": I18n.date(int(d.ends))})))
	p.section(Kit.t("goals.open"), "pledge")
	for i: int in open.size():
		if i > 0:
			p.add(Kit.line())
		p.add(_goal(p, open[i], d.money))
	if open.is_empty():
		p.add(Poster.note(Kit.t("goals.none")))
	elif not d.priorities.has("programme"):
		p.add(Kit.line())
		p.add(Kit.row([Kit.wide(Kit.para(Kit.t("goals.ministers"), 15)), Cards.skip(Kit.button(Kit.t("briefing.priorities"), func() -> void: Game.open_panel.emit("cabinet", {"tab": "reins"})))], 12))
	p.section(Kit.t("goals.own"), "pledge")
	_own(p, d)
	p.section(Kit.t("goals.programme"), "coalition")
	_programme(p, d)
	if not done.is_empty():
		p.section(Kit.t("goals.done"), "pledge")
		for x: Dictionary in done:
			p.add(Kit.row([Poster.top(Sign.of("stamp" if x.kept else "minus", 18, Look.GREEN if x.kept else Look.fill(Look.RED))), Kit.wide(Kit.para(_words(x), 15)), Kit.text(Kit.t("goals.state.kept" if x.kept else "goals.state.broken"), 14, Look.TEXT_DIM)], 10))

static func short(p: PanelBase, d: Dictionary) -> void:
	var open: Array = d.goals.filter(func(x: Dictionary) -> bool: return x.kept == null)
	p.add(Cards.skip(Kit.para(Kit.t("goals.short"), 15)))
	for x: Dictionary in open:
		var c := Kit.col(0)
		c.add_child(Kit.para(_words(x), 15, Look.TEXT, Look.ui_medium))
		c.add_child(Kit.para(_to(x) + ", " + Kit.t("goals.due", {"date": I18n.date(int(x.due))}), 13, Look.TEXT_DIM))
		p.add(Cards.attach(c, "pledge"))
	p.add(Poster.actions([Cards.skip(Kit.button(Kit.t("goals.door"), func() -> void: Game.open_panel.emit("guide", {"tab": "goals"})))]))

static func _words(x: Dictionary) -> String:
	return Poster.capital(str(x.text).trim_suffix("."))

static func _to(x: Dictionary) -> String:
	return Kit.t("goals.to.voters") if x.to == null else Kit.t("goals.to.party", {"party": x.to.name})

static func _goal(p: PanelBase, x: Dictionary, money: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Cards.attach(Kit.para(_words(x), 18, Look.TEXT, Look.ui_bold), str(x.get("topic", "pledge"))))
	c.add_child(Cards.skip(Kit.para("%s, %s (%s)" % [_to(x), Kit.t("goals.due", {"date": I18n.date(int(x.due))}), I18n.count("goals.left", int(x.left), {"n": int(x.left)})], 14, Look.TEXT_DIM)))
	_progress(c, x, money)
	c.add_child(Cards.skip(Kit.para(_state(x), 15, Look.fill(Look.RED) if x.state == "late" else Look.TEXT)))
	_price(c, x)
	_ties(c, x, money)
	var drop := Kit.button(Kit.t("goals.drop"), func() -> void: Game.open_panel.emit("action", {"action": "politics.drop_goal", "params": {"goal": int(x.id)}}))
	drop.disabled = not Game.can_act()
	Cards.attach(drop, "action.politics.drop_goal", "", {"goal": int(x.id)})
	if x.get("law") != null:
		c.add_child(BriefingPage._law(x.law, money, [drop]))
		return c
	return Kit.row([Kit.wide(c), Poster.top(drop)], 12)

static func _progress(c: Container, x: Dictionary, money: Dictionary) -> void:
	var marks: Array = [float(x.time)] if float(x.time) > 0.0 else []
	if x.has("figure"):
		var f: Dictionary = x.figure
		var say := func(v: Variant) -> String: return "–" if v == null else CardBody.show(float(v), str(f.unit), money)
		c.add_child(Poster.line(Kit.t("goals.now", {"now": say.call(f.now)}), ScaleBar.of([[float(x.done), Look.TEXT]], 1.0, marks, 14.0), Kit.t("goals.target", {"n": say.call(f.target)}), str(f.topic), Look.TEXT, 110.0))
		c.add_child(Poster.note(Kit.t("goals.figure", {"from": say.call(f.from), "median": say.call(f.median)}) + ("" if f.pace == null else " " + Kit.t("goals.pace", {"n": say.call(f.pace)}))))
		return
	for y: Dictionary in x.get("points", []):
		c.add_child(Poster.line(Kit.t("goals.now", {"now": y.now}), ScaleBar.of([[float(x.done), Look.TEXT]], 1.0, marks, 14.0), Kit.t("goals.target", {"n": y.target}), str(y.topic), Look.TEXT, 110.0))

static func _state(x: Dictionary) -> String:
	if x.state == "bill":
		return Kit.t("goals.state.bill", {"title": x.bill.title, "date": I18n.date(int(x.bill.vote_on))})
	return Kit.t("goals.state.new" if x.state == "on" and float(x.time) <= 0.0 else "goals.state." + str(x.state))

static func _price(c: Container, x: Dictionary) -> void:
	if x.stake != null:
		c.add_child(Cards.attach(Kit.para(Kit.t("goals.price.voters", {"met": _points(x.stake.met), "missed": _points(x.stake.missed)}), 14, Look.TEXT_DIM), "legitimacy"))
	elif x.pull != null:
		var now := float(x.pull.now)
		var goes := float(x.pull.missed) > 0.0
		c.add_child(Cards.attach(Kit.para(Kit.t("goals.price.leaves" if goes else "goals.price.partner", {"party": x.to.name, "now": _hold(now), "met": _hold(x.pull.met), "missed": _hold(x.pull.missed)}), 14, Look.fill(Look.RED) if goes else Look.TEXT_DIM), "partner_case"))

static func _points(v: float) -> String:
	return ("+" if v > 0.0 else "−") + I18n.num(absf(v) * 100.0, 2)

static func _hold(v: float) -> String:
	return I18n.percent(clampf(0.5 - 0.5 * v, 0.0, 1.0), 0)

static func _ties(c: Container, x: Dictionary, money: Dictionary) -> void:
	for side: Array in [[x.get("movers", []), "goals.movers"], [x.get("moves", []), "goals.moves"]]:
		var list: Array = side[0].map(func(y: Dictionary) -> String: return "[[%s|%s]]" % [y.topic, BriefingPage._low(str(y.name))] + ("" if y.value == null else " (%s)" % CardBody.show(float(y.value), str(y.unit), money)))
		if not list.is_empty():
			c.add_child(Cards.rich(Kit.t(side[1], {"list": ", ".join(list)}), 14))

static func _own(p: PanelBase, d: Dictionary) -> void:
	p.add(Cards.skip(Kit.para(Kit.t("goals.own.about", {"n": int(d.open.voters), "most": int(d.open.most)}), 15)))
	if d.figures.is_empty():
		return
	var box := Kit.col(8)
	p.add(box)
	_form(p, box, d, str(p.args.get("figure", d.figures[0].topic)), int(p.args.get("term", TERMS[0])))

static func _form(p: PanelBase, box: VBoxContainer, d: Dictionary, topic: String, term: int) -> void:
	Kit.clear(box)
	var at: int = maxi(0, d.figures.find_custom(func(y: Dictionary) -> bool: return str(y.topic) == topic))
	var f: Dictionary = d.figures[at]
	var unit := str(f.unit)
	var pick := OptionButton.new()
	for y: Dictionary in d.figures:
		pick.add_item(Poster.capital(str(y.name)))
	pick.select(at)
	pick.custom_minimum_size.x = 250
	pick.item_selected.connect(func(i: int) -> void:
		p.args.figure = str(d.figures[i].topic)
		_form(p, box, d, str(d.figures[i].topic), term))
	var way := -1.0 if f.falls else 1.0
	var level := SpinBox.new()
	level.min_value = -50.0
	level.max_value = 200.0
	level.step = 0.1
	level.suffix = "%"
	level.value = snappedf((float(f.now) + way * float(f.spread) * 0.5) * 100.0, 0.1)
	level.custom_minimum_size.x = 130
	var terms: Array = TERMS.map(func(n: int) -> Dictionary: return {"id": str(n), "name": Kit.t("goals.term.end") if n == 0 else Kit.t("goals.term", {"n": n})})
	var when := Switch.of(terms, str(term), func(id: String) -> void:
		p.args.term = int(id)
		_form(p, box, d, topic, int(id)), 110.0)
	var give := Kit.button(Kit.t("goals.promise"), func() -> void:
		var q := {"figure": str(f.topic), "value": level.value / 100.0}
		if term > 0:
			q.months = term
		_send(p, "politics.goal", q), true)
	give.disabled = not Game.can_act() or int(d.open.voters) >= int(d.open.most)
	box.add_child(Kit.flow([Cards.skip(pick), Cards.skip(Kit.text(Kit.t("goals.most" if f.falls else "goals.least"), 15)), Cards.skip(level), when, Cards.attach(give, "action.politics.goal")], 12))
	var said := Kit.para("", 14, Look.TEXT_DIM)
	var tell := func(_v: float) -> void:
		var part := clampf(absf(level.value / 100.0 - float(f.now)) / maxf(float(f.spread), 0.000001), 0.0, 1.0)
		said.text = Kit.t("goals.own.stands", {"now": CardBody.show(float(f.now), unit, d.money), "median": CardBody.show(float(f.median), unit, d.money), "part": I18n.percent(part, 0)}) + (" " + Kit.t("goals.own.late", {"date": I18n.date(int(d.ends))}) if term > int(d.ends) - int(d.date) else "")
	level.value_changed.connect(tell)
	tell.call(0.0)
	box.add_child(Cards.attach(said, str(f.topic)))

static func _send(p: PanelBase, action: String, params: Dictionary) -> void:
	var r: Dictionary = await Game.act(action, params)
	if r.ok and is_instance_valid(p) and p.is_inside_tree():
		p.reload()

static func _programme(p: PanelBase, d: Dictionary) -> void:
	p.add(Cards.skip(Kit.para(Kit.t("goals.programme.about"), 15)))
	for x: Dictionary in d.programme:
		if x.points.is_empty():
			continue
		p.add(Kit.gap(2))
		p.add(Kit.row([CardBody.link(str(x.name), str(x.party), "", 17), Cards.skip(Kit.text(Kit.t("goals.party.lead" if x.lead else "goals.party.partner"), 14, Look.TEXT_DIM))], 10))
		for l: Dictionary in x.points:
			var q := {"party": str(x.party), "ops": l.ops}
			var take := Kit.button(Kit.t("goals.take"), func() -> void: _send(p, "politics.adopt", q))
			take.add_theme_font_size_override("font_size", 14)
			take.disabled = not Game.can_act()
			p.add(BriefingPage._law(l, d.money, [Cards.attach(take, "action.politics.adopt", "", q)]))
