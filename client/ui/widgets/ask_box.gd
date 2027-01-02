class_name AskBox
extends VBoxContainer

static var _last := {}
var _out := VBoxContainer.new()
var _input := LineEdit.new()

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	if int(_last.get("country", Game.me())) != Game.me():
		_last = {}
	add_child(Kit.para(Kit.t("ask.about"), 17, Look.TEXT, Look.ui_medium))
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
	if Asking.why.running or Asking.why.kept.has("reply"):
		_input.text = Asking.why.said
		_follow()
	elif not _last.is_empty() and int(_last.get("date", -1)) == Game.date():
		_show(_last)

func _ask() -> void:
	var s := _input.text.strip_edges()
	if s == "" or Asking.why.running:
		return
	Asking.why.hold("why.ask", {"question": s}, s)
	_follow()

func _follow() -> void:
	var r := await Asking.why.show_in(_out)
	if r.is_empty():
		return
	Asking.why.kept = {"seen": true}
	if not r.ok:
		_out.add_child(Kit.para(str(r.error), 15, Look.AMBER))
		return
	_last = r.result
	_last["date"] = Game.date()
	_last["country"] = Game.me()
	_show(_last)

func _show(r: Dictionary) -> void:
	CounselPage.answer(self, r)

func _offer(f: Dictionary) -> void:
	_out.add_child(Kit.para(Kit.t("ask.forecast.offer", {"name": f.adviser.name, "office": f.adviser.office, "n": int(f.months)}), 15))
	if f.offer.problem != null:
		_out.add_child(Kit.para(I18n.error(str(f.offer.problem)), 14, Look.AMBER))
		return
	_out.add_child(Kit.flow([Cards.skip(Kit.button(Kit.t("ask.forecast.order", {"n": I18n.num(f.offer.capital, 0)}), _order))]))

func _order() -> void:
	var asked := str(_last.question)
	Kit.clear(_out)
	_out.add_child(Kit.dim(Kit.t("ask.forecast.preparing"), 15))
	var r: Dictionary = await Net.ask("why.study", {"question": asked})
	if r.ok and str(_last.get("question", "")) == asked:
		_last["forecast"] = r.result.forecast
		Game.refresh()
	if not is_inside_tree():
		return
	Kit.clear(_out)
	if not r.ok:
		_out.add_child(Kit.para(str(r.error), 15, Look.AMBER))
	_show(_last)

func _card(c: Dictionary) -> Control:
	var box := Kit.col(3)
	var v: Dictionary = c.value if c.value is Dictionary else {}
	var unit := str(c.unit)
	var money: Dictionary = c.money if c.money is Dictionary else {}
	var now := str(v.get("text", ""))
	if v.has("now"):
		now = CardBody.show(float(v.now), unit, money)
	var line := Kit.row([Kit.wide(CardBody.link(str(c.name), str(c.topic))), Kit.number(now, Look.TEXT, 17, str(c.topic))])
	box.add_child(line)
	if v.has("now") and v.get("year_ago") != null:
		box.add_child(Cards.skip(Kit.dim(Kit.t("ask.year_ago", {"value": CardBody.show(float(v.year_ago), unit, money)}), 13)))
	if c.changes is Array:
		for x in c.changes.filter(func(y: Dictionary) -> bool: return absf(float(y.value)) >= 0.0005):
			var why := str(x.text) + (" (%s)" % str(x.cause) if x.cause != null else "")
			box.add_child(Cards.skip(Kit.row([Kit.wide(Kit.para(why, 14, Look.TEXT_DIM)), Kit.number(Kit.signed(float(x.value), not x.get("points", false)), Look.score(signf(float(x.value)) * float(c.good)), 14)])))
	return Kit.card(box)
