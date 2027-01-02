class_name TalksPage
extends RefCounted

static var _pick := {}

static func _picked(g: Dictionary) -> Dictionary:
	var mark := "%d:%d" % [Game.me(), Game.date()]
	if str(_pick.get("mark", "")) != mark:
		_pick = {"mark": mark, "parties": g.chosen.map(func(x: Variant) -> int: return int(x)), "laws": {}}
	return _pick

static func fill(p: PanelBase) -> void:
	var now := p.serial()
	var ask := {}
	if str(_pick.get("mark", "")) == "%d:%d" % [Game.me(), Game.date()]:
		ask.parties = _pick.parties
	var g: Variant = await p.get_data("politics.talks", ask)
	if g == null:
		if now == p.serial():
			p.add(Kit.dim(Kit.t("ui.majority.none"), 15))
		return
	if g.phase != "open":
		_closed(p, g)
		return
	var task: bool = g.role == "task" and Game.can_act()
	var laws := {}
	if task:
		var pick := _picked(g)
		for x in g.parties:
			if x.has("laws") and x.chosen:
				var usual: Array = x.laws.filter(func(l: Dictionary) -> bool: return l.usual).map(func(l: Dictionary) -> Array: return l.ops)
				laws[int(x.party.id)] = pick.laws.get(int(x.party.id), usual)
		for x in g.verdict.help:
			var i := int(x.party.id)
			if x.choice and pick.laws.has(i):
				laws[i] = pick.laws[i]
		if not pick.laws.is_empty():
			g = await p.get_data("politics.talks", {"parties": pick.parties, "laws": _list(laws)})
			if g == null:
				return
	var over: bool = int(g.seats) >= int(g.need)
	p.add(Poster.lead("%d / %d" % [int(g.seats), int(g.seats_total)], Kit.t("ui.talks.lead" if task else "ui.talks.first", {"n": int(g.need)}), 0, 1, "majority"))
	p.add(Kit.para(Kit.t("ui.talks.role." + str(g.role), {"party": g.task.name}), 18, Look.TEXT, Look.ui_medium))
	p.add(Poster.note(Kit.t("ui.talks.month" if int(g.limit) > 0 else "ui.talks.month_free", {"n": int(g.months), "limit": int(g.limit)})))
	if task and g.others != null:
		p.add(MajorityPage._alarm(Kit.t("ui.talks.others", {"list": ", ".join(g.others.map(func(x: Dictionary) -> String: return str(x.name)))}), "coalition"))
	if g.last != null:
		var said: Array = g.last.refused.map(func(x: Dictionary) -> String: return "%s: %s" % [x.party.name, x.text])
		if g.last.fault != null:
			said.append(str(g.last.fault))
		p.add(MajorityPage._alarm(Kit.t("ui.talks.last", {"why": "; ".join(said)}), "coalition"))
	p.add(_hall(g, over))
	p.section(Kit.t("ui.talks.table" if task else "ui.talks.parties"), "coalition")
	var order: Array = g.parties.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.seats) > int(b.seats))
	for x in order:
		p.add(_row(p, x, task))
	if task:
		_deal(p, g, laws)
	var told: Array = order.filter(func(x: Dictionary) -> bool: return x.has("why") and (x.chosen or not task))
	if not told.is_empty():
		p.section(Kit.t("ui.talks.terms"), "pledge")
	for x in told:
		p.add(_party(p, x, laws, task, int(g.terms)))
	if not g.verdict.help.is_empty():
		p.section(Kit.t("ui.talks.outside"), "pledge")
	for x in g.verdict.help:
		p.add(_helper(p, x, laws, task))

static func _closed(p: PanelBase, g: Dictionary) -> void:
	p.add(Kit.para(Kit.t("ui.talks.phase." + str(g.phase)), 18, Look.TEXT, Look.ui_medium))
	if g.next_election != null:
		p.add(Cards.attach(Kit.para(Kit.t("ui.next_election", {"date": I18n.date(int(g.next_election))}), 15, Look.TEXT_DIM), "next_election"))
	p.offer([Cards.skip(Kit.button(Kit.t("ui.inbox.room.coalition"), func() -> void: Game.open_panel.emit("cabinet", {"tab": "majority"})))])

static func _list(laws: Dictionary) -> Array:
	var out := []
	for i: int in laws:
		if laws[i].is_empty():
			out.append({"party": i})
		for ops in laws[i]:
			out.append({"party": i, "ops": ops})
	return out

static func _do(p: PanelBase, action: String, params: Dictionary, words: String, great := false) -> Dictionary:
	return {"id": action, "title": Kit.t(words), "text": Deed.said(action), "main": great, "card": ["action." + action, "", params], "run": func() -> void:
		await Game.act(action, params)
		if is_instance_valid(p) and p.is_inside_tree():
			p.reload()}

static func _hall(g: Dictionary, over: bool) -> Control:
	var inside: Array = g.parties.filter(func(x: Dictionary) -> bool: return x.chosen)
	var out: Array = g.parties.filter(func(x: Dictionary) -> bool: return not x.chosen)
	inside.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.seats) > int(b.seats))
	var list: Array = inside.map(func(x: Dictionary) -> Dictionary: return {"seats": x.seats, "color": x.party.color})
	list.append({"seats": out.reduce(func(n: int, x: Dictionary) -> int: return n + int(x.seats), 0), "color": Look.NIGHT_RULE.to_html()})
	var c := Chamber.of(list, int(g.seats_total), int(g.need))
	Cards.attach(c, "majority")
	var hub := Kit.col(-6)
	var big := Kit.text(("+" if over else "−") + str(absi(int(g.seats) - int(g.need))), 48, Look.TEXT, Look.hero)
	big.add_theme_font_size_override("font_size", Look.scale("lead", 48))
	for l: Label in [big, Kit.text(Kit.t("shell.majority.hub." + ("over" if over else "short")), 13, Look.TEXT_DIM)]:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		hub.add_child(l)
	hub.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	hub.grow_vertical = Control.GROW_DIRECTION_BEGIN
	hub.mouse_filter = Control.MOUSE_FILTER_IGNORE
	c.add_child(hub)
	return c

static func _answer(x: Dictionary) -> Array:
	if x.leads:
		return [Kit.t("ui.talks.leads"), 0]
	if not x.asked:
		return [Kit.t("ui.talks.small"), 0]
	if not x.has("joins"):
		return ["", 0]
	if x.apart:
		return [Kit.t("ui.talks.apart"), -1]
	if not x.joins:
		return [Kit.t("ui.talks.no", {"why": str(x.refusal)}), -1]
	return [Kit.t("ui.talks.yes") if int(x.price) == 0 else I18n.count("ui.talks.for", int(x.price), {"n": int(x.price)}), 1]

static func _mark(side: int) -> Control:
	return Sign.of("plus" if side > 0 else "minus", 14, Look.GREEN if side > 0 else Look.fill(Look.RED)) if side != 0 else Control.new()

static func _row(p: PanelBase, x: Dictionary, task: bool) -> Control:
	var said := _answer(x)
	var words := Kit.wide(Kit.para(str(said[0]), 15, Look.TEXT if said[1] != 0 else Look.TEXT_DIM))
	var r := Kit.row([Kit.fixed(MajorityPage._party(x.party), 92), Kit.fixed(PageCards.give(Kit.number(str(int(x.seats)), Look.TEXT, 18), "talks.seats", str(x.party.ref), x.seats, "number", {"facts": [PageCards.fact("polls", float(x.polls), "percent", str(x.party.ref))]}, {"who": str(x.party.name)}), 44), Kit.fixed(_mark(said[1]), 16), _told(words, x) if x.has("why") else words], 12)
	if not task or x.leads or not x.asked:
		return r
	r.add_child(Cards.skip(Kit.text(Kit.t("ui.talks.in" if x.chosen else "ui.talks.out"), 15, Look.TEXT if x.chosen else Look.TEXT_DIM, Look.ui_bold)))
	return p.pick(r, str(x.party.ref), str(x.party.name), [{"id": "", "title": Kit.t("shell.talks.drop" if x.chosen else "shell.talks.invite"), "text": "", "run": func() -> void:
		var i := int(x.party.id)
		_pick.parties.erase(i)
		_pick.laws.erase(i)
		if not x.chosen:
			_pick.parties.append(i)
		p.reload()}])

static func _deal(p: PanelBase, g: Dictionary, laws: Dictionary) -> void:
	p.section(Kit.t("ui.talks.deal"), "coalition")
	var v: Dictionary = g.verdict
	if g.trouble != null:
		p.add(DraftPage.refused(I18n.error(str(g.trouble))))
	if v.agreed:
		p.add(Kit.row([_mark(1), Kit.wide(Kit.para(Kit.t("ui.talks.agreed" if g.chosen.size() > 1 else "ui.talks.alone" if v.help.is_empty() else "ui.talks.backed"), 17, Look.TEXT, Look.ui_bold))], 10))
	for x in v.refused:
		p.add(DraftPage.refused("%s: %s" % [x.party.name, x.text]))
	if v.fault != null:
		p.add(DraftPage.refused(Poster.capital(str(v.fault))))
	var list: Array = [_do(p, "politics.form_cabinet", {"parties": _pick.parties, "laws": _list(laws)}, "ui.talks.invite", true)]
	if g.advice != null:
		list.append(Cards.skip(Kit.button(Kit.t("ui.talks.advice"), func() -> void:
			_pick.parties = g.advice.parties.map(func(x: Variant) -> int: return int(x))
			_pick.laws = {}
			p.reload())))
	if not g.keeps:
		list.append(_do(p, "politics.return_task", {}, "ui.talks.back"))
	p.offer(list)
	p.add(Poster.note(Kit.t("ui.talks.bounds" if g.keeps else "ui.talks.free")))

static func _told(c: Control, x: Dictionary) -> Control:
	var whole: float = x.why.reduce(func(n: float, y: Dictionary) -> float: return n + float(y.value), 0.0)
	var facts: Array = [PageCards.fact("price", float(x.price), "number", PageCards.topic("talks.price", str(x.party.ref)))]
	if x.refusal != null:
		facts.append(PageCards.said("refusal", str(x.refusal)))
	_price(Control.new(), x, -1).free()
	return PageCards.give(c, "talks.answer", str(x.party.ref), whole, "signed", {"good": 1, "facts": facts, "parts": PageCards.parts(x.why.map(func(y: Dictionary) -> Dictionary: return {"name": y.text, "value": y.value}), whole)}, {"who": str(x.party.name)})

static func _price(c: Control, x: Dictionary, most: int) -> Control:
	return PageCards.give(c, "talks.price", str(x.party.ref), x.price, "number", {"facts": [PageCards.fact("most", float(most), "number")] if most >= 0 else []}, {"who": str(x.party.name)})

static func _party(p: PanelBase, x: Dictionary, laws: Dictionary, task: bool, most: int) -> Control:
	var i := int(x.party.id)
	var said := _answer(x)
	var c := Kit.col(8)
	c.add_child(Kit.row([AssemblyPage.block(x.party), Kit.wide(Kit.term(str(x.party.name), str(x.party.ref), 18, Look.TEXT, Look.ui_bold)), Cards.attach(Kit.text(Kit.t("shell.majority.seats", {"n": int(x.seats)}), 15, Look.TEXT_DIM), str(x.party.ref))], 10))
	c.add_child(_told(Kit.row([_mark(said[1]), Kit.wide(Kit.para(str(said[0]), 15, Look.TEXT, Look.ui_medium))], 9), x))
	var two := GridContainer.new()
	two.columns = 2
	two.add_theme_constant_override("h_separation", 18)
	two.add_theme_constant_override("v_separation", 4)
	two.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for y in x.why:
		var r := Poster.reason(Poster.capital(str(y.text)), float(y.value))
		if r:
			two.add_child(r)
	c.add_child(_told(two, x))
	if int(x.price) > most:
		c.add_child(_price(Kit.para(Kit.t("ui.talks.dear", {"n": int(x.price), "most": most}), 15), x, most))
	_wishes(p, c, x, laws.get(i, []), task, most)
	return Kit.card(c)

static func _helper(p: PanelBase, x: Dictionary, laws: Dictionary, task: bool) -> Control:
	var c := Kit.col(8)
	c.add_child(Kit.row([AssemblyPage.block(x.party), Kit.wide(Kit.term(str(x.party.name), str(x.party.ref), 18, Look.TEXT, Look.ui_bold)), Cards.attach(Kit.text(Kit.t("shell.majority.seats", {"n": int(x.seats)}), 15, Look.TEXT_DIM), str(x.party.ref))], 10))
	c.add_child(_price(Kit.para(I18n.count("ui.talks.help", int(x.price), {"party": x.party.name, "n": int(x.price)}), 15), x, -1))
	if not x.choice and int(x.price) > 0:
		c.add_child(_price(Kit.dim(Kit.t("ui.talks.no_choice"), 13), x, -1))
	var usual: Array = x.laws.filter(func(l: Dictionary) -> bool: return l.usual).map(func(l: Dictionary) -> Array: return l.ops)
	_wishes(p, c, x, laws.get(int(x.party.id), usual), task and x.choice, int(x.price))
	return Kit.card(c)

static func _wishes(p: PanelBase, c: VBoxContainer, x: Dictionary, given: Array, task: bool, most: int) -> void:
	var i := int(x.party.id)
	if not x.laws.is_empty():
		c.add_child(Cards.skip(Kit.text(Kit.t("ui.talks.asks"), 14, Look.TEXT_DIM)))
	for k in x.laws.size():
		var l: Dictionary = x.laws[k]
		var acts: Array = []
		var on := given.has(l.ops)
		var text := Kit.col(0)
		for s in l.text:
			text.add_child(Kit.para(Poster.capital(str(s)), 15, Look.TEXT if l.open else Look.TEXT_DIM))
		if not l.open:
			text.add_child(Kit.dim(Kit.t("ui.talks.against", {"list": ", ".join(l.against.map(func(y: Dictionary) -> String: return str(y.name)))}), 13))
		var r := Kit.row([Kit.wide(text)], 12)
		if task and l.open and (on or given.size() < most):
			acts = [{"id": "", "title": Kit.t("shell.talks.unpromise" if on else "shell.talks.promise"), "text": "", "run": func() -> void:
				var next := given.duplicate()
				next.erase(l.ops)
				if not on:
					next.append(l.ops)
				_pick.laws[i] = next
				p.reload()}]
		if on or l.usual and not task:
			r.add_child(Kit.text(Kit.t("ui.talks.promised"), 14, Look.TEXT_DIM))
		c.add_child(p.pick(Cards.attach(r, MandatePage._of(l.ops, "pledge")), "wish:%d/%d" % [i, k], "%s: %s" % [x.party.name, ", ".join(l.text.map(func(s: Variant) -> String: return str(s)))], acts))
