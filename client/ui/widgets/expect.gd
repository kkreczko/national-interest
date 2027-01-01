class_name Expect
extends VBoxContainer

static var _done := {}
static var _going := {}
static var _years := 0
var order := {}
var brief := false
var _offer := {}
var _state := Kit.col(8)
var _run: Button

static func of(what: Dictionary, short := false) -> Expect:
	var x := Expect.new()
	x.order = what
	x.brief = short
	return x

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	Net.pushed.connect(_pushed)
	var r: Dictionary = await Net.ask("guide.offer", order.merged({"lang": I18n.lang}))
	if not is_inside_tree():
		return
	if not r.ok:
		visible = not brief
		add_child(Kit.para(I18n.error(str(r.error)), 15, Look.AMBER))
		return
	_offer = r.result
	if not _offer.touches or brief and _offer["yield"] == null:
		visible = false
		return
	add_child(Kit.heading(Kit.t("guide.expect")))
	if _offer["yield"] != null:
		_yield(_offer["yield"])
	else:
		add_child(Cards.skip(Kit.para(Kit.t("guide.expect.unsaid"), 15)))
	if not brief:
		_trial()

func _exit_tree() -> void:
	Net.pushed.disconnect(_pushed)

func _money(v: float) -> String:
	return ("+" if v > 0.0 else "") + I18n.local(v).replace("-", "−")

func _yield(y: Dictionary) -> void:
	var counted: bool = not (y.measured.is_empty() and y.reckoned.is_empty())
	var ends := {"low": _money(float(y.low)), "high": _money(float(y.high)), "months": int(y.months)}
	if y.clear:
		add_child(Cards.skip(Poster.fact(ends.low if ends.low == ends.high else Kit.t("guide.expect.range", ends), Kit.t("guide.expect.year", {"n": int(y.months)}))))
	elif counted:
		add_child(Cards.skip(Kit.para(Kit.t("guide.expect.small", ends), 15)))
	if counted and not brief:
		add_child(Cards.skip(Kit.para(Kit.t("guide.expect.noise_own", {"n": I18n.local(float(y.noise))}), 14, Look.TEXT_DIM)))
	_list("guide.expect.unknown" if counted else "guide.expect.unknown_only", y.unknown, Look.AMBER)
	_list("guide.expect.reckoned", y.reckoned, Look.TEXT_DIM)
	_list("guide.expect.far", y.far, Look.AMBER)
	_list("guide.expect.quiet", y.quiet, Look.TEXT_DIM)
	if not y.measured.is_empty() and not brief:
		add_child(Poster.note(Kit.t("guide.expect.source" if y.own else "guide.expect.source_far", {"year": int(y.year), "months": int(y.months), "n": int(y.states)})))

func _list(key: String, what: Array, color: Color) -> void:
	if not what.is_empty():
		add_child(Cards.skip(Kit.para(Kit.t(key, {"list": "; ".join(PackedStringArray(what))}), 14, color)))

func _key(years: int) -> String:
	return "%s %d %d %s" % [Inbox.tag(""), Game.date(), years, JSON.stringify(order)]

func _trial() -> void:
	var list: Array = _offer.choices
	if not list.any(func(x: Dictionary) -> bool: return int(x.years) == _years):
		_years = int(list[0].years)
	for x: Dictionary in list:
		if _done.has(_key(int(x.years))) or _going.values().has(_key(int(x.years))):
			_years = int(x.years)
	add_child(Cards.skip(Kit.para(Kit.t("guide.expect.trial", {"worlds": int(_offer.worlds)}), 14, Look.TEXT_DIM)))
	var pick := Switch.of(list.map(func(x: Dictionary) -> Dictionary: return {"id": str(int(x.years)), "name": I18n.count("guide.expect.years", int(x.years), {"n": int(x.years)})}), str(_years), func(to: String) -> void:
		_years = int(to)
		_show(), 84.0)
	_run = Kit.button(Kit.t("guide.expect.try"), _begin)
	_run.disabled = not Game.can_act()
	add_child(Cards.skip(Kit.flow([pick, _run], 12)))
	add_child(_state)
	_show()
	var s: Dictionary = await Net.ask("lab.status")
	if s.ok and is_inside_tree() and s.result.get("running", false):
		_progress(s.result)

func _show() -> void:
	Kit.clear(_state)
	if _done.has(_key(_years)):
		_result(_done[_key(_years)])
		return
	for x: Dictionary in _offer.choices:
		if int(x.years) == _years and x.seconds != null:
			_state.add_child(Poster.note(Kit.t("guide.expect.time", {"n": I18n.count("guide.expect.minutes", ceili(float(x.seconds) / 60.0), {"n": ceili(float(x.seconds) / 60.0)})})))

func _begin() -> void:
	_run.disabled = true
	var key := _key(_years)
	var r: Dictionary = await Net.ask("guide.try", order.merged({"years": _years}))
	if not r.ok:
		if is_inside_tree():
			_run.disabled = false
		Game.notice.emit(r.error, true)
		return
	_going[str(r.result.name)] = key

func _pushed(kind: String, data: Variant) -> void:
	if kind != "lab" or not data is Dictionary:
		return
	if data.has("result"):
		for name: String in _going.keys():
			if str(data.result).begins_with(name):
				_done[_going[name]] = str(data.result)
				_going.erase(name)
	if _run:
		_progress(data)

func _progress(s: Dictionary) -> void:
	var on: bool = s.get("running", false)
	_run.disabled = on or not Game.can_act()
	if not on:
		if s.has("error"):
			Kit.clear(_state)
			_state.add_child(Kit.para(I18n.error(str(s.error)), 15))
		else:
			_show()
		return
	Kit.clear(_state)
	var k := float(s.done) / maxf(float(s.total), 1.0)
	var words := Kit.fixed(Kit.text(Kit.t("guide.expect.running", {"percent": I18n.percent(k, 0)}), 15), 210)
	_state.add_child(Cards.skip(Kit.row([words, Kit.wide(ScaleBar.of([[k, Book.ink("record")]], 1.0, [], 14.0)), Kit.button(Kit.t("lab.cancel"), func() -> void: await Net.ask("lab.cancel"))], 12)))

func _say(x: Dictionary, v: float) -> String:
	return (Kit.signed(v) + " " + Kit.t("cards.points")) if x.points else ("+" if v > 0.0 else "−") + I18n.percent(absf(v), 1)

func _result(name: String) -> void:
	var r: Dictionary = await Net.ask("guide.tried", {"name": name})
	if not is_inside_tree() or not _done.has(_key(_years)) or _done[_key(_years)] != name:
		return
	Kit.clear(_state)
	if not r.ok:
		_state.add_child(Kit.para(I18n.error(str(r.error)), 15))
		return
	var d: Dictionary = r.result
	if d.refused != null:
		_state.add_child(Kit.para(I18n.error(str(d.refused)), 15, Look.AMBER))
	var clear: Array = d.rows.filter(func(x: Dictionary) -> bool: return x.real)
	var dim: Array = d.rows.filter(func(x: Dictionary) -> bool: return not x.real)
	_state.add_child(Cards.skip(Kit.para(I18n.count("guide.expect.after", int(d.months) / 12, {"n": int(d.months) / 12}) if not clear.is_empty() else Kit.t("guide.expect.nothing"), 16, Look.TEXT, Look.ui_bold)))
	for x: Dictionary in clear:
		var v := float(x.value)
		var words := Kit.col(-2)
		words.add_child(Kit.para(Poster.capital(str(x.name)), 15))
		words.add_child(Kit.text(Kit.t("guide.expect.noise", {"n": _say(x, absf(float(x.noise))).trim_prefix("+")}), 13, Look.TEXT_DIM))
		_state.add_child(Cards.attach(Kit.row([Kit.wide(words), Kit.number(_say(x, v), Reason.tone(v, int(x.good)) if int(x.good) != 0 else Look.TEXT, 18)], 12), str(x.topic)))
	if not dim.is_empty():
		_state.add_child(Cards.skip(Kit.para(Kit.t("guide.expect.unclear", {"list": ", ".join(dim.map(func(x: Dictionary) -> String: return str(x.name)))}), 14, Look.TEXT_DIM)))
