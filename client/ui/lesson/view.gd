extends Control

signal closed

const TOP := 78.0
const LEFT := 520.0
const INKS := {"nothing": Color("5d5b4c"), "mine": Color("284f6b"), "others": [Color("a8701a"), Color("3f6b36"), Color("6b4f86")], "record": [Color("96281b"), Color("b0603a"), Color("6e2a4a")]}

var _now := {}
var _result := {}
var _title := Kit.text("", 23, Look.IVORY, Look.caps_bold)
var _place := Kit.text("", 16, Look.BRASS, Look.caps)
var _date := Kit.text("", 25, Look.IVORY, Look.condensed_bold)
var _text := Kit.col(12)
var _sheet := Kit.col(14)
var _wait := Kit.col(6)
var _picked := ""

func _ready() -> void:
	add_to_group("lesson")
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	var desk := ColorRect.new()
	desk.color = Look.DESK_DEEP
	desk.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(desk)
	_build_side()
	_build_sheet()
	_build_top()
	get_viewport().disable_3d = true
	for m in get_tree().get_nodes_in_group("map"):
		m.process_mode = Node.PROCESS_MODE_DISABLED
	Net.pushed.connect(_on_push)
	Game.refreshed.connect(_stamp)

func _exit_tree() -> void:
	get_viewport().disable_3d = false
	for m in get_tree().get_nodes_in_group("map"):
		m.process_mode = Node.PROCESS_MODE_INHERIT
	Net.pushed.disconnect(_on_push)
	Game.refreshed.disconnect(_stamp)

func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventKey:
		get_viewport().set_input_as_handled()

func pick(id: String) -> bool:
	for c in _now.task.choices:
		if c.id == id and c.closed == null:
			_take(c)
			return true
	return false

func waits() -> bool:
	return _result.is_empty()

func _take(c: Dictionary) -> void:
	_picked = c.id
	if c.action == null:
		_play(str(c.id))
	else:
		_draw_text()

func _build_top() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	p.custom_minimum_size.y = TOP
	var s := StyleBoxTexture.new()
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.texture_margin_bottom = 8
	s.content_margin_left = 18
	s.content_margin_right = 14
	s.content_margin_bottom = 7
	p.add_theme_stylebox_override("panel", Look.over(s, "band"))
	var names := Kit.col(-2)
	names.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	for l: Label in [_title, _place]:
		l.clip_text = true
		l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		names.add_child(l)
	_date.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var back := Kit.button(Kit.t("lesson.leave"), _leave)
	Look.dress(back, "night")
	back.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	p.add_child(Kit.row([names, _date, back], 22))
	add_child(p)

func _build_side() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	p.offset_top = TOP
	p.offset_right = LEFT
	var s := StyleBoxTexture.new()
	s.texture_margin_right = 10
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.content_margin_left = 24
	s.content_margin_right = 18
	s.content_margin_top = 20
	s.content_margin_bottom = 14
	p.add_theme_stylebox_override("panel", Look.over(s, "drawer"))
	p.add_child(Kit.scroll(_text))
	add_child(p)

func _build_sheet() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	p.offset_top = TOP + 8
	p.offset_left = LEFT + 8
	p.offset_right = -8
	p.offset_bottom = -8
	p.add_theme_stylebox_override("panel", Look.plate("sheet", 46, 34, 44))
	p.add_child(Kit.scroll(_sheet))
	add_child(p)

func start() -> void:
	await _load()

func _stamp() -> void:
	_date.text = I18n.date(Game.date())

func _load() -> void:
	var r: Dictionary = await Net.ask("lesson.state")
	if not is_inside_tree():
		return
	if not r.ok or r.result == null:
		closed.emit()
		return
	_now = r.result
	_result = {}
	if _now.ran:
		var x: Dictionary = await Net.ask("lesson.result")
		if not is_inside_tree():
			return
		_result = x.result if x.ok else {}
	_title.text = I18n.pick(_now.name)
	_place.text = Kit.t("lesson.place", {"at": int(_now.at) + 1, "total": int(_now.total), "country": Game.country_name(Game.me())})
	_stamp()
	_draw_text()
	_draw_sheet()
	_sheet.get_parent().get_parent().scroll_vertical = 0
	_text.get_parent().get_parent().scroll_vertical = 0

func _draw_text() -> void:
	Kit.clear(_text)
	var t: Dictionary = _now.task
	_text.add_child(Kit.para(I18n.pick(t.title), 27, Look.TEXT, Look.caps_bold))
	_text.add_child(Cards.rich(I18n.pick(t.text), 18))
	if not _now.ran:
		_choices(t)
		return
	var picked: Array = t.choices.filter(func(c: Dictionary) -> bool: return c.id == _now.chosen)
	if not picked.is_empty():
		_text.add_child(_seal(Kit.t("lesson.chosen"), I18n.pick(picked[0].name)))
	if _result.is_empty():
		_wait = Kit.col(6)
		_text.add_child(_wait)
		_waiting(Kit.t("lesson.living"), 0.0)
		return
	_text.add_child(Kit.line())
	_text.add_child(Kit.heading(Kit.t("lesson.why")))
	_text.add_child(Cards.rich(I18n.pick(t.after), 17))
	if not t.path.is_empty():
		_text.add_child(_path(t.path))
	_forward()

func _seal(label: String, value: String) -> Control:
	var c := Kit.col(0)
	c.add_child(Kit.dim(label, 14))
	c.add_child(Kit.para(value, 18, Look.BLUE, Look.caps_bold))
	return c

func _path(topics: Array) -> Control:
	var f := Kit.flow([], 6)
	for i in topics.size():
		if i > 0:
			f.add_child(Kit.text("→", 17, Look.RED))
		f.add_child(Kit.term(Kit.t("concept." + str(topics[i])) if I18n.has("concept." + str(topics[i])) else str(topics[i]), str(topics[i]), 16, Look.BLUE, Look.caps_bold))
	return Kit.card(f)

func _choices(t: Dictionary) -> void:
	if _now.acted:
		_play(_picked if _picked != "" else str(t.choices[0].id))
		return
	for c in t.choices:
		var box := Kit.col(6)
		box.add_child(Kit.para(I18n.pick(c.name), 19, Look.TEXT, Look.caps_bold))
		box.add_child(Kit.para(I18n.pick(c.about), 15, Look.TEXT_DIM))
		if c.closed != null:
			box.add_child(Kit.para(Kit.t("lesson.closed", {"why": I18n.error(str(c.closed))}), 14, Look.AMBER))
		elif _picked == c.id and c.action != null:
			var set_down: Dictionary = c.fixed.duplicate(true)
			if c.action == "politics.decree":
				set_down.merge({"title": I18n.pick(c.name), "text": ""})
			var f := ActionForm.create(str(c.action), set_down)
			f.longest = 3
			f.suggest(c.given)
			f.done.connect(func(_o: Dictionary) -> void: _play(str(c.id)))
			f.cancelled.connect(func() -> void:
				_picked = ""
				_draw_text())
			box.add_child(f)
		else:
			box.add_child(Kit.row([Kit.fill(), Kit.button(Kit.t("lesson.choose"), func() -> void: _take(c), true)]))
		_text.add_child(Kit.card(box))
	_text.add_child(Kit.dim(Kit.t("lesson.span", {"months": int(t.months)}), 14))

func _play(id: String) -> void:
	var r: Dictionary = await Net.ask("lesson.run", {"choice": id})
	if not is_inside_tree():
		return
	if not r.ok:
		Game.notice.emit(r.error, true)
		_draw_text()
		return
	_picked = ""
	await _load()

func _waiting(what: String, k: float, left := "") -> void:
	if not is_instance_valid(_wait):
		return
	Kit.clear(_wait)
	_wait.add_child(Kit.para(what, 15, Look.AMBER))
	var bar := Kit.bar(k, Look.BLUE, 10, 200)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_wait.add_child(bar)
	if left != "":
		_wait.add_child(Kit.dim(left, 14))

func _on_push(kind: String, data: Variant) -> void:
	if not data is Dictionary or not _now.get("ran", false) or not _result.is_empty():
		return
	if kind == "turn":
		_waiting(Kit.t("lesson.living"), float(data.done) / maxf(float(data.total), 1.0))
	elif kind == "lab" and data.get("running", false):
		var left := Kit.t("lesson.left", {"n": I18n.num(float(data.get("seconds_left", 0)), 0)}) if data.has("seconds_left") else ""
		_waiting(Kit.t("lesson.comparing", {"branch": str(data.get("branch", ""))}), float(data.done) / maxf(float(data.total), 1.0), left)
	elif kind == "lab" and data.has("error"):
		_waiting(I18n.error(str(data.error)), 0.0)
	elif kind == "lab" or kind == "turn_end":
		await _load()

func _draw_sheet() -> void:
	Kit.clear(_sheet)
	var t: Dictionary = _now.task
	if _result.is_empty():
		_sheet.add_child(Kit.heading(Kit.t("lesson.so_far")))
		_sheet.add_child(Kit.dim(Kit.t("lesson.so_far.about"), 15))
		for f in t.figures:
			_sheet.add_child(_track(f))
		return
	_sheet.add_child(Kit.heading(Kit.t("lesson.with_without")))
	_sheet.add_child(Kit.dim(Kit.t("lesson.with_without.about", {"runs": int(_result.runs), "months": int(_result.months)}), 15))
	for why in _result.refused:
		_sheet.add_child(Kit.para(I18n.error(str(why)), 14, Look.AMBER))
	for f in t.figures:
		_sheet.add_child(_figure(f))
	_honesty(t)

func _name_of(f: Dictionary) -> Label:
	var l := Kit.text(I18n.pick(f.name), 19, Look.TEXT, Look.caps_bold)
	Cards.attach(l, str(f.topic))
	return l

func _track(f: Dictionary) -> Control:
	var c := Kit.col(4)
	var v: Array = _now.track.get(f.key, [])
	var size := _value(f, float(v[-1])) if not v.is_empty() else "-"
	if _hundred(f) and not v.is_empty() and absf(float(v[0])) > 1e-9:
		var first := float(v[0])
		v = v.map(func(x: float) -> float: return 100.0 * x / first)
		size = I18n.num(float(v[-1]), 1)
	c.add_child(Kit.row([_name_of(f), Kit.text(Kit.t("lesson.hundred") if _hundred(f) else "", 14, Look.TEXT_DIM), Kit.fill(), Kit.number(size, Look.TEXT, 21, str(f.topic))]))
	if v.size() > 1:
		var chart := LineChart.new()
		chart.custom_minimum_size.y = 130
		chart.fine = _hundred(f)
		chart.least = _least(f)
		chart.steep = f.log
		chart.show_series({I18n.pick(f.name): v}, int(_now.began), f.unit == "rate")
		c.add_child(chart)
	return c

func _least(f: Dictionary) -> float:
	return 0.01 if f.unit == "rate" else (2.0 if _hundred(f) else 0.0)

func _hundred(f: Dictionary) -> bool:
	return f.unit == "index" and not f.log

func _value(f: Dictionary, v: float) -> String:
	return I18n.percent(v, 1) if f.unit == "rate" else I18n.num(v, 2 if absf(v) < 100 else 0)

func _figure(f: Dictionary) -> Control:
	var rows: Array = _result.figures[f.key]
	var series := {}
	var paints := {}
	var laid: bool = _now.beside != null and _now.beside.any(func(l: Dictionary) -> bool: return l.figure == f.key)
	var share: bool = f.unit == "index" or f.unit == "level" and laid
	var whole := 100.0 if share and not f.log else 1.0
	var other := 0
	var inks := _inks()
	for i in rows.size():
		if _result.branches[i].placebo:
			continue
		var name := str(_result.branches[i].name)
		var curve: Array = rows[i].curve
		var base := float(curve[0]) if share and absf(float(curve[0])) > 1e-9 else 1.0
		series[name] = curve.map(func(x: float) -> float: return whole * x / base)
		if i == 0:
			paints[name] = inks.nothing
		elif name == Kit.t("lesson.mine"):
			paints[name] = inks.mine
		else:
			paints[name] = inks.others[other % inks.others.size()]
			other += 1
	var c := Kit.col(6)
	c.add_child(Kit.row([_name_of(f), Kit.text(Kit.t("lesson.hundred") if whole > 1.0 else "", 14, Look.TEXT_DIM), Kit.fill()]))
	var chart := LineChart.new()
	chart.custom_minimum_size.y = 230
	chart.fine = whole > 1.0
	chart.least = _least(f)
	chart.steep = f.log
	chart.paints = paints
	var sources: Array = []
	if _now.beside != null:
		for l in _now.beside:
			if l.figure == f.key:
				var name := I18n.pick(l.name)
				chart.guests[name] = l.points.map(func(p: Array) -> Array: return [p[0], whole * float(p[1])]) if share else l.points
				chart.paints[name] = inks.record[sources.size() % inks.record.size()]
				sources.append(l)
	chart.show_series(series, int(_result.start), f.unit == "rate")
	c.add_child(chart)
	for i in rows.size():
		if i > 0 and not _result.branches[i].placebo:
			c.add_child(_verdict(str(_result.branches[i].name), rows[i], f))
	for l in sources:
		c.add_child(_source(l, chart.paints[I18n.pick(l.name)]))
	return Kit.card(c)

func _inks() -> Dictionary:
	if Look.look == "":
		return INKS
	var s := Look.colours(Looks.SERIES)
	return {"nothing": Look.TEXT_DIM.darkened(0.25), "mine": s[0], "others": [s[1], s[2], s[3]], "record": [Look.RED, s[4], s[3]]}

func _verdict(name: String, row: Dictionary, f: Dictionary) -> Control:
	var e: Dictionary = row.effect
	var raw: bool = f.unit == "level" and row.points
	var unit := "" if raw else " " + Kit.t("lab.points") if row.points else "%"
	var chance := Kit.fixed(Kit.text(Kit.t("lesson.noise", {"n": I18n.num(float(e.noise) * (1.0 if raw else 100.0), 2) + unit}), 14, Look.TEXT_DIM), 210)
	var size := Kit.t("lesson.no_effect")
	if e.real and not row.points and absf(float(e.value)) >= 4.0:
		size = Kit.t("lesson.times", {"n": I18n.num(1.0 + float(e.value), 0 if float(e.value) > 20 else 1)})
	elif e.real and raw:
		size = ("+" if float(e.value) > 0.0 else "−") + I18n.num(absf(float(e.value)), 2)
	elif e.real:
		size = Kit.signed(float(e.value)) + unit
	var n := Kit.number(size, Look.TEXT if e.real else Look.TEXT_DIM, 17 if e.real else 15, str(f.topic))
	return Kit.row([Kit.para(name, 15), Kit.fixed(n, 260), chance], 18)

func _source(l: Dictionary, ink: Color) -> Control:
	var c := Kit.col(0)
	var since := I18n.date(int(str(l.from).get_slice("-", 0)) * 12 + int(str(l.from).get_slice("-", 1)) - 1)
	c.add_child(Kit.para(Kit.t("lesson.beside.named" if l.named else "lesson.beside", {"what": I18n.pick(l.name), "from": since}), 14, ink))
	var link := Kit.link(Kit.t("lesson.source", {"source": str(l.source), "code": str(l.code), "day": str(l.fetched)}), func() -> void: OS.shell_open(str(l.address)), 13)
	link.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	link.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.add_child(link)
	return c

func _honesty(t: Dictionary) -> void:
	if not t.limits.is_empty():
		var c := Kit.col(6)
		c.add_child(Kit.heading(Kit.t("lesson.simplified")))
		for x in t.limits:
			c.add_child(Kit.para("• " + I18n.pick(x), 15))
		_sheet.add_child(Kit.card(c))
	if not t.debates.is_empty():
		var c := Kit.col(8)
		c.add_child(Kit.heading(Kit.t("lesson.disagree")))
		for d in t.debates:
			c.add_child(Kit.para(I18n.pick(d.title), 17, Look.TEXT, Look.serif_italic))
			c.add_child(Kit.row([_reading("lesson.reading.one", d.one), _reading("lesson.reading.other", d.other)], 24))
		_sheet.add_child(Kit.card(c))

func _reading(key: String, words: Dictionary) -> Control:
	var c := Kit.col(2)
	c.add_child(Kit.dim(Kit.t(key), 14))
	c.add_child(Kit.para(I18n.pick(words), 15))
	return Kit.wide(c)

func _forward() -> void:
	if int(_now.at) + 1 < int(_now.total):
		_text.add_child(Kit.row([Kit.fill(), Kit.button(Kit.t("lesson.next"), _next, true)]))
		return
	var c := Kit.col(8)
	c.add_child(Kit.heading(Kit.t("lesson.sandbox")))
	c.add_child(Kit.para(Kit.t("lesson.sandbox.about"), 15, Look.TEXT_DIM))
	for x in _now.sandbox:
		c.add_child(Cards.rich("• " + I18n.pick(x), 16))
	c.add_child(Kit.row([Kit.fill(), Kit.button(Kit.t("lesson.free"), _free, true)]))
	_text.add_child(Kit.card(c))

func _next() -> void:
	var r: Dictionary = await Net.ask("lesson.next")
	if not r.ok:
		Game.notice.emit(r.error, true)
		return
	await _load()

func _free() -> void:
	Kit.clear(_text)
	_text.add_child(Kit.para(Kit.t("lesson.waking"), 18, Look.AMBER))
	await Game.free_lesson()

func _leave() -> void:
	await Net.ask("lesson.leave")
	Game.status = {}
	Game.game_changed.emit()
