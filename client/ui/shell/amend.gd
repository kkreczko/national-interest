class_name Amend
extends VBoxContainer

var _what := {}
var _done: Callable
var _to := 0.0
var _shown := Kit.col(8)
var _approve: Button
var _serial := 0

static func of(what: Dictionary, done: Callable) -> Amend:
	var a := Amend.new()
	a._what = what
	a._done = done
	return a

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 12)
	if _what.figure != null:
		_figure(_what.figure)
	var leave := Kit.button(Kit.t("council.leave"), func() -> void: await Game.act("cabinet.field", {"field": _what.field, "rein": "run"}))
	leave.disabled = not Game.can_act() or Game.busy
	Cards.attach(leave, "action.cabinet.field", "", {"field": _what.field, "rein": "run"})
	add_child(Kit.flow([leave]))

func _name(f: Dictionary) -> String:
	if f.name != null:
		return str(f.name)
	var key := "param.%s.%s" % [_what.action, f.param]
	return I18n.t(key) if I18n.has(key) else I18n.t("param." + str(f.param))

func _figure(f: Dictionary) -> void:
	var unit := str(f.unit)
	var coin: Dictionary = Game.defs.countries[Game.me()].currency
	var k := 100.0 if unit in ["gdp", "share", "level", "rate", "percent", "wage"] else float(coin.per_usd) if unit == "money" else 1.0
	var span := (float(f.max) - float(f.min)) * k
	var s := NumberField.new()
	s.min_value = float(f.min) * k
	s.max_value = float(f.max) * k
	s.step = 1.0 if unit in ["months", "days"] else 0.01 if span <= 101.0 else 0.1 if span <= 1000.0 else 1.0
	s.suffix = Kit.t("unit.million") + " " + str(coin.code) if unit == "money" else Kit.t("unit.field." + unit) if I18n.has("unit.field." + unit) else "%" if k == 100.0 else ""
	s.custom_minimum_size.x = 190
	s.value = float(f.value) * k
	s.editable = Game.can_act() and not Game.busy
	_to = float(f.value)
	var asked := s.value
	_approve = Kit.button(Kit.t("council.approve"), func() -> void:
		var out: Dictionary = await Game.act("cabinet.answer", _order())
		if out.ok:
			_done.call(), true)
	_approve.disabled = true
	s.value_changed.connect(func(v: float) -> void:
		_to = v / k
		_approve.disabled = true
		if not is_equal_approx(v, asked):
			_look()
		else:
			_serial += 1
			Kit.clear(_shown))
	add_child(Kit.heading(Kit.t("council.change")))
	var items: Array = [Kit.para(Poster.capital(_name(f)), 15), s, _approve]
	if f.now != null:
		items.insert(1, Kit.dim(Kit.t("council.now", {"n": I18n.num(float(f.now) * k, 2) + ("%" if k == 100.0 else "")}), 15))
	items[0].custom_minimum_size.x = SIDE
	add_child(Kit.flow(items, 16))
	add_child(_shown)

const SIDE := 260.0

func _order() -> Dictionary:
	return {"matter": int(_what.matter), "accept": true, "figure": _to}

func _look() -> void:
	_serial += 1
	var now := _serial
	await get_tree().create_timer(0.35).timeout
	if now != _serial or not is_inside_tree():
		return
	var r: Dictionary = await Net.ask("action.preview", {"action": "cabinet.answer", "params": _order(), "country": Game.me()})
	if now != _serial or not is_inside_tree():
		return
	Kit.clear(_shown)
	_approve.disabled = not r.ok or not Game.can_act() or Game.busy
	if not r.ok:
		_shown.add_child(Kit.para(str(r.error), 15, Look.RED))
		return
	ActionForm.fill_preview(_shown, r.result)
	_shown.add_child(Expect.of({"action": _what.action, "params": _changed()}, true))

func _changed() -> Dictionary:
	var p: Dictionary = _what.params.duplicate(true)
	if str(_what.figure.param) != "ops":
		p[_what.figure.param] = _to
		return p
	for o: Dictionary in p.ops:
		if o.get("policy") == _what.figure.policy:
			o.value = _to
			break
	return p
