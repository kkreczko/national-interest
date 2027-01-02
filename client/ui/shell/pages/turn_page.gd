class_name TurnPage
extends RefCounted

const SIDE := 384.0
const LISTED := 2
const LINK := 156.0
const ROOMY := 860.0

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("guide.turn", {"lang": I18n.lang})
	if d == null:
		return
	if int(d.months) == 0:
		p.add(Poster.lead(I18n.date(int(d.to)), Kit.t("guide.turn.first")))
	else:
		var n := int(d.figures.over)
		p.add(Cards.skip(Poster.lead(str(n), I18n.count("guide.turn.over", n))))
		p.add(Poster.note(_span(d)))
	await _chains(p, d)
	if not await p.breathe():
		return
	var left := Kit.col(12)
	var right := Kit.col(12)
	var beside := p.size.x >= ROOMY
	if beside:
		Poster.hold(right, SIDE)
	if beside:
		p.add(Kit.row([Kit.wide(left), right], 34))
	else:
		p.add(right)
		p.add(left)
	_waits(right, d)
	if not await p.breathe() or not await _orders(p, right, d):
		return
	_figures(left, d)
	if await p.breathe():
		await _decided(p, left, d)

static func _span(d: Dictionary) -> String:
	return Kit.t("guide.turn.month", {"from": I18n.date(int(d.from))}) if int(d.months) == 1 else Kit.t("guide.turn.months", {"from": I18n.date(int(d.from)), "to": I18n.date(int(d.to))})

static func _chains(p: PanelBase, d: Dictionary) -> void:
	if d.figures.chains.is_empty():
		return
	p.section(Kit.t("turn.chains"))
	p.add(Poster.note(Kit.t("turn.chains.about")))
	for x: Dictionary in d.figures.chains:
		if not await p.breathe():
			return
		var line := Kit.flow([], 8)
		if x.root != null:
			var why := str(x.root.cause) if x.root.cause != null else ""
			line.add_child(_link([Kit.para(Poster.capital(str(x.root.name)), 15, Look.TEXT, Look.ui_medium)] + ([Kit.para(why, 13, Look.TEXT_DIM)] if why != "" and why != str(x.root.name) else []), Look.TEXT_DIM))
			line.add_child(_onward(x.root.share))
		for s: Dictionary in x.steps:
			line.add_child(_step(s, d.money))
			if s.share != null:
				line.add_child(_onward(s.share))
		p.add(line)

static func _link(items: Array, tone: Color) -> Control:
	var b := Loom.block(items, tone, true)
	b.custom_minimum_size.x = LINK
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Cards.skip(b)

static func _onward(share: float) -> Control:
	var l := Kit.text(Kit.t("turn.chains.part", {"n": I18n.percent(share, 0)}), 14, Look.TEXT_DIM)
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Cards.skip(l)

static func _step(s: Dictionary, money: Dictionary) -> Control:
	var words := Poster.capital(str(s.name))
	var name := Cards.skip(Kit.link(words, func() -> void: Game.open_panel.emit("chronicle", {"tab": "why", "figure": str(s.figure), "months": 12}), 15))
	name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var tone := Reason.tone(float(s.to) - float(s.from), int(s.good))
	return _link([name, Kit.text(Kit.t("guide.turn.change", {"from": _say(s, s.from, money), "to": _say(s, s.to, money)}), 14, tone)], tone)

static func _section(c: Container, words: String) -> void:
	if c.get_child_count() > 0:
		c.add_child(Kit.gap(2))
	c.add_child(Kit.rule())
	c.add_child(Kit.heading(words))

static func _door(key: String, panel: String, args: Dictionary) -> Button:
	var b := Kit.button(Kit.t(key), func() -> void: Game.open_panel.emit(panel, args))
	b.add_theme_font_size_override("font_size", 14)
	b.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return Cards.skip(b)

static func _figures(c: Container, d: Dictionary) -> void:
	if int(d.months) == 0:
		return
	_section(c, Kit.t("guide.turn.moved"))
	for x: Dictionary in d.figures.list:
		c.add_child(_figure(x, d.money))
		c.add_child(Kit.line())
	if d.figures.list.is_empty():
		c.add_child(Poster.note(Kit.t("guide.turn.moved.none")))
	var notes: Array = [Kit.t("guide.turn.measure")]
	if int(d.figures.unranked) > 0:
		notes.append(I18n.count("guide.turn.unranked", int(d.figures.unranked), {"n": int(d.figures.unranked)}))
	c.add_child(Poster.note(" ".join(notes)))

static func _figure(x: Dictionary, money: Dictionary) -> Control:
	var way := int(signf(float(x.to) - float(x.from)))
	var words := Kit.col(2)
	words.add_child(Kit.para(Poster.capital(str(x.name)), 17, Look.TEXT, Look.ui_bold))
	words.add_child(Kit.para(Kit.t("guide.turn.change", {"from": _say(x, x.from, money), "to": _say(x, x.to, money)}), 15))
	words.add_child(Kit.para(Kit.t("guide.turn.times." + str(x.against), {"n": I18n.num(float(x.times), 1)}), 13, Look.TEXT_DIM))
	if not x.reasons.is_empty():
		words.add_child(Kit.para(Kit.t("guide.turn.reasons", {"list": ", ".join(x.reasons.map(func(r: Dictionary) -> String: return _reason(r)))}), 14))
	if not x.affects.is_empty():
		words.add_child(Cards.rich(Kit.t("guide.turn.affects", {"list": ", ".join(x.affects.map(func(a: Dictionary) -> String: return "[[%s|%s]]" % [a.topic, _low(str(a.name))]))}), 14, Look.TEXT_DIM))
	var door := _door("why.open", "chronicle", {"tab": "why", "figure": str(x.topic), "months": 1}) if x.why else _door("guide.turn.course", "chronicle", {"tab": "history", "figure": str(x.topic)})
	return Cards.attach(Kit.row([Poster.hold(Poster.top(Trend.arrow(way, int(x.good), 20.0)), 26), Kit.wide(words), door], 12), str(x.topic))

static func _say(x: Dictionary, v: Variant, money: Dictionary) -> String:
	var close := CardBody.show(float(x.from), str(x.unit), money) == CardBody.show(float(x.to), str(x.unit), money)
	return Reason.whole({"unit": x.unit, "money": money}, absf(float(x.to) - float(x.from))).call(float(v)) if close or str(x.unit) in Reason.SHARES else CardBody.show(float(v), str(x.unit), money)

static func _low(s: String) -> String:
	return s if s.left(2) == s.left(2).to_upper() else s.left(1).to_lower() + s.substr(1)

static func _reason(r: Dictionary) -> String:
	return _low(str(r.text)) + (" (%s)" % str(r.cause) if r.get("cause") != null and str(r.cause) != str(r.text) else "")

static func _decided(p: PanelBase, c: Container, d: Dictionary) -> void:
	if int(d.months) == 0:
		return
	_section(c, Kit.t("guide.turn.decided"))
	for x: Dictionary in d.decided:
		var head := Kit.link(str(x.name), func() -> void: Game.open_panel.emit(str(x.panel), {"tab": str(x.tab)}), 16)
		c.add_child(Cards.skip(head))
		for e: Dictionary in x.events:
			if not await p.breathe():
				return
			c.add_child(_event(e))
		if int(x.more) > 0:
			c.add_child(Cards.skip(Kit.link(I18n.count("guide.turn.more", int(x.more), {"n": int(x.more)}), func() -> void: Game.open_panel.emit("chronicle", {"tab": "events"}), 14)))
	if d.decided.is_empty():
		c.add_child(Poster.note(Kit.t("guide.turn.decided.none")))
	c.add_child(Kit.flow([_door("guide.turn.press", "press", {}), _door("guide.turn.events", "chronicle", {"tab": "events"})], 8))

static func _event(e: Dictionary) -> Control:
	var c := Kit.col(1)
	c.add_child(Kit.para(RecordPage.headline(e), 15, Look.TEXT, Look.ui_medium))
	var one: Array = [e] + e.get("alike", [])
	var bodies := func(list: Array) -> void:
		for x: Dictionary in list:
			if str(x.body) != "" and not str(x.body).begins_with("event."):
				c.add_child(Cards.rich(str(x.body), 14, Look.TEXT_DIM))
	bodies.call(one.slice(0, LISTED))
	if one.size() > LISTED:
		var more := Kit.link("▸ " + Kit.t("news.others", {"n": one.size() - LISTED}), func() -> void: pass, 13)
		more.pressed.connect(func() -> void:
			more.queue_free()
			bodies.call(one.slice(LISTED)))
		c.add_child(Cards.skip(more))
	return Kit.row([Poster.hold(Kit.col(0), 10), Kit.wide(c)], 6)

static func _waits(c: Container, d: Dictionary) -> void:
	_section(c, Kit.t("guide.turn.waits"))
	for x: Dictionary in d.waits:
		var words := Kit.col(1)
		var name := str(x.title) if x.get("title") != null else Kit.t("guide.turn.election")
		words.add_child(Kit.para(RichCard.plain(name), 15, Look.TEXT, Look.ui_medium))
		var when := Kit.t("guide.turn.vote" if x.kind == "bill" else "guide.turn.by" if x.kind == "call" else "guide.turn.on", {"date": I18n.date(int(x.due))})
		words.add_child(Kit.text(when, 13, Look.RED if int(x.left) <= 1 else Look.TEXT_DIM))
		var door := _door("ui.inbox.open", "inbox", {"call": x.id}) if x.kind == "call" else _door("ui.inbox.open", "law", {"tab": "bills" if x.kind == "bill" else "elections"})
		var row := Kit.row([Kit.wide(words), door], 10)
		c.add_child(Cards.attach(row, "cabinet_call/" + str(x.id)) if x.kind == "call" else Cards.skip(row))
		c.add_child(Kit.line())
	if d.waits.is_empty():
		c.add_child(Poster.note(Kit.t("ui.matters.none")))

static func _orders(p: PanelBase, c: Container, d: Dictionary) -> bool:
	_section(c, Kit.t("guide.turn.orders"))
	for x: Dictionary in d.orders:
		if not await p.breathe():
			return false
		c.add_child(_order(x, d))
		c.add_child(Kit.line())
	var done: Array = d.get("completed", [])
	if not done.is_empty():
		c.add_child(Kit.para(Kit.t("news.completed"), 15, Look.TEXT, Look.ui_medium))
		for e: Dictionary in done:
			if not await p.breathe():
				return false
			c.add_child(_event(e))
	if d.orders.is_empty() and done.is_empty():
		c.add_child(Poster.note(Kit.t("guide.turn.orders.none" if int(d.months) > 0 else "guide.turn.orders.first")))
	return true

static func _order(x: Dictionary, d: Dictionary) -> Control:
	var words := Kit.col(2)
	words.add_child(Kit.para(RichCard.plain(str(x.text)) if str(x.text) != str(x.get("key", "")) and str(x.text) != "" else str(x.name), 15, Look.TEXT, Look.ui_medium))
	var when := I18n.date(int(x.date))
	match str(x.state):
		"debate": when = Kit.t("guide.turn.state.debate", {"date": I18n.date(int(x.vote_on))})
		"delivery": when = Kit.t("guide.turn.state.delivery", {"n": I18n.percent(float(x.done), 0) if x.done != null else ""})
		"rejected", "withdrawn", "law": when = Kit.t("guide.turn.state." + str(x.state))
	var state := Kit.text(when, 13, Look.TEXT_DIM)
	words.add_child(Cards.attach(state, "law/%d" % int(x.law)) if x.law != null else state)
	for m: Dictionary in x.moved:
		var room := absf(float(m.value))
		words.add_child(Cards.attach(Kit.para(Kit.t("guide.turn.did", {"name": Poster.capital(str(m.name)), "n": _shift(m, room, d.money)}), 14, Look.GREEN if float(m.value) * int(m.good) > 0.0 else Look.fill(Look.RED) if int(m.good) != 0 else Look.TEXT), str(m.topic)))
	for l: Dictionary in x.lines:
		words.add_child(Cards.attach(Kit.para(Kit.t("guide.turn.line", {"name": Poster.capital(str(l.name)), "from": _say(l, l.from, d.money), "to": _say(l, l.to, d.money)}), 14), str(l.topic)))
	for e: Dictionary in x.events:
		words.add_child(Kit.para(RecordPage.headline(e), 14, Look.TEXT_DIM))
	if x.moved.is_empty() and x.lines.is_empty() and x.events.is_empty() and str(x.state) != "debate" and int(d.months) > 0:
		words.add_child(Kit.para(Kit.t("guide.turn.untraced"), 13, Look.TEXT_DIM))
	if x.law != null:
		if not x.did.is_empty():
			words.add_child(Cards.skip(Kit.dim(Kit.t("did.against"), 13)))
		for m: Dictionary in x.did:
			words.add_child(Cards.attach(Kit.para(Kit.t("did.first", {"name": Poster.capital(str(m.name)), "n": Did.lead(m)}), 14), str(m.topic)))
		return Kit.row([Kit.wide(words), _door("did.door", "law", {"tab": "laws", "law": int(x.law)})], 10)
	if x.bill != null:
		return Kit.row([Kit.wide(words), _door("ui.inbox.open", "law", {"tab": "bills"})], 10)
	return Cards.attach(words, "action." + str(x.action)) if x.known else words

static func _shift(m: Dictionary, room: float, money: Dictionary) -> String:
	var unit := str(m.unit)
	if unit in Reason.SHARES:
		return Reason.signed(Reason.step({"unit": unit, "money": money}, room), float(m.value)) + " " + Kit.t("cards.points")
	return CardBody.show(float(m.value), unit, money, true)
