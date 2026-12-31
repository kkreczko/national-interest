class_name CounselPage
extends RefCounted

static func answer(box: AskBox, r: Dictionary) -> void:
	var out: VBoxContainer = box._out
	var names := {}
	for c in r.cards:
		names[c.topic] = c.name
	if r.get("forecast") != null:
		for x in r.forecast.figures:
			names[x.topic] = x.name
	out.add_child(Kit.line())
	if r.cards.is_empty() and r.get("forecast") == null:
		out.add_child(Kit.para(Kit.t("ask.unknown"), 17, Look.TEXT, Look.ui_medium))
		return
	for p in r.parts:
		var c := Kit.col(4)
		c.add_child(Cards.skip(Kit.para(str(p.text), 17, Look.TEXT, Look.ui_medium)))
		c.add_child(Kit.flow(p.topics.map(func(t: String) -> Control: return CardBody.link(str(names.get(t, t)), t, "", 13)), 14))
		out.add_child(c)
	if r.get("note") != null:
		out.add_child(Cards.skip(Kit.dim(Kit.t("ask.note", {"why": I18n.error(str(r.note))}), 13)))
	if str(r.get("missing", "")).strip_edges() != "":
		out.add_child(DraftPage.refused(str(r.missing)))
	if r.get("forecast") != null:
		_forecast(box, r.forecast)
	if r.cards.is_empty():
		return
	out.add_child(Kit.heading(Kit.t("ask.cards")))
	for c in r.cards:
		out.add_child(_figure(c))
		out.add_child(Kit.line())

static func _figure(c: Dictionary) -> Control:
	var box := Kit.col(5)
	var v: Dictionary = c.value if c.value is Dictionary else {}
	var unit := str(c.unit)
	var money: Dictionary = c.money if c.money is Dictionary else {}
	var now := CardBody.show(float(v.now), unit, money) if v.has("now") else str(v.get("text", ""))
	box.add_child(Kit.row([Kit.wide(CardBody.link(Poster.capital(str(c.name)), str(c.topic), "", 16)), Kit.number(now, Look.TEXT, 22, str(c.topic))], 12))
	if v.has("now") and v.get("year_ago") != null:
		box.add_child(Cards.skip(Kit.dim(Kit.t("ask.year_ago", {"value": CardBody.show(float(v.year_ago), unit, money)}), 13)))
	if c.changes is Array:
		var list: Array = c.changes.filter(func(y: Dictionary) -> bool: return absf(float(y.value)) >= 0.0005)
		var reach := Pull.most(list.map(func(y: Dictionary) -> float: return float(y.value)))
		for x in list:
			var why := Poster.capital(str(x.text)) + (" (%s)" % str(x.cause) if x.cause != null else "")
			var bar := Pull.of(float(x.value), reach, int(signf(float(c.good))))
			bar.custom_minimum_size.x = 120
			bar.size_flags_horizontal = Control.SIZE_FILL
			box.add_child(Cards.skip(Kit.row([Kit.wide(Kit.para(why, 14, Look.TEXT_DIM)), bar, Kit.fixed(Kit.number(Kit.signed(float(x.value), not x.get("points", false)), Look.TEXT, 14), 52)], 10)))
	return box

static func _forecast(box: AskBox, f: Dictionary) -> void:
	var out: VBoxContainer = box._out
	out.add_child(Kit.heading(Kit.t("ask.forecast", {"n": int(f.months)})))
	for x in f.described:
		out.add_child(DraftPage.change(str(x)))
	if f.get("problem") != null:
		out.add_child(DraftPage.refused(Kit.t("ask.forecast.failed", {"why": I18n.error(str(f.problem))})))
		return
	if f.get("offer") != null:
		box._offer(f)
		return
	var who: Variant = f.get("adviser")
	if f.figures.is_empty():
		out.add_child(Kit.para(Kit.t("ask.forecast.none"), 15))
	for x in f.figures:
		out.add_child(_guess(x, who != null))
	out.add_child(Cards.skip(Kit.dim(Kit.t("ask.forecast.about") if who == null else Kit.t("ask.forecast.by", {"name": who.name, "office": who.office, "copies": int(f.copies)}), 13)))

static func _guess(x: Dictionary, wide: bool) -> Control:
	var unit := str(x.unit)
	var money: Dictionary = x.money if x.money is Dictionary else {}
	var d := float(x.with) - float(x.without)
	var low := float(x.change[0]) if wide else d
	var high := float(x.change[1]) if wide else d
	var show := func(v: float, signed := false) -> String: return CardBody.show(v, unit, money, signed)
	var span := func(v: Array, signed := false) -> String: return Kit.t("ask.forecast.range", {"low": show.call(float(v[0]), signed), "high": show.call(float(v[1]), signed)}) if show.call(float(v[0]), signed) != show.call(float(v[1]), signed) else show.call(float(v[0]), signed)
	var c := Kit.col(3)
	c.add_child(Kit.row([Kit.wide(CardBody.link(Poster.capital(str(x.name)), str(x.topic), "", 16)), Cards.skip(Kit.number(span.call([low, high], true), Look.TEXT, 17))], 12))
	c.add_child(Cards.skip(Span.of(low, high, d, float(x.good))))
	c.add_child(Cards.skip(Kit.dim(Kit.t("ask.forecast.with", {"with": span.call(x.with_range) if wide else show.call(float(x.with)), "without": span.call(x.without_range) if wide else show.call(float(x.without))}), 13)))
	if low < 0.0 and high > 0.0:
		c.add_child(Kit.dim(Kit.t("ask.forecast.unsure"), 13))
	return c

static func speech(out: VBoxContainer, r: Dictionary) -> void:
	out.add_theme_constant_override("separation", 12)
	out.add_child(Kit.line())
	if str(r.by) == "rules":
		out.add_child(Cards.skip(Kit.dim(Kit.t("speech.rules") if r.note == null else Kit.t("speech.failed", {"why": I18n.error(str(r.note))}), 13)))
	out.add_child(Kit.heading(Kit.t("speech.promises")))
	if r.promises.is_empty() and r.refused.is_empty():
		out.add_child(Kit.para(Kit.t("speech.no_promises"), 15))
	for p in r.promises:
		out.add_child(_said("hand", Book.ink("state"), str(p.quote), " ".join(p.described)))
	for p in r.refused:
		out.add_child(_said("close", Look.fill(Look.RED), str(p.summary), I18n.error(str(p.why))))
	if not r.positions.is_empty():
		out.add_child(Kit.heading(Kit.t("speech.positions")))
		for p in r.positions:
			out.add_child(_said("speech", Look.TEXT, str(p.quote), str(p.name)))
	out.add_child(Kit.para(Kit.t("speech.follows"), 14, Look.TEXT_DIM))
	out.add_child(Kit.line())

static func _said(sign: String, ink: Color, quote: String, meaning: String) -> Control:
	var c := Kit.col(2)
	c.add_child(Kit.para(Poster.capital(meaning), 17, Look.TEXT, Look.ui_medium))
	c.add_child(Kit.para(("„%s”" if I18n.lang == "pl" else "“%s”") % quote, 14, Look.TEXT_DIM))
	var s := Sign.of(sign, 24, ink)
	s.custom_minimum_size.x = 32
	s.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return Cards.skip(Kit.row([s, Kit.wide(c)], 10))

static func ties(p: PanelBase) -> void:
	var n: Variant = await p.get_data("people.network", {"entity": p.args.person, "depth": 2, "limit": 34})
	if n == null:
		return
	await Posts.learn()
	var by := {}
	for x in n.nodes:
		by[str(x.id)] = x
	var root := str(n.root)
	var own: Array = n.edges.filter(func(e: Dictionary) -> bool: return root in [str(e.from), str(e.to)])
	own = _once(own, root)
	p.add(Cards.skip(Poster.lead(str(own.size()), I18n.count("shell.ties.lead", own.size(), {"name": str(by[root].name)}))))
	p.add(Poster.note(Kit.t("shell.ties.bar")))
	if root.begins_with("person:"):
		p.add(Poster.actions([Cards.skip(Kit.button(Kit.t("tab.card"), func() -> void: Game.open_panel.emit("people", {"tab": "card", "person": root})))]))
	for hostile: bool in [false, true]:
		var list: Array = own.filter(func(e: Dictionary) -> bool: return (float(e.strength) < 0.0) == hostile)
		if list.is_empty():
			continue
		p.section(Kit.t("shell.ties.against" if hostile else "shell.ties.close"))
		for e in list:
			p.add(_tie(e, root, by, n.edges))

static func _other(e: Dictionary, id: String) -> String:
	return str(e.to) if str(e.from) == id else str(e.from)

static func _once(edges: Array, id: String) -> Array:
	var list := edges.duplicate()
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(float(a.strength)) > absf(float(b.strength)))
	var seen := {}
	return list.filter(func(e: Dictionary) -> bool:
		var key := "%s %s" % [_other(e, id), e.kind]
		var fresh := not seen.has(key)
		seen[key] = true
		return fresh)

static func _tie(e: Dictionary, root: String, by: Dictionary, edges: Array) -> Control:
	var id := _other(e, root)
	var words := Kit.col(1)
	words.add_child(Kit.entity(id, str(by[id].name), 16))
	words.add_child(Kit.row([Kit.text(Poster.capital(str(e.text)), 14, Look.TEXT_DIM)] + ([Sign.of("mask", 15, Look.HOT), Kit.text(Kit.t("shell.ties.secret"), 13, Look.HOT)] if e.secret else []), 7))
	var far := _once(edges.filter(func(x: Dictionary) -> bool: return id in [str(x.from), str(x.to)] and not root in [str(x.from), str(x.to)]), id)
	if not far.is_empty():
		var f := Kit.flow([], 12)
		for x in far.slice(0, 6):
			var to := _other(x, id)
			f.add_child(Kit.row([Sign.of("minus" if float(x.strength) < 0.0 else "plus", 9, Look.fill(Look.RED) if float(x.strength) < 0.0 else Look.TEXT_DIM), Kit.entity(to, str(by[to].name), 13), Kit.text(str(x.text), 12, Look.TEXT_DIM)], 5))
		words.add_child(f)
	var who := {"id": id, "ref": id, "name": by[id].name}
	var face: Control = Posts.token(who, 44) if id.begins_with("person:") and Posts.known(who) else Sign.of("man" if id.begins_with("person:") else "state", 32, Look.TEXT_DIM)
	face.custom_minimum_size.x = 44
	face.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var force := Cards.skip(ScaleBar.of([[absf(float(e.strength)), Look.fill(Look.RED) if float(e.strength) < 0.0 else Look.TEXT]], 1.0, [], 12.0))
	force.custom_minimum_size.x = 96
	force.size_flags_horizontal = Control.SIZE_FILL
	force.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return Kit.row([face, Kit.wide(words), force], 12)
