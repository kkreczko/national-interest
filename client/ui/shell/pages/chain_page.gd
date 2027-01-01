class_name ChainPage
extends RefCounted

static var _figure := "inflation"
static var _side := ""
static var _months := 12
static var _depth := 3
static var _subject := ""

static func ink() -> Color:
	return Book.ink("record")

static func fill(p: PanelBase) -> void:
	if p.args.get("figure") is String:
		_figure = p.args.figure
		_subject = str(p.args.get("subject", ""))
		_side = str(p.args.get("side", ""))
		_months = maxi(int(p.args.get("months", _months)), 12)
	for k: String in ["figure", "subject", "side", "months"]:
		p.args.erase(k)
	var top := Kit.flow([Reason.picker(p, _figure.get_slice(":", 0) if not _figure.begins_with("party:") else _figure, func(k: String) -> void:
		_figure = k
		_side = ""
		_subject = ""), Reason.terms(p, [12, 24], _months, func(n: int) -> void: _months = n), Switch.of(range(2, 6).map(func(n: int) -> Dictionary: return {"id": str(n), "name": Kit.t("why.links", {"n": n})}), str(_depth), func(to: String) -> void:
			_depth = int(to)
			p.reload(), 84.0)], 12)
	p.add(top)
	var q := {"figure": _figure, "months": _months, "side": _side, "depth": _depth, "lang": I18n.lang}
	if _subject != "" and not _subject.begins_with("party:"):
		q.subject = _subject
	var d: Variant = await p.get_data("explain.chain", q)
	if d == null:
		return
	if d.sides.size() > 1:
		top.add_child(Reason.sides(p, d, func(to: String) -> void: _side = to))
	p.section(Kit.t("why.chain.of", {"name": Poster.capital(str(d.name))}), str(d.topic) if d.get("topic") != null else "")
	p.add(Poster.note(Kit.t("why.chain.about")))
	var rooms := {}
	for r: Dictionary in d.rows:
		var trail := str(r.trail) if r.kind != "cause" else str(d.rows[int(r.parent)].trail)
		r.of = trail
		if r.value != null:
			rooms[trail] = maxf(rooms.get(trail, 0.0), absf(float(r.value)))
	var say := func(r: Dictionary) -> Callable: return Reason.step({"unit": r.unit, "money": d.get("money", {})}, rooms.get(r.of, 1.0))
	var chart := Chain.of(d, say, func(r: Dictionary) -> void: Game.open_panel.emit("chronicle", {"tab": "why", "figure": str(r.next) if r.get("next") != null else str(r.trail), "subject": _subject, "months": 12}))
	chart.set_meta("called", Kit.t("why.chain.of", {"name": Poster.capital(str(d.name))}))
	var top_row: Dictionary = d.rows[0]
	p.add(WhyPage._drawn(chart, {"topic": d.get("topic"), "subject": d.subject, "name": d.name, "unit": top_row.unit, "money": d.get("money", {}), "since": d.since, "from": top_row.from, "to": top_row.to}))
