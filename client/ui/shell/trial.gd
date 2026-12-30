class_name Trial
extends VBoxContainer

const PLAIN := 0
const PLACEBO := 1
const MOVED := 2
static var _done := {}
static var _going := {}
var pair: Array = []
var _way := 0
var _state := VBoxContainer.new()
var _run: Button
var _plan := {}

static func of(across: String, up: String) -> Trial:
	var t := Trial.new()
	t.pair = [across, up]
	t.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	t.add_theme_constant_override("separation", 12)
	return t

func _ready() -> void:
	Net.pushed.connect(_pushed)
	for k: Variant in _done.keys() + _going.values():
		if k == _key(1):
			_way = 1
	fill()

func _exit_tree() -> void:
	Net.pushed.disconnect(_pushed)

func _key(way: int) -> String:
	return "%s %s" % ([pair[0], pair[1]] if way == 0 else [pair[1], pair[0]])

func _ends() -> Array:
	return pair if _way == 0 else [pair[1], pair[0]]

func _name(k: String) -> String:
	return Published.title("gdp_real" if k == "gdp_head" else k)

func fill() -> void:
	var ends := _ends()
	var got: Dictionary = await Net.ask("office.trial", {"from": ends[0], "to": ends[1]})
	if not is_inside_tree() or ends != _ends():
		return
	Kit.clear(self)
	if not got.ok:
		add_child(Kit.para(I18n.error(str(got.error)), 15))
		return
	_plan = got.result
	add_child(Poster.note(Kit.t("shell.trial.about", {"worlds": int(_plan.worlds), "years": int(_plan.years)})))
	var way := OptionButton.new()
	for x: Array in [pair, [pair[1], pair[0]]]:
		way.add_item(Kit.t("shell.trial.way", {"a": Published.title(x[0]), "b": Published.title(x[1])}))
	way.select(_way)
	way.item_selected.connect(func(i: int) -> void:
		_way = i
		fill())
	add_child(Kit.flow([Cards.skip(way)]))
	if _plan.levers.is_empty():
		add_child(Kit.para(Kit.t("shell.trial.none", {"a": Published.title(ends[0])}), 15))
		return
	var lever := OptionButton.new()
	for x: Dictionary in _plan.levers:
		lever.add_item(Kit.t("shell.trial.lever", {"name": Poster.capital(str(x.name)), "from": x.from_text, "to": x.to_text}))
	var both := Kit.para(Kit.t("shell.trial.both"), 14, Look.TEXT_DIM)
	both.visible = _plan.levers[0].both
	lever.item_selected.connect(func(i: int) -> void: both.visible = _plan.levers[i].both)
	_run = Kit.button(Kit.t("shell.trial.start"), func() -> void: _begin(str(_plan.levers[lever.selected].policy)), true)
	add_child(Kit.flow([Cards.skip(lever), Cards.skip(_run)], 10))
	add_child(Cards.skip(both))
	_state = Kit.col(10)
	add_child(_state)
	if _done.has(_key(_way)):
		await _result(_done[_key(_way)])
	var s: Dictionary = await Net.ask("lab.status")
	if s.ok and is_inside_tree():
		_progress(s.result)

func _begin(policy: String) -> void:
	var ends := _ends()
	_run.disabled = true
	var r: Dictionary = await Net.ask("office.attempt", {"from": ends[0], "to": ends[1], "policy": policy})
	if not r.ok:
		_run.disabled = false
		Game.notice.emit(r.error, true)
		return
	_going[str(r.result.name)] = _key(_way)

func _pushed(kind: String, data: Variant) -> void:
	if kind != "lab" or not data is Dictionary:
		return
	if data.has("result"):
		for name: String in _going.keys():
			if str(data.result).begins_with(name):
				_done[_going[name]] = str(data.result)
				_going.erase(name)
				if _done.has(_key(_way)):
					await _result(_done[_key(_way)])
	_progress(data)

func _progress(s: Dictionary) -> void:
	var on: bool = s.get("running", false)
	if is_instance_valid(_run):
		_run.disabled = on
	if not on:
		if s.has("error"):
			Kit.clear(_state)
			_state.add_child(Kit.para(I18n.error(str(s.error)), 15))
		elif not s.has("result"):
			for c in _state.get_children():
				if c.has_meta("going"):
					c.queue_free()
		return
	Kit.clear(_state)
	var k := float(s.done) / maxf(float(s.total), 1.0)
	var stop := Kit.button(Kit.t("lab.cancel"), func() -> void: await Net.ask("lab.cancel"))
	var line := Kit.row([Kit.fixed(Kit.text(Kit.t("shell.trial.running", {"percent": I18n.percent(k, 0)}), 15), 300), Kit.wide(ScaleBar.of([[k, Book.ink("record")]], 1.0, [], 14.0)), stop], 12)
	line.set_meta("going", true)
	_state.add_child(Cards.skip(line))

func _result(name: String) -> void:
	var r: Dictionary = await Net.ask("lab.report", {"name": name})
	if not r.ok or not is_inside_tree():
		return
	Kit.clear(_state)
	var d: Dictionary = r.result
	var ends := _ends()
	var moved: Array = []
	for i in 2:
		var row: Dictionary = d.table[_plan.state][_plan.watched["from" if i == 0 else "to"]][MOVED].effect
		moved.append(row.average.real)
	var verdict := "shell.trial.silent" if not moved[0] else "shell.trial.follows" if moved[1] else "shell.trial.apart"
	var names := {"a": _name(ends[0]), "b": _name(ends[1]), "years": int(d.months) / 12}
	_state.add_child(Kit.para(str(d.name), 14, Look.TEXT_DIM))
	_state.add_child(Kit.para(Kit.t(verdict, names), 18, Look.TEXT, Look.ui_bold))
	for i in 2:
		_state.add_child(_line(d, ends[i], _plan.watched["from" if i == 0 else "to"], moved[i]))
	_state.add_child(Poster.note(Kit.t("shell.trial.reading")))
	for c: Node in _state.get_children():
		Cards.skip(c)

func _sum(v: float, points: bool) -> String:
	if points:
		return Kit.t("shell.trial.points", {"n": Kit.signed(v * 100.0, false)})
	return ("+" if v >= 0.0 else "−") + I18n.percent(absf(v), 1)

func _line(d: Dictionary, figure: String, metric: String, clear: bool) -> Control:
	var effect: Dictionary = d.table[_plan.state][metric][MOVED].effect
	var c := Kit.col(3)
	c.add_child(Kit.row([Kit.wide(Kit.text(_name(figure), 16, Look.TEXT, Look.ui_bold)), Kit.number(_sum(float(effect.average.value), effect.points), Look.TEXT if clear else Look.TEXT_DIM, 18)], 14))
	c.add_child(Kit.para(Kit.t("shell.trial.clear" if clear else "shell.trial.unclear", {"noise": _sum(float(effect.average.noise), effect.points).trim_prefix("+")}), 14, Look.TEXT_DIM))
	var curves: Array = d.curves[_plan.state][metric].map(func(x: Dictionary) -> Array: return x.mean)
	var base := float(curves[PLAIN][0])
	var share: bool = effect.points
	var lines: Array = []
	for b: int in [PLACEBO, PLAIN, MOVED]:
		lines.append({"values": curves[b].map(func(v: float) -> float: return v if share else v / base - 1.0), "tone": Look.fill(Look.RED) if b == MOVED else Look.TEXT if b == PLAIN else Look.TEXT_DIM.darkened(0.35), "main": b == MOVED, "name": str(d.plan.branches[b].name), "mute": true})
	var chart := Lines.of(lines, int(d.start), func(v: float) -> String: return I18n.percent(v, 1) if share else ("−" if v < -0.0005 else "+") + I18n.percent(absf(v), 1), false, 150.0)
	chart.set_meta("called", _name(figure))
	c.add_child(chart)
	c.add_child(Kit.flow([_key_of(lines[2]), _key_of(lines[1]), _key_of(lines[0])], 16))
	return c

func _key_of(l: Dictionary) -> Control:
	var r := ColorRect.new()
	r.color = l.tone
	r.custom_minimum_size = Vector2(18, 3)
	r.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Kit.row([r, Kit.text(l.name, 13, Look.TEXT_DIM)], 6)
