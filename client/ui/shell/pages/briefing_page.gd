class_name BriefingPage
extends RefCounted

const LIST := 316.0
const SAID := 132.0

class Item extends Button:
	var inner := MarginContainer.new()

	static func of(content: Control, on: bool, f: Callable) -> Item:
		var b := Item.new()
		b.focus_mode = Control.FOCUS_NONE
		b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for st: Array in [["normal", Look.CARD if on else Color.TRANSPARENT], ["hover", Look.CARD if on else Look.NIGHT_RULE], ["pressed", Look.CARD]]:
			var box := Look.box(st[1], Color.TRANSPARENT, 0, 0)
			box.border_color = Look.TEXT
			box.border_width_left = 4 if on else 0
			b.add_theme_stylebox_override(st[0], box)
		for side: Array in [["margin_left", 14], ["margin_right", 10], ["margin_top", 9], ["margin_bottom", 10]]:
			b.inner.add_theme_constant_override(side[0], side[1])
		b.inner.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
		b.inner.add_child(content)
		b.add_child(b.inner)
		for c: Control in b.inner.find_children("*", "Control", true, false) + [b.inner]:
			c.mouse_filter = Control.MOUSE_FILTER_IGNORE
		b.inner.minimum_size_changed.connect(b._fit)
		b.inner.resized.connect(b._fit)
		b.pressed.connect(f)
		b._fit()
		return b

	func _fit() -> void:
		custom_minimum_size.y = inner.get_combined_minimum_size().y

static func fill(p: PanelBase) -> void:
	if Game.mode() != "play":
		p.add(Poster.note(Kit.t("briefing.play")))
		return
	var d: Variant = await p.get_data("guide.briefing", {"lang": I18n.lang})
	if d == null:
		return
	if d.first:
		p.add(_steps(d))
	var n: int = d.problems.size()
	p.add(Cards.skip(Poster.lead(str(n), I18n.count("briefing.lead", n, {"state": d.state, "date": I18n.date(int(d.date))}))))
	p.add(Poster.note(Kit.t("briefing.rank")))
	p.section(Kit.t("briefing.problems"))
	var both := Kit.row([], 30)
	p.add(both)
	_both(p, both, d)
	p.section(Kit.t("briefing.priorities"), "government_priorities")
	_priorities(p, d)
	var g: Variant = await p.get_data("guide.goals", {"lang": I18n.lang, "brief": true})
	if g == null:
		return
	p.section(Kit.t("tab.goals"), "pledge")
	GoalsPage.short(p, g)
	if d.first:
		p.section(Kit.t("briefing.decisions"))
		_decisions(p, d)
	p.add(Kit.rule())
	var on := CheckButton.new()
	on.text = Kit.t("briefing.hold")
	on.button_pressed = Guided.briefed()
	on.toggled.connect(func(v: bool) -> void: Guided.save("briefing", v))
	p.add(Cards.skip(on))

static func _steps(d: Dictionary) -> Control:
	var r := Kit.row([], 24)
	var done: Array = [null, not d.priorities.is_empty(), int(d.orders) > 0]
	for i in 3:
		var words := Kit.col(1)
		words.add_child(Kit.para(Kit.t("briefing.step.%d" % (i + 1)), 15, Look.TEXT, Look.ui_bold))
		var state := Kit.t("briefing.step.%d.about" % (i + 1))
		if i == 1 and done[1]:
			state = Poster.capital(", ".join(d.priorities.map(func(k: String) -> String: return _rank(d, k))))
		elif i == 2 and done[2]:
			state = I18n.count("briefing.given", int(d.orders), {"n": int(d.orders)})
		words.add_child(Kit.para(state, 13, Look.TEXT_DIM))
		var mark: Control = Sign.of("stamp", 26, Look.GREEN) if done[i] == true else Kit.text(str(i + 1), 26, Look.TEXT, Look.hero)
		r.add_child(Kit.wide(Kit.row([Poster.hold(Poster.top(mark), 30), Kit.wide(words)], 8)))
	return Cards.skip(r)

static func _rank(d: Dictionary, id: String) -> String:
	for x: Dictionary in d.ranks:
		if str(x.id) == id:
			return str(x.name)
	return id

static func _both(p: PanelBase, both: HBoxContainer, d: Dictionary) -> void:
	Kit.clear(both)
	var list := Kit.col(2)
	var chosen := str(p.args.get("problem", ""))
	var now: Dictionary = {}
	for x: Dictionary in d.problems:
		if now.is_empty() or str(x.id) == chosen:
			now = x
	for i: int in d.problems.size():
		var x: Dictionary = d.problems[i]
		var words := Kit.col(1)
		words.add_child(Kit.para(str(x.title), 15, Look.TEXT, Look.ui_bold))
		words.add_child(Kit.para(_against(x, d.money), 13, Look.TEXT_DIM))
		var item := Item.of(Kit.row([Poster.hold(Poster.top(Kit.text(str(i + 1), 26, Look.TEXT, Look.hero)), 24), Kit.wide(words)], 6), x == now, func() -> void:
			p.args.problem = str(x.id)
			_both(p, both, d))
		list.add_child(Cards.attach(item, str(x.topic)))
	_rest(list, "briefing.close", d.close, d.money)
	_rest(list, "briefing.others", d.others, d.money)
	both.add_child(Poster.top(Poster.hold(list, LIST)))
	var detail := Kit.col(10)
	if now.is_empty():
		detail.add_child(Poster.note(Kit.t("briefing.none")))
	else:
		_detail(detail, now, d)
	both.add_child(Poster.top(Kit.wide(detail)))
	_drafts(p, now)

static func _rest(c: Container, key: String, list: Array, money: Dictionary) -> void:
	if list.is_empty():
		return
	c.add_child(Kit.gap(8))
	c.add_child(Cards.skip(Kit.para(Kit.t(key), 13, Look.TEXT_DIM)))
	for x: Dictionary in list:
		var words := Kit.col(0)
		words.add_child(Kit.para(_against(x, money), 14))
		c.add_child(Cards.attach(words, str(x.topic)))

static func _say(x: Dictionary, v: Variant, money: Dictionary) -> String:
	return CardBody.show(float(v), str(x.unit), money)

static func _counted(x: Dictionary) -> bool:
	return str(x.unit) == "number"

static func _against(x: Dictionary, money: Dictionary) -> String:
	if _counted(x):
		return str(x.name) + ": " + _say(x, x.now, money)
	return Kit.t("briefing.against.less" if x.less else "briefing.against", {"name": x.name, "now": _say(x, x.now, money), "line": _say(x, x.line, money)})

static func _head(c: Container, words: String) -> void:
	c.add_child(Kit.gap(2))
	c.add_child(Kit.line())
	c.add_child(Cards.skip(Kit.para(words, 15, Look.TEXT, Look.ui_bold)))

static func _detail(c: Container, x: Dictionary, d: Dictionary) -> void:
	var money: Dictionary = d.money
	c.add_child(Kit.heading(str(x.title), str(x.topic)))
	c.add_child(Cards.skip(Kit.para(str(x.about), 15)))
	if not _counted(x):
		_scale(c, x, money)
	if x.get("path") != null:
		c.add_child(Cards.attach(Kit.para(Kit.t("briefing.path" if float(x.path.now) > float(x.path.end) else "briefing.path.end", {"limit": _say(x, x.line, money), "now": _say(x, x.path.now, money), "pace": I18n.num(float(x.path.pace) * 100.0, 1), "end": _say(x, x.path.end, money), "date": I18n.date(int(x.path.due))}), 15), "procedure_path"))
	for y: Dictionary in x.also:
		c.add_child(Cards.attach(Kit.para(Kit.t("briefing.also", {"title": y.title, "what": _against(y, money)}), 15), str(y.topic)))
	if not x.parts.is_empty():
		_head(c, Kit.t("briefing.parts", {"name": _low(str(x.carrier))}))
		_parts(c, x, money)
	var moved: Array = x.changes.filter(func(y: Dictionary) -> bool: return absf(float(y.value)) >= 0.0005)
	if not moved.is_empty():
		var measure := "points" if moved[0].points else "share" if str(x.parts_unit) in ["percent", "percent0", "rate", "signed"] else "part"
		c.add_child(Cards.rich(Kit.t("briefing.changes", {"unit": Kit.t("briefing.changes." + measure), "list": ", ".join(moved.slice(0, 4).map(func(y: Dictionary) -> String: return "%s (%s)" % [_low(str(y.text)), Kit.signed(float(y.value), not y.points)]))}), 14, Look.TEXT_DIM))
	elif x.recorded:
		c.add_child(Poster.note(Kit.t("briefing.changes.first" if d.first else "briefing.changes.none")))
	if not x.facts.is_empty():
		c.add_child(Kit.gap(2))
		c.add_child(Poster.facts(x.facts.map(func(f: Dictionary) -> Control: return _fact(f, money)), 3))
	_ties(c, x, money)
	_head(c, Kit.t("briefing.left"))
	c.add_child(Cards.skip(Kit.para(str(x.left), 15)))
	_head(c, Kit.t("briefing.do"))
	for l: Dictionary in x.laws:
		c.add_child(_law(l, money))
		c.add_child(Kit.gap(2))
	if x.laws.is_empty() and x["do"].is_empty():
		c.add_child(Poster.note(Kit.t("briefing.do.none")))
	if not x["do"].is_empty():
		c.add_child(Poster.note(Kit.t("briefing.orders", {"list": "; ".join(x["do"].map(func(l: Dictionary) -> String: return _said(l)))})))
	c.add_child(TasksPage._row("briefing.look", x.look.map(func(t: Dictionary) -> Control: return Cards.skip(Kit.button(Kit.t("tab." + str(t.tab)), func() -> void: Game.open_panel.emit(str(t.panel), {"tab": str(t.tab)}))))))

static func _lever(l: Dictionary) -> Control:
	return TasksPage._lever(l.merged({"text": _said(l)}, true) if _told(l) else l)

static func _told(l: Dictionary) -> bool:
	return str(l.get("action", "")) == "cabinet.instruct" and l.get("params", {}).has("order")

static func _said(l: Dictionary) -> String:
	if _told(l):
		return Poster.capital(Kit.option_text("cabinet.instruct", "order", str(l.params.order)))
	var b: Button = TasksPage._lever(l)
	var words := b.text
	b.free()
	return words

static func _scale(c: Container, x: Dictionary, money: Dictionary) -> void:
	var rows: Array = [[Kit.t("briefing.ours"), x.now, Look.fill(Look.RED)], [str(x.whose), x.line, Look.TEXT_DIM]]
	if not is_equal_approx(float(x.line), float(x.median)):
		rows.append([Kit.t("briefing.median"), x.median, Look.RULE])
	var top: float = rows.reduce(func(n: float, r: Array) -> float: return maxf(n, absf(float(r[1]))), 0.000001)
	for r: Array in rows:
		var ours: bool = r[0] == rows[0][0]
		var line := Poster.line(str(r[0]), ScaleBar.of([[absf(float(r[1])) / top, r[2]]], 1.0, [], 14.0), _say(x, r[1], money), str(x.topic) if ours else "")
		c.add_child(line if ours else Cards.skip(line))
	c.add_child(Poster.note(Kit.t("briefing.place", {"place": int(x.place), "of": int(x.of)})))

static func _parts(c: Container, x: Dictionary, money: Dictionary) -> void:
	var top: float = x.parts.reduce(func(n: float, y: Dictionary) -> float: return maxf(n, absf(float(y.value))), 0.000001)
	for y: Dictionary in x.parts:
		var v := float(y.value)
		var unit := str(y.get("unit", x.parts_unit))
		c.add_child(Poster.line(str(y.name), ScaleBar.of([[absf(v) / top, Look.TEXT if v >= 0.0 else Look.RULE]], 1.0, [], 14.0), CardBody.show(v, unit, money, true), str(y.get("topic", ""))))

static func _low(s: String) -> String:
	return s if s.left(2) == s.left(2).to_upper() else s.left(1).to_lower() + s.substr(1)

static func _ties(c: Container, x: Dictionary, money: Dictionary) -> void:
	for side: Array in [[x.movers, "briefing.movers"], [x.moves, "briefing.moves"]]:
		if side[0].is_empty():
			continue
		_head(c, Kit.t(side[1], {"name": _low(str(x.carrier))}))
		for way: Array in [[1, "up", "briefing.up"], [-1, "down", "briefing.down"], [0, "", "briefing.both"]]:
			var list: Array = side[0].filter(func(y: Dictionary) -> bool: return int(y.sign) == way[0]).map(func(y: Dictionary) -> String: return "[[%s|%s]]" % [y.topic, _low(str(y.name))] + ("" if y.value == null else " (%s)" % CardBody.show(float(y.value), str(y.unit), money)))
			if not list.is_empty():
				c.add_child(Cards.rich(Kit.t(way[2], {"list": ", ".join(list)}), 15))
	if not x.movers.is_empty() or not x.moves.is_empty():
		c.add_child(Cards.skip(Kit.link(Kit.t("briefing.chain"), func() -> void: Game.open_panel.emit("chronicle", {"tab": "chain", "figure": str(x.topic)}), 15)))

static func _fact(f: Dictionary, money: Dictionary) -> Control:
	var c := Poster.fact(CardBody.show(float(f.value), str(f.unit), money), str(f.name), str(f.topic))
	var b: Dictionary = f.beside
	if b.value != null:
		c.add_child(Kit.para(Kit.t("briefing.beside." + str(b.kind), {"n": CardBody.show(float(b.value), str(f.unit), money) if b.kind == "median" else I18n.percent(float(b.value), 1)}), 13, Look.TEXT_DIM))
	return c

static func _law(l: Dictionary, money: Dictionary) -> Control:
	var words := Kit.col(2)
	var what := Kit.para(Poster.capital(RichCard.plain(str(l.text))), 15, Look.TEXT, Look.ui_medium)
	words.add_child(Cards.skip(what) if str(l.topic) == "" else Cards.attach(what, str(l.topic)))
	if l.vote != null:
		var key := "briefing.vote.yes" if l.vote.passes else "briefing.vote.no" if l.vote.stop == null else "briefing.vote." + str(l.vote.stop)
		words.add_child(Cards.skip(Kit.para(Kit.t(key, {"yes": int(l.vote.yes), "needed": int(l.vote.needed), "over": int(l.vote.over)}), 14, Look.GREEN if l.vote.passes else Look.fill(Look.RED))))
	if l.budget != null:
		var b: Dictionary = l.budget
		words.add_child(Cards.skip(Kit.para(Kit.t("briefing.budget" if b.clear else "briefing.budget.unclear", {"low": CardBody.show(float(b.low), "money", money, true), "high": CardBody.show(float(b.high), "money", money, true), "months": int(b.months)}), 14, Look.TEXT_DIM)))
	for side: Array in [[true, "briefing.glad"], [false, "briefing.sore"]]:
		var who: Array = l.minds.filter(func(m: Dictionary) -> bool: return bool(m.glad) == side[0]).map(func(m: Dictionary) -> String: return "[[%s|%s]]" % [m.party, m.name])
		if not who.is_empty():
			words.add_child(Cards.rich(Kit.t(side[1], {"list": ", ".join(who)}), 14, Look.TEXT_DIM))
	for m: Dictionary in l.minds:
		if m.leaves:
			words.add_child(Cards.skip(Kit.para(Kit.t("briefing.leaves", {"party": m.name}), 14, Look.fill(Look.RED))))
	return words

static func draft(l: Dictionary) -> Dictionary:
	var out := {"id": "", "title": Kit.t("goals.draft"), "text": "", "run": func() -> void: Game.open_panel.emit("law", {"tab": "new_law", "ops": l.ops, "title": l.title})}
	return out if str(l.topic) == "" else out.merged({"card": [str(l.topic), "", {}]})

static func _drafts(p: PanelBase, x: Dictionary) -> void:
	for head: String in ["briefing.draft", "briefing.do.now"]:
		p.withdraw(Kit.t(head))
	if x.is_empty() or not Game.can_act():
		return
	p.offer(x["do"].map(func(l: Dictionary) -> Control: return _lever(l)), Kit.t("briefing.do.now"), true)
	p.offer(x.laws.map(func(l: Dictionary) -> Dictionary: return draft(l).merged({"title": str(l.title)}, true)), Kit.t("briefing.draft"), true)

static func _priorities(p: PanelBase, d: Dictionary) -> void:
	p.add(Cards.skip(Kit.para(Kit.t("briefing.priorities.about"), 15)))
	Reins._priorities(p, d)
	for x: Dictionary in d.ranks:
		var list: Array = d.problems.filter(func(y: Dictionary) -> bool: return y.ranks != null and y.ranks.has(x.id)).map(func(y: Dictionary) -> String: return str(y.title))
		if not list.is_empty():
			p.add(Cards.skip(Poster.line(str(x.name), Kit.para("; ".join(list), 14, Look.TEXT if d.priorities.has(x.id) else Look.TEXT_DIM))))

static func _decisions(p: PanelBase, d: Dictionary) -> void:
	var left := Kit.col(10)
	left.add_child(Cards.skip(Kit.para(Kit.t("briefing.decisions.about"), 15)))
	left.add_child(Cards.skip(Kit.para(I18n.count("briefing.given", int(d.orders), {"n": int(d.orders)}), 18, Look.TEXT, Look.ui_bold)))
	var wait := "" if d.ready else Kit.t("briefing.wait.both" if d.priorities.is_empty() and int(d.orders) == 0 else "briefing.wait.priorities" if d.priorities.is_empty() else "briefing.wait.orders")
	if wait != "":
		left.add_child(Poster.note(wait))
	p.offer([{"id": "", "title": Kit.t("briefing.end"), "text": wait, "main": true, "shut": not d.ready, "run": func() -> void: Game.open_panel.emit("end_turn", {})}])
	var right := Kit.col(10)
	Poster.hold(right, TurnPage.SIDE)
	TurnPage._waits(right, d)
	p.add(Kit.row([Poster.top(Kit.wide(left)), Poster.top(right)], 30))
