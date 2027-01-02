class_name YearbookPage
extends RefCounted

static var _year := 0

static func fill(p: PanelBase) -> void:
	if p.args.has("year"):
		_year = int(p.args.year)
	p.args.erase("year")
	var h: Variant = await p.get_data("world.history", {"metrics": ["growth"]})
	if h == null:
		return
	var list := Yearbook.years(int(h.start))
	if list.is_empty():
		p.add(Poster.note(Kit.t("shell.yearbook.none", {"date": I18n.date((ceili(int(h.start) / 12.0) + 1) * 12)})))
		return
	if not _year in list:
		_year = list[0]
	if list.size() > 1:
		p.add(OfficePage._choice(p, list.map(func(y: int) -> Array: return [y, str(y)]), _year, func(y: int) -> void: _year = y))
	var d := await Yearbook.read(p, _year)
	if d.is_empty():
		return
	if not await p.breathe():
		return
	p.section(Kit.t("shell.yearbook.title", {"year": _year}))
	p.add(Poster.note(Kit.t("shell.yearbook.about", {"n": Published.states().size() - 1})))
	for m: Dictionary in d.moves.slice(0, Yearbook.MOST * 2):
		p.add(_move(m))
	if not d.records.is_empty():
		p.section(Kit.t("shell.yearbook.records"))
		for r: Dictionary in d.records:
			p.add(Cards.skip(Kit.row([Poster.hold(Poster.top(Sign.of("up" if r.up else "down", 18.0, OfficePage.ink())), 28), Kit.wide(Kit.para(Yearbook.record(r, d), 15))], 10)))
	if not d.places.is_empty():
		p.section(Kit.t("shell.yearbook.places"))
		p.add(Poster.note(Kit.t("shell.ranking.about")))
		for m: Dictionary in d.places.slice(0, Yearbook.MOST * 2):
			p.add(_place(m))
	var e: Variant = await p.get_data("world.events", {"since": _year * 12, "min": 60.0, "country": Game.me()})
	if e == null:
		return
	var top := RecordPage._great(e, _year * 12, 12)
	if top.is_empty():
		return
	p.section(Kit.t("shell.yearbook.turning"))
	for x: Dictionary in top.slice(0, Yearbook.EVENTS):
		p.add(Kit.row([Poster.hold(Poster.top(Sign.of(RecordPage.sign_for(str(x.key)), 22.0, OfficePage.ink())), 28), Kit.fixed(Cards.skip(Kit.text(I18n.date(int(x.date)), 14, Look.TEXT_DIM)), 128), Kit.wide(Cards.skip(Kit.para(str(x.title), 15)))], 10))

static func _attach(c: Control, k: String) -> Control:
	return Cards.skip(c) if str(Published.TOPICS.get(k, k)) == "" else Cards.attach(c, Published.TOPICS.get(k, k))

static func _move(m: Dictionary) -> Control:
	var c := Kit.col(2)
	c.add_child(_attach(Kit.row([Kit.wide(Kit.text(Yearbook.title(m.figure), 16, Look.TEXT, Look.ui_bold)), Kit.number(Yearbook.change(m), Look.TEXT, 16)], 14), m.figure))
	var row := Kit.row([Kit.fixed(Pull.of((m.under - m.over) / 2.0 / maxf(m.all, 1.0), 0.5, 0, NAN, OfficePage.ink()), 180), Kit.wide(Kit.para(Poster.capital(Yearbook.told(m)), 14, Look.TEXT_DIM))], 14)
	c.add_child(Cards.skip(row))
	return c

static func _place(m: Dictionary) -> Control:
	return _attach(Kit.row([Poster.hold(Sign.of("up" if m.to < m.from else "down", 14.0, Look.TEXT), 22), Kit.wide(Kit.text(Yearbook.title(m.figure), 15)), Kit.number(Kit.t("shell.yearbook.place", {"from": m.from, "to": m.to, "all": m.all}), Look.TEXT, 16)], 10), m.figure)
