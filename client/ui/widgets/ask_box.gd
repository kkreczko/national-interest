class_name AskBox
extends VBoxContainer

static var _last := {}
var _out := VBoxContainer.new()
var _input := LineEdit.new()

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	add_child(Kit.dim(Kit.t("ask.about"), 15))
	_input.placeholder_text = Kit.t("ask.placeholder")
	_input.max_length = 600
	_input.text = str(_last.get("question", ""))
	_input.text_submitted.connect(func(_s: String) -> void: _ask())
	add_child(Kit.row([Kit.wide(_input), Cards.skip(Kit.button(Kit.t("ask.go"), _ask, true))]))
	add_child(Kit.flow(["prices", "approval", "debt"].map(func(k: String) -> Control: return Cards.skip(Kit.button(Kit.t("ask.example." + k), func() -> void:
		_input.text = Kit.t("ask.example." + k)
		_ask()))), 6))
	_out.add_theme_constant_override("separation", 10)
	add_child(_out)
	if not _last.is_empty() and int(_last.get("date", -1)) == Game.date():
		_show(_last)

func _ask() -> void:
	var s := _input.text.strip_edges()
	if s == "":
		return
	Kit.clear(_out)
	_out.add_child(Kit.dim(Kit.t("ask.thinking"), 15))
	var r: Dictionary = await Net.ask("why.ask", {"question": s})
	if not is_inside_tree():
		return
	Kit.clear(_out)
	if not r.ok:
		_out.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	_last = r.result
	_last["date"] = Game.date()
	_show(_last)

func _show(r: Dictionary) -> void:
	var names := {}
	for c in r.cards:
		names[c.topic] = c.name
	if r.get("forecast") != null:
		for x in r.forecast.figures:
			names[x.topic] = x.name
	if r.get("note") != null:
		_out.add_child(Kit.dim(Kit.t("ask.note", {"why": I18n.error(str(r.note))}), 14))
	if r.cards.is_empty() and r.get("forecast") == null:
		_out.add_child(Kit.para(Kit.t("ask.unknown"), 16))
		return
	for p in r.parts:
		var c := Kit.col(4)
		c.add_child(Kit.para(str(p.text), 16, Look.TEXT, Look.serif))
		c.add_child(Kit.flow(p.topics.map(func(t: String) -> Control: return CardBody.link(str(names.get(t, t)), t, "", 13)), 10))
		_out.add_child(Kit.card(c))
	if str(r.get("missing", "")).strip_edges() != "":
		_out.add_child(Kit.para(str(r.missing), 15, Look.AMBER))
	if r.get("forecast") != null:
		_forecast(r.forecast)
	_out.add_child(Kit.heading(Kit.t("ask.cards")))
	for c in r.cards:
		_out.add_child(_card(c))

func _forecast(f: Dictionary) -> void:
	_out.add_child(Kit.heading(Kit.t("ask.forecast", {"n": int(f.months)})))
	_out.add_child(Kit.para(" ".join(f.described), 15))
	if f.get("problem") != null:
		_out.add_child(Kit.para(Kit.t("ask.forecast.failed", {"why": I18n.error(str(f.problem))}), 15, Look.AMBER))
		return
	_out.add_child(Kit.dim(Kit.t("ask.forecast.about") if not f.figures.is_empty() else Kit.t("ask.forecast.none"), 14))
	for x in f.figures:
		var unit := str(x.unit)
		var money: Dictionary = x.money if x.money is Dictionary else {}
		var d := float(x.with) - float(x.without)
		var box := Kit.col(2)
		box.add_child(Kit.row([Kit.wide(CardBody.link(str(x.name), str(x.topic))), Kit.number(CardBody.show(d, unit, money, true), Look.score(signf(d) * float(x.good)), 16)]))
		box.add_child(Kit.dim(Kit.t("ask.forecast.with", {"with": CardBody.show(float(x.with), unit, money), "without": CardBody.show(float(x.without), unit, money)}), 13))
		_out.add_child(Kit.card(box))

func _card(c: Dictionary) -> Control:
	var box := Kit.col(3)
	var v: Dictionary = c.value if c.value is Dictionary else {}
	var unit := str(c.unit)
	var money: Dictionary = c.money if c.money is Dictionary else {}
	var now := str(v.get("text", ""))
	if v.has("now"):
		now = CardBody.show(float(v.now), unit, money)
	var line := Kit.row([Kit.wide(CardBody.link(str(c.name), str(c.topic))), Kit.number(now, Look.TEXT, 17)])
	box.add_child(line)
	if v.has("now") and v.get("year_ago") != null:
		box.add_child(Kit.dim(Kit.t("ask.year_ago", {"value": CardBody.show(float(v.year_ago), unit, money)}), 13))
	if c.changes is Array:
		for x in c.changes:
			var why := str(x.text) + (" (%s)" % str(x.cause) if x.cause != null else "")
			box.add_child(Kit.row([Kit.wide(Kit.para(why, 14, Look.TEXT_DIM)), Kit.number(CardBody.show(float(x.value), unit, money, true), Look.score(signf(float(x.value)) * float(c.good)), 14)]))
	return Kit.card(box)
