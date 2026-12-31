class_name ActionForm
extends VBoxContainer

const PLAIN := ["relations", "gap", "stolen", "votes_yes", "votes_no", "conditions", "members", "their_allies", "monthly_cost", "tranche", "owed", "saved_yearly", "trade_affected", "transit_value", "transit_kt", "fee_revenue", "trade_with_them", "trade_of_others", "guests_from_them", "stamina", "promises"]

signal done(outcome: Dictionary)
signal cancelled
signal composed(step: Dictionary)
var action := ""
var params := {}
var shown_ops: Array = []
var longest := 8
var _def := {}
var _preview: VBoxContainer
var _button: Button
var _timer := Timer.new()
var _serial := 0
var _given := {}
var _by := Callable()

static func create(id: String, preset := {}, ops_text: Array = []) -> ActionForm:
	var f := ActionForm.new()
	f.action = id
	f.params = preset.duplicate(true)
	f.shown_ops = ops_text
	return f

func compose(given: Dictionary, by: Callable) -> void:
	_given = given.duplicate(true)
	_by = by

func suggest(given: Dictionary) -> void:
	_given = given.duplicate(true)

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_def = Game.action_def(action)
	var fixed := params.duplicate()
	var about := Game.action_text(action, true)
	if not about.begins_with("action."):
		add_child(Kit.dim(about, 15))
	for s in shown_ops:
		add_child(Kit.para("• " + str(s)))
	for p in _def.get("params", []):
		if fixed.has(p.id) or p.type == "law":
			continue
		add_child(_field(p))
	params.merge(_given, true)
	_preview = Kit.col(8)
	add_child(Kit.card(_preview))
	_button = Kit.button(Kit.t("ui.do" if _by.is_null() else "scenario.put"), _execute, true)
	_button.disabled = true
	add_child(Kit.row([Cards.skip(_button), Cards.skip(Kit.button(Kit.t("ui.cancel"), func() -> void: cancelled.emit()))]))
	_timer.one_shot = true
	_timer.wait_time = 0.25
	_timer.timeout.connect(_refresh)
	add_child(_timer)
	_refresh()

func set_param(id: String, value: Variant) -> void:
	if value == null or value is String and value == "":
		params.erase(id)
	else:
		params[id] = value
	_timer.start()

func _label(p: Dictionary) -> String:
	var key := "param.%s.%s" % [action, p.id]
	var s: String = I18n.t(key) if I18n.has(key) else I18n.t("param." + p.id)
	return s + ("" if not p.optional else " " + Kit.t("ui.optional"))

func _field(p: Dictionary) -> Control:
	var box := Kit.col(3)
	var id: String = p.id
	if p.type != "bool":
		box.add_child(Kit.text(_label(p), 14, Look.TEXT_DIM))
	match p.type:
		"text":
			var t := TextEdit.new()
			t.custom_minimum_size.y = 74
			t.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
			t.text = str(_given.get(id, ""))
			t.text_changed.connect(func() -> void: set_param(id, t.text))
			box.add_child(t)
		"bool":
			var c := CheckBox.new()
			c.text = _label(p)
			c.button_pressed = _given.get(id) == true
			c.toggled.connect(func(on: bool) -> void: set_param(id, on))
			if not p.optional:
				params[id] = false
			box.add_child(c)
		"choice":
			var o := OptionButton.new()
			var values: Array = p.options
			if p.optional:
				o.add_item("—")
			for v in values:
				o.add_item(Kit.option_text(action, id, v))
			if not p.optional and not values.is_empty():
				params[id] = values[0]
			if values.has(_given.get(id)):
				o.select(values.find(_given[id]) + (1 if p.optional else 0))
			o.item_selected.connect(func(i: int) -> void:
				var k: int = i - (1 if p.optional else 0)
				set_param(id, values[k] if k >= 0 else null))
			box.add_child(o)
		"number":
			box.add_child(_number(p))
		"insiders":
			box.add_child(InsiderPicker.create(self, id))
		"policy":
			box.add_child(_list(p, Game.defs.policies.map(func(x: Dictionary) -> Array: return [x.id, x.name_pl if I18n.lang == "pl" else x.name_en])))
		"good":
			box.add_child(_list(p, Game.defs.goods.map(func(x: Dictionary) -> Array: return [x.id, I18n.pick(x.name)])))
		"industry":
			box.add_child(_list(p, Game.defs.industries.map(func(x: Dictionary) -> Array: return [x.id, I18n.pick(x.name)])))
		"country":
			var pick := EntityPicker.create(["country"], -1)
			pick.start = _named(id)
			pick.picked.connect(func(e: Dictionary) -> void: set_param(id, int(str(e.id).get_slice(":", 1)) if not e.is_empty() else null))
			box.add_child(pick)
		"region":
			var pick := EntityPicker.create(["region"], -1)
			pick.start = _named(id)
			pick.picked.connect(func(e: Dictionary) -> void: set_param(id, int(str(e.id).get_slice(":", 1)) if not e.is_empty() else null))
			box.add_child(pick)
		"entity":
			var pick := EntityPicker.create(p.kinds, -1)
			pick.start = _named(id)
			pick.picked.connect(func(e: Dictionary) -> void: set_param(id, e.get("id")))
			box.add_child(pick)
	return box

func _named(id: String) -> String:
	return GodPlan.target_text(str(_given[id])) if _given.get(id) != null else ""

func _list(p: Dictionary, items: Array) -> OptionButton:
	var o := OptionButton.new()
	items.sort_custom(func(a: Array, b: Array) -> bool: return a[1].naturalnocasecmp_to(b[1]) < 0)
	o.add_item("—")
	for x in items:
		o.add_item(x[1])
		if x[0] == _given.get(p.id):
			o.select(o.item_count - 1)
	o.item_selected.connect(func(i: int) -> void: set_param(p.id, items[i - 1][0] if i > 0 else null))
	return o

func _number(p: Dictionary) -> Control:
	var unit: String = p.unit
	var coin: Dictionary = Game.defs.countries[Game.me()].currency
	var k: float = 100.0 if unit in ["gdp", "share", "level"] else (float(coin.per_usd) if unit == "money" else (float(coin.per_usd) * 1e6 if unit == "private" else 1.0))
	var s := NumberField.new()
	s.min_value = p.min * k
	s.max_value = p.max * k
	var span: float = (p.max - p.min) * k
	var free: bool = unit in ["money", "musd", "private"]
	s.step = 1.0 if unit in ["months", "days", "id"] or unit == "index" and p.max > 25 else (0.01 if span <= 3 else (0.1 if span <= 101 else 1.0))
	s.allow_greater = false
	s.suffix = Kit.t("unit.field." + unit) if I18n.has("unit.field." + unit) else ""
	if unit == "money":
		s.suffix = Kit.t("unit.million") + " " + str(coin.code)
	if unit == "private":
		s.suffix = str(coin.code)
		s.step = 100.0
	s.custom_minimum_size.x = 190
	s.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	if not p.optional:
		s.value = minf(s.max_value, maxf(s.min_value, 100000.0 if unit == "private" else 1.0 if free else span * 0.1 + p.min * k))
		params[p.id] = s.value / k
	if _given.get(p.id) != null:
		s.value = float(_given[p.id]) * k
	s.value_changed.connect(func(v: float) -> void: set_param(p.id, v / k))
	if span > 1e8 and unit != "private":
		return s
	var bar := HSlider.new()
	var top := log(1.0 + s.max_value)
	var to_bar := func(v: float) -> float: return log(1.0 + v) / top if free else v
	bar.min_value = 0.0 if free else s.min_value
	bar.max_value = 1.0 if free else s.max_value
	bar.step = 0.002 if free else s.step
	bar.value = to_bar.call(s.value)
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	bar.value_changed.connect(func(v: float) -> void: s.value = snappedf(exp(v * top) - 1.0, 1000.0 if unit == "private" else 0.1 if v < 0.4 else 1.0) if free else v)
	s.value_changed.connect(func(v: float) -> void: bar.set_value_no_signal(to_bar.call(v)))
	return Kit.row([Kit.wide(bar), s])

func _refresh() -> void:
	_serial += 1
	var now := _serial
	for p in _def.get("params", []):
		if not p.optional and not params.has(p.id):
			_say(Kit.t("ui.fill", {"what": _label(p)}))
			return
	if not _by.is_null():
		var c: Dictionary = await Net.ask("scenario.step", _step())
		if now == _serial and is_inside_tree():
			if c.ok and c.result.error == null and c.result.warnings.is_empty():
				_say(Kit.t("scenario.step.fits"))
				_preview.get_child(0).add_theme_color_override("font_color", Look.GREEN)
			else:
				_say(c.error if not c.ok else I18n.error(str(c.result.error if c.result.error != null else c.result.warnings[0])))
			_button.disabled = not c.ok
		return
	var r: Dictionary = await Net.ask("action.preview", {"action": action, "params": params, "country": Game.me()})
	if now != _serial or not is_inside_tree():
		return
	if r.ok:
		_show(r.result)
	else:
		_say(r.error)

func _say(s: String) -> void:
	Kit.clear(_preview)
	_preview.add_child(Kit.para(s, 15, Look.AMBER))
	_button.disabled = true

func _show(v: Dictionary) -> void:
	Kit.clear(_preview)
	fill_preview(_preview, v, longest)
	_button.disabled = Game.busy or not Game.can_act()

static func costs(c: Dictionary) -> Control:
	var out := Kit.flow([], 18)
	if absf(c.capital) > 0.05 and Game.mode() != "editor":
		out.add_child(Kit.stat(Kit.t("ui.cost.capital"), I18n.num(c.capital, 0)))
	if absf(c.money) > 0.0001:
		out.add_child(Kit.stat(Kit.t("ui.cost.money"), I18n.local(c.money)))
	if absf(c.covert) > 0.05:
		out.add_child(Kit.stat(Kit.t("ui.cost.covert"), I18n.num(c.covert, 0)))
	return out

static func fill_preview(box: VBoxContainer, v: Dictionary, longest := 8) -> void:
	var head := costs(v.cost)
	if v.success != null:
		head.add_child(Kit.stat(Kit.t("ui.success"), I18n.percent(v.success, 0), Look.score(float(v.success) * 2 - 1)))
	if head.get_child_count() == 0:
		head.add_child(Kit.dim(Kit.t("ui.free")))
	box.add_child(head)
	for w in v.warnings:
		box.add_child(Kit.para("! " + str(I18n.t(w)), 15, Look.AMBER))
	var fx: Dictionary = v.effects
	if not fx.is_empty():
		box.add_child(Kit.text(Kit.t("ui.effects"), 14, Look.TEXT_DIM))
		for k in fx:
			if k == "private_cost":
				box.add_child(Kit.row([Kit.para(effect_name(k), 15), Kit.number(("+" if fx[k] > 0 else "") + I18n.local(fx[k]), Look.score(signf(fx[k])))]))
				continue
			box.add_child(Kit.row([Kit.para(effect_name(k), 15), Kit.number(Kit.signed(fx[k]) + "%" if absf(fx[k]) < 5 and k not in PLAIN else Kit.signed(fx[k], false), Look.score(signf(fx[k])))]))
	for side in ["winners", "losers"]:
		var list: Array = v[side]
		if list.is_empty():
			continue
		box.add_child(Kit.text(Kit.t("ui." + side), 14, Look.TEXT_DIM))
		for x in list.slice(0, longest):
			var line := Kit.row([Kit.entity(x[0], "…", 15), Kit.para(I18n.t(x[2]) if str(x[2]) != "" else "", 14, Look.TEXT_DIM), Kit.signed_bar(x[1], 80)])
			Panels.name_later(line.get_child(0), x[0])
			box.add_child(line)
	if not v.required.is_empty():
		box.add_child(Kit.text(Kit.t("ui.required"), 14, Look.TEXT_DIM))
		var f := Kit.flow()
		for p in v.required:
			var e := "person:%d" % int(p)
			var b := Kit.entity(e, "…", 15)
			Panels.name_later(b, e)
			f.add_child(b)
		box.add_child(f)

static func effect_name(k: String) -> String:
	for key in ["effect." + k, "metric." + k, "why." + k, k]:
		if I18n.has(key):
			return I18n.t(key)
	return k

func _step() -> Dictionary:
	var s := {"do": action, "with": params}
	if _by.call() != null:
		s.by = _by.call()
	return {"step": s, "country": Game.me(), "lead": Draft.now.country}

func _execute() -> void:
	if not _by.is_null():
		var c: Dictionary = await Net.ask("scenario.step", _step())
		if c.ok:
			composed.emit(c.result.step)
		else:
			_say(c.error)
		return
	_button.disabled = true
	var r: Dictionary = await Game.act(action, params)
	if r.ok:
		done.emit(r.result)
	elif is_inside_tree():
		_button.disabled = false
