class_name WhyPage
extends RefCounted

const MOST := 10
const TALL := 300.0
static var _figure := "inflation"
static var _side := ""
static var _months := 12
static var _path := ""
static var _subject := ""

static func ink() -> Color:
	return Book.ink("record")

static func take(p: PanelBase) -> void:
	if p.args.get("figure") is String:
		_figure = p.args.figure
		_subject = str(p.args.get("subject", ""))
		_side = str(p.args.get("side", ""))
		_path = str(p.args.get("path", ""))
		_months = int(p.args.get("months", _months))
	for k: String in ["figure", "subject", "side", "path", "months"]:
		p.args.erase(k)

static func asked() -> Dictionary:
	var q := {"figure": _figure, "months": _months, "side": _side, "lang": I18n.lang, "path": Array(_path.split("|", false))}
	if _subject != "" and not _subject.begins_with("party:"):
		q.subject = _subject
	return q

static func _go(p: PanelBase, figure: String, path: String, side := "") -> void:
	_figure = figure
	_path = path
	_side = side
	p.reload()

static func door(p: PanelBase, d: Dictionary, next: String) -> Callable:
	var path := str(d.trail) if _path == "" else _path + "|" + str(d.trail)
	if p.has_meta("view"):
		var to := {"tab": "why", "figure": next, "path": path, "subject": _subject, "months": _months}
		return func() -> void: Game.open_panel.emit("chronicle", to)
	return func() -> void: _go(p, next, path)

static func fill(p: PanelBase) -> void:
	take(p)
	var top := Kit.flow([Reason.picker(p, _figure if _path == "" else _path.get_slice("|", 0).get_slice(":", 0), func(k: String) -> void:
		_figure = k
		_path = ""
		_subject = ""
		_side = ""), Reason.terms(p, [1, 12], _months, func(n: int) -> void: _months = n)], 12)
	p.add(top)
	var d: Variant = await p.get_data("explain.why", asked())
	if d == null:
		return
	if d.sides.size() > 1:
		top.add_child(Reason.sides(p, d, func(to: String) -> void:
			_side = to
			_figure = _figure.get_slice(":", 0) if not _figure.begins_with("party:") else _figure))
	top.add_child(Cards.skip(Kit.button(Kit.t("why.chain"), func() -> void: Game.open_panel.emit("chronicle", {"tab": "chain", "figure": _figure, "subject": _subject, "side": _side, "months": _months}))))
	if not d.path.is_empty():
		p.add(_trace(p, d))
	_show(p, d)

static func _trace(p: PanelBase, d: Dictionary) -> Control:
	var out := Kit.flow([], 8)
	for i in d.path.size():
		var x: Dictionary = d.path[i]
		out.add_child(Cards.skip(Kit.link(Poster.capital(str(x.name)), func() -> void: _go(p, str(x.figure), "|".join(_path.split("|", false).slice(0, i))), 15)))
		out.add_child(Poster.hold(Sign.of("onward", 11.0, Look.TEXT_DIM), 12))
	out.add_child(Cards.skip(Kit.text(Poster.capital(str(d.name)), 15, Look.TEXT, Look.ui_bold)))
	return out

static func _show(p: PanelBase, d: Dictionary) -> void:
	var room := Reason.moved(d)
	var whole := Reason.whole(d, room)
	var step := Reason.step(d, room)
	var change := float(d.to) - float(d.from)
	var name := Poster.capital(str(d.name))
	var topic := str(d.topic) if d.get("topic") != null else ""
	var last := int(d.since) + int(d.months) - 1
	p.section(name)
	var words := Kit.t("why.lead.month" if int(d.months) == 1 else "why.lead", {"n": int(d.months), "from": whole.call(float(d.from)), "to": whole.call(float(d.to))})
	p.add(Cards.about(Poster.lead(Reason.signed(step, change) + (" " + Kit.t("cards.points") if Reason.shares(str(d.unit)) and str(d.unit) != "index100" else ""), words, signi(int(signf(change))), int(d.good), topic), str(d.subject)))
	var good := int(d.good)
	var steps: Array = [{"name": I18n.date(int(d.since) - 1), "value": float(d.from), "whole": true, "tone": Look.TEXT_DIM}]
	var main: Array = d.parts.filter(func(x: Dictionary) -> bool: return not x.rest)
	var shown := main.slice(0, MOST if main.size() <= MOST else MOST - 1)
	for x: Dictionary in shown:
		var s := {"name": Poster.capital(str(x.name)), "value": float(x.value), "good": good}
		if x.get("next") != null:
			s.opens = door(p, d, str(x.next))
		steps.append(s)
	var small: float = main.slice(shown.size()).reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)
	if main.size() > shown.size():
		steps.append({"name": Kit.t("cards.others"), "value": small, "good": good})
	var left := ""
	for x: Dictionary in d.parts:
		if x.rest and str(step.call(absf(float(x.value)))) != str(step.call(0.0)):
			steps.append({"name": Poster.capital(str(x.name)), "value": float(x.value), "good": 0})
		elif x.rest:
			left = Kit.t("why.note.rest", {"n": step.call(0.0)})
	steps.append({"name": I18n.date(last), "value": float(d.to), "whole": true})
	var chart := Fall.of(steps, func(v: float) -> String: return whole.call(v), TALL).leads(func(x: Dictionary) -> void: x.opens.call())
	chart.say_step = func(v: float) -> String: return step.call(v)
	chart.set_meta("called", Kit.t("why.called", {"name": name, "n": int(d.months)}))
	p.add(_drawn(Export.coin(chart, d.get("money", {}) if str(d.unit) == "money" else {}), d))
	p.add(Poster.note(" ".join([Kit.t("why.note.points") if Reason.shares(str(d.unit)) and str(d.unit) != "index100" else Kit.t("why.note.index") if str(d.unit) == "index100" else "", Kit.t("why.note.open") if steps.any(func(x: Dictionary) -> bool: return x.has("opens")) else "", left]).strip_edges()))
	_causes(p, d, step)
	_touches(p, d)
	_course(p, d, whole)

static func _causes(p: PanelBase, d: Dictionary, step: Callable) -> void:
	p.section(Kit.t("why.behind"))
	var room := Reason.moved(d)
	var any := false
	for x: Dictionary in d.parts:
		if x.roots.is_empty() and x.get("next") == null or absf(float(x.value)) < room * 0.002:
			continue
		any = true
		var words := Kit.col(3)
		var name := Kit.para(Poster.capital(str(x.name)), 16, Look.TEXT, Look.ui_medium)
		words.add_child(Cards.about(Cards.attach(name, str(x.topic)), str(d.subject)) if x.get("topic") != null else _step(name, d, x))
		for r: Dictionary in x.roots:
			words.add_child(cause(r, step, d, x))
		var value := Kit.fixed(Kit.number(Reason.signed(step, float(x.value)), Reason.tone(float(x.value), int(d.good)), 18), 78)
		value.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		var row := Kit.row([_step(value, d, x), Kit.wide(words)], 16)
		if x.get("next") != null:
			var b := Kit.button(Kit.t("why.open"), door(p, d, str(x.next)))
			b.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			row.add_child(Cards.skip(b))
		p.add(row)
		p.add(Kit.line())
	if not any:
		p.add(Poster.note(Kit.t("why.behind.none")))

static func _touches(p: PanelBase, d: Dictionary) -> void:
	var t: Dictionary = d.get("touches", {})
	p.section(Kit.t("moved.title", {"n": int(d.months)}))
	if not Moved.any(t):
		p.add(Poster.note(Kit.t("moved.none")))
		return
	p.add(Poster.note(Kit.t("moved.about")))
	for r: Control in Moved.rows(t, str(d.subject)):
		p.add(r)

static func cause(r: Dictionary, step: Callable, d := {}, x := {}) -> Control:
	var words := str(r.text)
	var side := I18n.date(int(r.date))
	if r.get("value") != null and str(step.call(absf(float(r.value)))) != str(step.call(0.0)):
		side += ", " + Reason.signed(step, float(r.value))
	if r.get("by_model", false):
		side += ", " + Kit.t("minds.mark")
	var c := Kit.col(-1)
	c.add_child(Kit.para(Poster.capital(words), 15))
	c.add_child(Kit.text(side, 13, Look.TEXT_DIM))
	var facts: Array = [PageCards.said("date", I18n.date(int(r.date)))]
	if not x.is_empty():
		facts.append(PageCards.said("through", Poster.capital(str(x.name)), str(x.topic) if x.get("topic") != null else ""))
	return PageCards.give(Kit.row([Poster.hold(Poster.top(Sign.of("onward", 11.0, ink())), 16), Kit.wide(c)], 6), "why.cause", "%s.%s" % [r.text, x.get("name", "")], r.get("value"), str(d.get("unit", "")), {"money": d.get("money", {}), "facts": facts}, {"who": Poster.capital(words)})

static func _course(p: PanelBase, d: Dictionary, whole: Callable) -> void:
	if d.course.size() < 3:
		return
	p.section(Kit.t("why.course"))
	var values: Array = [float(d.first)]
	values.append_array(d.course.map(func(x: Array) -> float: return float(x[1])))
	var chart := Lines.of([{"values": values, "tone": ink(), "main": true, "mute": true}], int(d.course[0][0]) - 1, func(v: float) -> String: return whole.call(v), false, 150.0)
	chart.set_meta("called", Poster.capital(str(d.name)))
	p.add(_drawn(Export.coin(chart, d.get("money", {}) if str(d.unit) == "money" else {}), d))

static func _drawn(c: Control, d: Dictionary) -> Control:
	if d.get("topic") != null and str(d.topic) != "":
		return Cards.about(Cards.attach(c, str(d.topic)), str(d.subject))
	return PageCards.give(c, "why.figure", str(d.name), d.to, str(d.unit), {"money": d.get("money", {}), "facts": [{"name": I18n.date(int(d.since) - 1), "value": float(d.from), "unit": str(d.unit)}]}, {"who": Poster.capital(str(d.name))})

static func _step(c: Control, d: Dictionary, x: Dictionary) -> Control:
	var change := float(d.to) - float(d.from)
	var facts: Array = [PageCards.fact("change", change, str(d.unit))]
	var all: float = d.parts.reduce(func(n: float, y: Dictionary) -> float: return n + absf(float(y.value)), 0.0)
	if all > 0.0:
		facts.append(PageCards.fact("part", absf(float(x.value)) / all, "percent"))
	for r: Dictionary in x.roots.slice(0, 3):
		facts.append({"name": I18n.date(int(r.date)), "value": 0.0, "text": Poster.capital(str(r.text))})
	return PageCards.give(c, "why.rest" if x.rest else "why.step", "%s.%s.%d" % [d.name, x.name, int(d.months)], x.value, str(d.unit), {"money": d.get("money", {}), "facts": facts}, {"who": Poster.capital(str(x.name)), "figure": Poster.capital(str(d.name)), "n": int(d.months)})
