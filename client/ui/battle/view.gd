extends Control

signal closed

const Field := preload("res://ui/battle/field.gd")
const Badge := preload("res://ui/battle/badge.gd")
const Summary := preload("res://ui/battle/summary.gd")
const ORDERS := ["axis", "line", "reserve", "artillery", "air", "retreat", "auto"]
const SPEEDS := [1.0, 2.0, 4.0]
const PACE := 0.85
const TOP := 74.0
const LEFT := 288.0
const RIGHT := 300.0
const FOOT := 58.0

var battle := -1
var field: Field
var scene := {}
var mine := -1
var command := false
var playing := false
var _barred := ""
var _loading := false
var _dirty := false
var _speed := 0
var _title: Label
var _time: Label
var _sides: Array = [{}, {}]
var _balance := Balance.new()
var _left := Kit.col(10)
var _picked := Kit.col(6)
var _log := Kit.col(5)
var _foot := HBoxContainer.new()
var _hint := PanelContainer.new()
var _hint_text := Kit.text("", 17, Look.IVORY)
var _tip := PanelContainer.new()
var _tip_for := -1
var _buttons := {}
var _play: Button
var _rate: Button
var _rest: Label
var _summary: Control
var _state := Kit.col(7)
var _plan := Kit.para("", 15, Look.TEXT_DIM)
var _events: Array = []
var _known := {}
var _day := {}
var _cards := {}
var _retreating := false
var _mood := 0.0

class Balance extends Control:
	var share := 0.5
	var tones := [Look.RED, Look.BLUE]

	func _draw() -> void:
		var x := size.x * clampf(share, 0.03, 0.97)
		draw_rect(Rect2(0, 0, x, size.y), tones[0])
		draw_rect(Rect2(x, 0, size.x - x, size.y), tones[1])
		draw_rect(Rect2(Vector2.ZERO, size), Look.BRASS, false, 1.0)
		draw_rect(Rect2(x - 1.5, -3, 3, size.y + 6), Look.IVORY)
		draw_rect(Rect2(size.x * 0.5 - 0.5, 0, 1, size.y), Color(Look.IVORY, 0.5))

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	var desk := ColorRect.new()
	desk.color = Look.DESK_DEEP
	desk.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(desk)
	field = Field.new()
	field.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	field.offset_left = LEFT
	field.offset_right = -RIGHT
	field.offset_top = TOP
	field.offset_bottom = -FOOT
	field.pointed.connect(_pointed)
	field.chosen.connect(func(_i: Array) -> void: _show_picked())
	field.hovered.connect(_hover)
	add_child(field)
	_build_side(true)
	_build_side(false)
	_build_top()
	_build_foot()
	_build_hint()
	Game.turn_finished.connect(_on_turn)
	get_viewport().disable_3d = true
	for m in get_tree().get_nodes_in_group("map"):
		m.process_mode = Node.PROCESS_MODE_DISABLED

func _exit_tree() -> void:
	get_viewport().disable_3d = false
	for m in get_tree().get_nodes_in_group("map"):
		m.process_mode = Node.PROCESS_MODE_INHERIT

func _build_side(left: bool) -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE if left else Control.PRESET_RIGHT_WIDE)
	p.offset_top = TOP
	if left:
		p.offset_right = LEFT
	else:
		p.offset_left = -RIGHT
	var s := StyleBoxTexture.new()
	Look.hang(s, "drawer")
	s.texture_margin_right = 10
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.content_margin_left = 16
	s.content_margin_right = 16
	s.content_margin_top = 12
	s.content_margin_bottom = 12
	p.add_theme_stylebox_override("panel", s)
	if left:
		p.add_child(Kit.scroll(_left))
	else:
		var c := Kit.col(8)
		c.add_child(_picked)
		c.add_child(Kit.line())
		c.add_child(Kit.heading(Kit.t("ui.battle.log")))
		c.add_child(Kit.scroll(_log))
		p.add_child(c)
	add_child(p)

func _build_top() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	p.custom_minimum_size.y = TOP
	var s := StyleBoxTexture.new()
	Look.hang(s, "band")
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.texture_margin_bottom = 8
	s.content_margin_left = 16
	s.content_margin_right = 14
	s.content_margin_bottom = 7
	p.add_theme_stylebox_override("panel", s)
	var row := Kit.row([], 14)
	for i in 2:
		var box := {"flag": Kit.row([]), "name": Kit.text("", 21, Look.IVORY, Look.caps_bold), "chief": Kit.text("", 14, Look.IVORY_DIM), "men": Kit.text("", 21, Look.IVORY, Look.condensed_bold), "lost": Kit.text("", 14, Look.BRIGHT_RED)}
		_sides[i] = box
		box.flag.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		box.flag.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var who := Kit.col(-3)
		var force := Kit.col(-3)
		for l: Label in [box.name, box.chief]:
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT if i == 0 else HORIZONTAL_ALIGNMENT_RIGHT
			l.clip_text = true
			l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
			l.custom_minimum_size.x = 210
			who.add_child(l)
		for l: Label in [box.men, box.lost]:
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT if i == 0 else HORIZONTAL_ALIGNMENT_LEFT
			l.custom_minimum_size.x = 128
			force.add_child(l)
		for c in [who, force]:
			c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		force.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		if i == 0:
			row.add_child(box.flag)
			row.add_child(who)
			row.add_child(force)
			var mid := Kit.col(1)
			mid.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			mid.size_flags_stretch_ratio = 1.5
			_title = Kit.text("", 22, Look.IVORY, Look.caps_bold)
			_time = Kit.text("", 15, Look.BRASS, Look.caps)
			for l: Label in [_title, _time]:
				l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
				l.clip_text = true
				l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
			_balance.custom_minimum_size = Vector2(260, 7)
			mid.add_child(_title)
			mid.add_child(_balance)
			mid.add_child(_time)
			row.add_child(mid)
		else:
			row.add_child(force)
			row.add_child(who)
			row.add_child(box.flag)
	var x := Kit.cross(close)
	x.add_theme_color_override("icon_normal_color", Look.IVORY)
	x.add_theme_color_override("icon_hover_color", Look.BRASS)
	x.focus_mode = Control.FOCUS_NONE
	x.tooltip_text = Kit.t("ui.battle.back")
	row.add_child(x)
	p.add_child(row)
	add_child(p)

func _build_foot() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	p.offset_left = LEFT
	p.offset_right = -RIGHT
	p.offset_top = -FOOT
	p.add_theme_stylebox_override("panel", Look.box(Look.NIGHT, Look.NIGHT_RULE, 0, 8))
	_foot.add_theme_constant_override("separation", 8)
	_foot.alignment = BoxContainer.ALIGNMENT_CENTER
	p.add_child(_foot)
	add_child(p)

func _night_button(s: String, f: Callable, tip := "", seal := false) -> Button:
	var b := Kit.button(s, f)
	Look.dress(b, "seal" if seal else "night")
	b.focus_mode = Control.FOCUS_NONE
	b.tooltip_text = tip
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return b

func _fill_foot() -> void:
	Kit.clear(_foot)
	_rest = Kit.text("", 15, Look.IVORY_DIM)
	if command:
		_play = _night_button("", toggle_play, Kit.t("ui.battle.play_tip"), true)
		_play.custom_minimum_size.x = 130
		_rate = _night_button("×1", _faster, Kit.t("ui.battle.speed_tip"))
		for b in [_play, _rate, _night_button(Kit.t("ui.battle.step"), func() -> void: _run(4), Kit.t("ui.battle.step_tip")), _night_button(Kit.t("ui.battle.day"), func() -> void: _run(24), Kit.t("ui.battle.day_tip")), _night_button(Kit.t("ui.battle.decide"), decide, Kit.t("ui.battle.decide_tip"))]:
			_foot.add_child(b)
	else:
		_rest.text = _barred if _barred != "" else Kit.t("ui.battle.watching")
	_rest.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_foot.add_child(_rest)
	_foot.add_child(_night_button(Kit.t("ui.battle.whole_field"), func() -> void: field.fit(), Kit.t("ui.battle.view_tip")))

func _build_hint() -> void:
	_hint.add_theme_stylebox_override("panel", Look.plate("dark", 20, 9))
	_hint.add_child(_hint_text)
	_hint.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_hint.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_hint.offset_top = TOP + 10
	_hint.offset_left = (LEFT - RIGHT) * 0.5
	_hint.offset_right = (LEFT - RIGHT) * 0.5
	_hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hint.visible = false
	add_child(_hint)
	_tip.add_theme_stylebox_override("panel", Look.plate("dark", 16, 11))
	_tip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tip.visible = false
	add_child(_tip)

func say(s: String, bad := false, stay := false) -> void:
	_hint_text.text = s
	_hint_text.add_theme_color_override("font_color", Look.BRIGHT_RED if bad else Look.IVORY)
	_hint.visible = s != ""
	_hint.modulate.a = 1.0
	_hint.reset_size()
	if s != "" and not stay:
		var t := _hint.create_tween()
		t.tween_interval(3.5 if bad else 2.2)
		t.tween_callback(func() -> void:
			if _hint_text.text == s:
				_hint.visible = false)

func start(id: int) -> bool:
	battle = id
	var r: Dictionary = await Net.ask("military.battle", {"battle": id})
	if not is_inside_tree():
		return false
	if not r.ok:
		Game.notice.emit(r.error, true)
		close()
		return false
	scene = r.result
	mine = int(scene.side) if scene.side != null and Game.mode() == "play" else -1
	if not scene.has("field") or scene.field.cells.is_empty() or scene.units.is_empty():
		_bare()
		return true
	if mine >= 0:
		var may: Dictionary = await Net.ask("action.preview", {"action": "military.battle_order", "params": {"battle": id, "order": "auto"}, "country": Game.me()})
		command = may.ok
		_barred = "" if may.ok else str(may.error)
	var way := await _bearing()
	if not is_inside_tree():
		return false
	var east := way.x >= 0.0
	field.open(scene, mine, east, (Vector2.RIGHT if east else Vector2.LEFT).angle() - way.angle())
	_build_left()
	_fill_foot()
	_opened()
	_show()
	if not scene.active:
		_finish(true)
	return true

func _bearing() -> Vector2:
	var way := Vector2.RIGHT
	var r: Dictionary = await Net.ask("military.fronts", {})
	if not r.ok:
		return way
	for w: Dictionary in r.result:
		for s: Dictionary in w.sectors:
			if int(s.id) == int(scene.sector):
				var a := int(scene.attacker)
				var p: Dictionary = Game.defs.regions[int(s.ends[a])]
				var q: Dictionary = Game.defs.regions[int(s.ends[1 - a])]
				var d := Vector2(wrapf(float(q.lon) - float(p.lon), -180.0, 180.0) * cos(deg_to_rad((float(p.lat) + float(q.lat)) * 0.5)), float(p.lat) - float(q.lat))
				if d.length() > 0.001:
					way = d.normalized()
	return way

func _bare() -> void:
	field.visible = false
	field.live = false
	field.mine = mine
	field.scene = scene
	_fill_foot()
	_fill_top()
	_finish(false)

func _left_side() -> int:
	return int(scene.attacker) if field.forward else 1 - int(scene.attacker)

func _build_left() -> void:
	Kit.clear(_left)
	_buttons.clear()
	if command:
		_left.add_child(Kit.heading(Kit.t("ui.battle.orders")))
		var group := Kit.col(5)
		for i in ORDERS.size():
			var o: String = ORDERS[i]
			var b := Kit.button(Kit.t("ui.battle.order." + o), _press.bind(o))
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.icon = Look.icon("battle_" + o)
			b.add_theme_constant_override("h_separation", 10)
			b.add_theme_constant_override("icon_max_width", 22)
			for k in ["icon_normal_color", "icon_focus_color"]:
				b.add_theme_color_override(k, Look.TEXT)
			b.add_theme_color_override("icon_hover_color", Look.RED)
			for k in ["icon_pressed_color", "icon_hover_pressed_color"]:
				b.add_theme_color_override(k, Look.IVORY)
			b.toggle_mode = true
			b.focus_mode = Control.FOCUS_NONE
			b.tooltip_text = "%s\n%s" % [Kit.t("ui.battle.order.%s.tip" % o), Kit.t("ui.battle.key", {"k": i + 1})]
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			_buttons[o] = b
			group.add_child(b)
		_left.add_child(group)
		_left.add_child(_plan)
		_left.add_child(Kit.line())
	_left.add_child(Kit.heading(Kit.t("ui.battle.state")))
	_left.add_child(_state)

func _show() -> void:
	_fill_top()
	_fill_state()
	_fill_log()
	_show_picked()
	_time_left()

func _fill_top() -> void:
	var left := _left_side()
	_title.text = scene.name
	var hour := int(scene.hour)
	_time.text = "%s · %s" % [I18n.date(int(scene.started)), Kit.t("ui.battle.clock", {"day": hour / 24 + 1, "hour": "%02d:00" % (hour % 24)})]
	var now := [0.0, 0.0]
	for i in 2:
		var k := left if i == 0 else 1 - left
		var box: Dictionary = _sides[i]
		var c := int(scene.lead[k])
		if not box.has("country"):
			box.country = c
			box.flag.add_child(Panels.swatch(c, 56))
		box.name.text = Game.country_name(c)
		var chief: String = Kit.t("ui.battle.attacker" if k == int(scene.attacker) else "ui.battle.defender")
		if scene.commanders[k] != null:
			chief += " · " + str(scene.commanders[k])
		box.chief.text = chief
		now[i] = maxf(float(scene.men[k]) - float(scene.losses[k]), 0.0)
		box.men.text = ("" if k == mine or mine < 0 else "~") + I18n.num(roundf(now[i] / 100.0) * 100.0)
		box.lost.text = Kit.t("ui.battle.lost", {"n": I18n.num(scene.losses[k])})
	_balance.share = now[0] / maxf(now[0] + now[1], 1.0)
	_balance.tones = [field.tone(left) if field.scene else Look.RED, field.tone(1 - left) if field.scene else Look.BLUE]
	_balance.tooltip_text = Kit.t("ui.battle.balance_tip")
	_balance.queue_redraw()

func _morale(k: int) -> Variant:
	var sum := 0.0
	var men := 0.0
	for u: Dictionary in scene.units:
		if int(u.side) == k and u.has("morale") and u.fate == "fighting":
			sum += float(u.morale) * float(u.men)
			men += float(u.men)
	return sum / men if men > 0.0 else null

func _fill_state() -> void:
	Kit.clear(_state)
	var a := maxi(mine, 0) if mine >= 0 else _left_side()
	var b := 1 - a
	var tones := [field.tone(a), field.tone(b)]
	var names := [Kit.t("ui.battle.ours"), Kit.t("ui.battle.theirs")] if mine >= 0 else [Game.country_name(int(scene.lead[a])), Game.country_name(int(scene.lead[b]))]
	var head := Kit.row([], 6)
	for i in 2:
		var l := Kit.wide(Kit.text(names[i], 15, tones[i], Look.ui_bold))
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT if i == 0 else HORIZONTAL_ALIGNMENT_RIGHT
		l.clip_text = true
		head.add_child(l)
	_state.add_child(head)
	_duel("grade", scene.grade[a], scene.grade[b], tones)
	_duel("morale", _morale(a), _morale(b), tones)
	_duel("supply", scene.supply[a], scene.supply[b], tones)
	if float(scene.air[0]) > 0.005 or float(scene.air[1]) > 0.005:
		_duel("air", scene.air[a], scene.air[b], tones)
	if scene.recon != null and mine >= 0:
		_duel("recon", scene.recon, null, tones)
	_state.add_child(Kit.gap(2))
	if scene.get("outlook") != null:
		var good: float = scene.outlook if a == int(scene.attacker) else 1.0 - float(scene.outlook)
		var c := Look.GREEN if good > 0.55 else (Look.RED if good < 0.4 else Look.AMBER)
		var who := Kit.t("ui.battle.outlook") if mine >= 0 else Kit.t("ui.battle.outlook_of", {"who": Game.country_name(int(scene.lead[a]))})
		var l := Kit.para(who, 15)
		var line := Kit.row([l, Kit.number(I18n.percent(good, 0), c, 20)])
		line.tooltip_text = Kit.t("ui.battle.outlook_tip")
		line.mouse_filter = Control.MOUSE_FILTER_STOP
		_state.add_child(line)
		_state.add_child(Kit.bar(good, c, 8, 60))
	var f: Dictionary = scene.field
	var sky := [Kit.t("ui.battle.night" if f.night else "ui.battle.daylight")]
	sky.append(Kit.t("ui.battle.mud") if float(f.mud) > 0.15 else Kit.t("ui.battle.dry"))
	if float(f.snow) > 0.1:
		sky.append(Kit.t("ui.battle.snow"))
	_state.add_child(_fact(Kit.t("ui.battle.weather"), ", ".join(sky)))
	_state.add_child(_fact(Kit.t("ui.battle.pushed"), I18n.num(scene.front_km, 1) + " km"))
	if scene.hidden:
		_state.add_child(Kit.dim(Kit.t("ui.military.hidden")))
	if command:
		var p: Dictionary = scene.plans[mine]
		_plan.text = "%s · %s" % [Kit.t("ui.military.intent_" + str(p.intent), {"axis": I18n.num(p.axis, 0), "line": I18n.num(p.line, 0)}), Kit.t("ui.military.by_hand" if p.manual else "ui.military.by_staff")]
		_buttons.reserve.disabled = p.commit or not scene.units.any(func(u: Dictionary) -> bool: return u.get("task") == "reserve")
		_buttons.air.disabled = float(scene.air[mine]) <= 0.015
		_buttons.auto.disabled = not p.manual and not scene.get("held", false)

func _fact(k: String, v: String) -> Control:
	var l := Kit.para(v, 15, Look.TEXT, Look.ui_medium)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return Kit.row([Kit.text(k, 15, Look.TEXT_DIM), l])

func _duel(key: String, ours: Variant, theirs: Variant, tones: Array) -> void:
	var c := Kit.col(1)
	var name := Kit.text(Kit.t("ui.battle." + key), 14, Look.TEXT_DIM)
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var read := func(x: Variant) -> String: return "?" if x == null else I18n.percent(clampf(x, 0.0, 1.0), 0)
	var a := Kit.fixed(Kit.number(read.call(ours), tones[0], 15), 44)
	a.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	c.add_child(Kit.row([a, Kit.wide(name), Kit.fixed(Kit.number(read.call(theirs), tones[1], 15), 44)], 4))
	var twin := Twin.new()
	twin.values = [ours, theirs]
	twin.tones = tones
	twin.custom_minimum_size.y = 7
	c.add_child(twin)
	c.tooltip_text = Kit.t("ui.battle.%s_tip" % key)
	c.mouse_filter = Control.MOUSE_FILTER_STOP
	_state.add_child(c)

class Twin extends Control:
	var values := []
	var tones := []

	func _draw() -> void:
		var mid := size.x * 0.5
		draw_rect(Rect2(Vector2.ZERO, size), Color(Look.RULE, 0.35))
		if values[0] != null:
			var w := clampf(values[0], 0.0, 1.0) * mid
			draw_rect(Rect2(mid - w, 0, w, size.y), tones[0])
		if values[1] != null:
			draw_rect(Rect2(mid, 0, clampf(values[1], 0.0, 1.0) * mid, size.y), tones[1])
		draw_rect(Rect2(mid - 1, -2, 2, size.y + 4), Look.TEXT)

func _opened() -> void:
	_events.clear()
	for l: Dictionary in scene.log:
		_events.append([int(l.hour), l.text, 0])
	_events.sort_custom(func(p: Array, q: Array) -> bool: return p[0] < q[0])
	if int(scene.hour) == 0:
		_events.push_front([0, Kit.t("ui.battle.began", {"who": Game.country_name(int(scene.lead[int(scene.attacker)])), "km": I18n.num(scene.field.width)}), 1])
	for u: Dictionary in scene.units:
		_known[int(u.id)] = true
	_day = {"hour": int(scene.hour), "losses": scene.losses.duplicate(), "front": float(scene.front_km), "night": scene.field.night}

func _note(before: int) -> void:
	var hour := int(scene.hour)
	for l: Dictionary in scene.log:
		if int(l.hour) >= before and not _events.any(func(e: Array) -> bool: return e[0] == int(l.hour) and e[1] == l.text):
			_events.append([int(l.hour), l.text, 0])
	var fresh := {}
	for u: Dictionary in scene.units:
		if not _known.has(int(u.id)):
			_known[int(u.id)] = true
			if not u.has("task"):
				fresh[u.arm] = fresh.get(u.arm, 0) + 1
	if not fresh.is_empty():
		var said := []
		for k: String in fresh:
			said.append(Kit.t("arm." + k) + (" ×%d" % fresh[k] if fresh[k] > 1 else ""))
		_events.append([hour, Kit.t("ui.battle.spotted", {"list": ", ".join(said)}), 1])
	if hour / 24 > int(_day.hour) / 24:
		var a := maxi(mine, 0) if mine >= 0 else int(scene.attacker)
		var gone := [float(scene.losses[0]) - float(_day.losses[0]), float(scene.losses[1]) - float(_day.losses[1])]
		_events.append([hour, Kit.t("ui.battle.daily" if mine >= 0 else "ui.battle.daily_seen", {"day": str(hour / 24) if hour / 24 - int(_day.hour) / 24 < 2 else "%d–%d" % [int(_day.hour) / 24 + 1, hour / 24], "a": I18n.num(gone[a]), "b": I18n.num(gone[1 - a]), "km": Kit.signed(float(scene.front_km) - float(_day.front), false)}), 2])
		_day = {"hour": hour, "losses": scene.losses.duplicate(), "front": float(scene.front_km)}

func _fill_log() -> void:
	Kit.clear(_log)
	for i in mini(_events.size(), 40):
		var e: Array = _events[_events.size() - 1 - i]
		var at := Kit.fixed(Kit.text(Kit.t("ui.battle.stamp", {"day": e[0] / 24 + 1, "hour": "%02d" % (e[0] % 24)}), 13, Look.TEXT_DIM), 62)
		at.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		_log.add_child(Kit.row([at, Kit.para(e[1], 15, Look.BLUE if e[2] == 1 else Look.TEXT, Look.ui_bold if e[2] == 2 else null)], 6))
	if _events.is_empty():
		_log.add_child(Kit.dim(Kit.t("ui.battle.quiet")))

func _show_picked() -> void:
	Kit.clear(_picked)
	var ids: Array = field.selected.filter(func(id: int) -> bool: return field.units.has(id) and field.units[id].d.fate == "fighting")
	if ids.is_empty():
		_picked.add_child(Kit.heading(Kit.t("ui.battle.key_title")))
		_legend()
		return
	if ids.size() == 1:
		var u: Dictionary = field.units[ids[0]].d
		_picked.add_child(Kit.heading(Kit.t("ui.battle.unit")))
		var tone: Color = field.tone(int(u.side))
		_picked.add_child(Kit.row([Badge.create(u.arm, tone, 46, not u.has("task") and u.seen < 0.45), Kit.para(_name_of(u), 17, tone, Look.ui_bold)]))
		_details(_picked, u, true)
		return
	_picked.add_child(Kit.heading(Kit.t("ui.battle.units", {"n": ids.size()})))
	var men := 0.0
	var kinds := {}
	var sums := {"strength": 0.0, "morale": 0.0, "org": 0.0, "ammo": 0.0}
	for id: int in ids:
		var u: Dictionary = field.units[id].d
		men += float(u.men)
		kinds[u.arm] = kinds.get(u.arm, 0) + 1
		for k: String in sums:
			sums[k] += float(u.get(k, 0.0))
	var row := Kit.flow([], 8)
	for k: String in kinds:
		row.add_child(Kit.row([Badge.create(k, field.tone(int(field.units[ids[0]].d.side)), 34), Kit.text("×%d" % kinds[k], 15)], 3))
		row.get_child(-1).size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_picked.add_child(row)
	_picked.add_child(_fact(Kit.t("ui.battle.m_men"), I18n.num(men)))
	for k: String in sums:
		if sums[k] > 0.0:
			_picked.add_child(Kit.meter(Kit.t("ui.battle.m_" + k), sums[k] / ids.size(), Look.BRASS if k == "org" else Look.BLUE))

func _legend() -> void:
	var rows := Kit.col(3)
	var arms := {}
	for u: Dictionary in scene.get("units", []):
		arms[u.arm] = true
	var g := GridContainer.new()
	g.columns = 2
	g.add_theme_constant_override("h_separation", 10)
	g.add_theme_constant_override("v_separation", 2)
	for k: String in arms:
		var l := Kit.text(Kit.t("ui.battle.arm." + k), 14)
		l.clip_text = true
		l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		l.custom_minimum_size.x = 86
		var r := Kit.row([Badge.create(k, Look.BLUE if mine >= 0 else Look.TEXT_DIM, 32), l], 6)
		r.tooltip_text = Kit.t("arm." + k)
		g.add_child(r)
	rows.add_child(g)
	rows.add_child(Kit.dim(Kit.t("ui.battle.key_help"), 13))
	_picked.add_child(rows)

func _name_of(u: Dictionary) -> String:
	if u.get("name") != null:
		return str(u.name)
	if not u.has("task") and float(u.seen) < 0.45:
		return Kit.t("ui.battle.unsure")
	return Kit.t("arm." + str(u.arm)).capitalize() if I18n.lang == "en" else Kit.t("arm." + str(u.arm)).left(1).to_upper() + Kit.t("arm." + str(u.arm)).substr(1)

func _details(c: Control, u: Dictionary, wide: bool, night := false) -> void:
	var ink := Look.IVORY if night else Look.TEXT
	var dim := Look.IVORY_DIM if night else Look.TEXT_DIM
	var say_row := func(k: String, v: String) -> void:
		var l := Kit.number(v, ink, 15)
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t(k), 14, dim)), l]))
	if u.has("task"):
		say_row.call("ui.battle.m_men", "%s (%s)" % [I18n.num(u.men), I18n.percent(u.strength, 0)])
		for k in ["morale", "org", "ammo", "dug"]:
			if k != "dug" or float(u.dug) > 0.04:
				c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.battle.m_" + k), 14, dim)), Kit.bar(u[k], Look.BRASS if night or k == "org" else Look.BLUE, 7, 84), Kit.fixed(Kit.number(I18n.percent(u[k], 0), ink, 14), 42)], 6))
		say_row.call("ui.battle.task", Kit.t("ui.battle.task." + str(u.task)))
		if u.get("order") != null:
			c.add_child(Kit.para(Kit.t("ui.battle.own_order", {"text": Kit.t("ui.military.intent_" + str(u.order.intent), {"axis": I18n.num(u.order.axis, 0), "line": I18n.num(u.order.line, 0)})}), 14, ink))
		_equipment(c, int(u.unit), wide, ink, dim)
	else:
		say_row.call("ui.battle.m_men", Kit.t("ui.battle.about", {"n": I18n.num(u.men)}))
		say_row.call("ui.battle.m_strength", Kit.t("ui.battle.about", {"n": I18n.percent(u.strength, 0)}))
		say_row.call("ui.battle.sure", I18n.percent(u.seen, 0))

func _equipment(c: Control, unit: int, wide: bool, ink: Color, dim: Color) -> void:
	var hold := Kit.col(3)
	c.add_child(hold)
	if not _cards.has(unit):
		_cards[unit] = {}
		var r: Dictionary = await Net.ask("military.unit", {"unit": unit})
		if r.ok:
			_cards[unit] = r.result
	var d: Dictionary = _cards.get(unit, {})
	if d.is_empty() or not is_instance_valid(hold):
		return
	if d.get("commander") != null:
		hold.add_child(Kit.row([Kit.text(Kit.t("ui.battle.commander"), 14, dim), Kit.wide(Kit.number(d.commander.name, ink, 15))]))
	hold.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.battle.supply"), 14, dim)), Kit.number(I18n.percent(d.supply, 0), ink, 15)]))
	var said := []
	for k: String in d.gear:
		if float(d.gear[k]) >= 1.0 and (wide or said.size() < 4):
			said.append("%s %s" % [Kit.t("gear." + k), I18n.num(d.gear[k])])
	if not said.is_empty():
		var l := Kit.para(Kit.t("ui.battle.whole_unit", {"list": ", ".join(said)}), 13, dim)
		l.custom_minimum_size.x = 230
		hold.add_child(l)
	if not wide:
		_tip.reset_size()
		_place_tip()

func _hover(id: int, at: Vector2) -> void:
	if id < 0 or not field.units.has(id):
		_tip.visible = false
		_tip_for = -1
		return
	if id != _tip_for:
		_tip_for = id
		Kit.clear(_tip)
		var u: Dictionary = field.units[id].d
		var c := Kit.col(3)
		c.custom_minimum_size.x = 250
		var tone: Color = field.tone(int(u.side))
		c.add_child(Kit.row([Badge.create(u.arm, tone, 38, not u.has("task") and u.seen < 0.45), Kit.para(_name_of(u), 16, Look.IVORY, Look.ui_bold)]))
		c.add_child(Kit.row([Panels.swatch(int(u.owner), 20), Kit.text(Game.country_name(int(u.owner)), 14, Look.IVORY_DIM)], 7))
		_tip.add_child(c)
		_details(c, u, false, true)
		_tip.reset_size()
	_tip.visible = true
	_mouse_at = at + field.position
	_place_tip()

var _mouse_at := Vector2.ZERO

func _place_tip() -> void:
	var s := _tip.get_combined_minimum_size()
	var p := _mouse_at + Vector2(20, 16)
	if p.x + s.x > size.x - 8:
		p.x = _mouse_at.x - s.x - 16
	p.y = clampf(p.y, TOP + 4, maxf(size.y - s.y - 8, TOP + 4))
	_tip.position = p

func _press(o: String) -> void:
	if not command or not scene.active:
		return
	for k: String in _buttons:
		_buttons[k].set_pressed_no_signal(false)
	if o == "auto":
		_send(o)
	elif o == "retreat":
		if _retreating:
			_retreating = false
			_send(o)
		else:
			field.arm_order("")
			_retreating = true
			_buttons.retreat.set_pressed_no_signal(true)
			say(Kit.t("ui.battle.confirm_retreat"), true, true)
		return
	elif field.order == o:
		cancel()
	else:
		_retreating = false
		field.arm_order(o)
		_buttons[o].set_pressed_no_signal(true)
		var n := _group(o).size()
		say(Kit.t("ui.battle.point." + o) + (" " + Kit.t("ui.battle.for_group", {"n": n}) if n > 0 else ""), false, true)
	_retreating = false

func cancel() -> void:
	field.arm_order("")
	_retreating = false
	for b: Button in _buttons.values():
		b.set_pressed_no_signal(false)
	say("")

func _pointed(o: String, p: Vector2) -> void:
	cancel()
	if o != "":
		_send(o, p)

func _send(o: String, p := Vector2.INF) -> void:
	var q := {"battle": battle, "order": o}
	if p != Vector2.INF:
		q.x = snappedf(p.x, 0.1)
		q.y = snappedf(p.y, 0.1)
		if o in ["axis", "reserve"]:
			q.erase("y")
		elif o == "line":
			q.erase("x")
	var group := _group(o)
	if not group.is_empty():
		q.units = group
	var r: Dictionary = await Net.ask("action.execute", {"action": "military.battle_order", "params": q, "country": Game.me()})
	if not is_inside_tree():
		return
	if not r.ok:
		say(r.error, true)
		return
	_dirty = true
	Sound.play("war.order")
	say(Kit.t("ui.battle.sent." + o) if group.is_empty() else Kit.t("ui.battle.sent_group", {"n": group.size()}))
	await _load(0.0)

func _group(o: String) -> Array:
	return field.selected.filter(func(id: int) -> bool: return field.units.has(id) and int(field.units[id].d.side) == mine and field.units[id].d.fate == "fighting" and (o != "artillery" or field.units[id].d.arm == "artillery"))

func _load(seconds: float) -> void:
	var before := int(scene.hour)
	var r: Dictionary = await Net.ask("military.battle", {"battle": battle})
	if not is_inside_tree():
		return
	if not r.ok:
		playing = false
		say(r.error, true)
		return
	var x: Dictionary = r.result
	if not x.active and x.has("units") and not x.units.is_empty():
		playing = false
		scene = x
		field.feed(scene, seconds, true)
		_note(before)
		_show()
		if seconds > 0.0:
			await get_tree().create_timer(seconds).timeout
		if is_inside_tree():
			_finish(true)
		return
	if not x.active or not x.has("units") or x.units.is_empty():
		playing = false
		for k: String in ["men", "losses", "hour", "active", "verdict", "front_km", "gear_lost", "civilian", "commanders"]:
			scene[k] = x[k]
		_fill_top()
		_finish(true)
		return
	scene = x
	field.feed(scene, seconds, not playing)
	_note(before)
	_show()

func _left_hours() -> int:
	return int(scene.get("advance_left", 0))

func _time_left() -> void:
	if not command or not scene.active:
		return
	var h := _left_hours()
	_rest.text = Kit.t("ui.battle.left", {"n": h}) if h > 0 else Kit.t("ui.battle.week_done")
	_play.text = Kit.t("ui.battle.pause" if playing else "ui.battle.play")
	for b in _foot.get_children():
		if b is Button and b != _rate and b != _foot.get_child(-1):
			b.disabled = h <= 0 or not scene.active

func _advance(hours: int, seconds: float) -> bool:
	if _loading or not scene.active:
		return false
	if _left_hours() <= 0:
		say(Kit.t("ui.battle.week_done_long"), false)
		return false
	_loading = true
	var r: Dictionary = await Net.ask("action.execute", {"action": "military.battle_advance", "params": {"battle": battle, "hours": hours}, "country": Game.me()})
	if not is_inside_tree():
		return false
	if r.ok:
		Sound.play("war.guns")
		_dirty = true
		await _load(seconds)
	else:
		say(r.error, true)
	_loading = false
	return r.ok and is_inside_tree()

func _run(hours: int) -> void:
	if playing or not command:
		return
	playing = hours > 4
	_time_left()
	var goal := int(scene.hour) + hours
	while is_inside_tree() and scene.active and int(scene.hour) < goal and (playing or hours <= 4):
		var secs: float = PACE / SPEEDS[_speed] * (0.7 if hours > 4 else 1.0)
		if not await _advance(4, secs):
			break
		await get_tree().create_timer(secs).timeout
	if is_inside_tree():
		playing = false
		_time_left()

func toggle_play() -> void:
	if playing:
		playing = false
		_time_left()
	else:
		_run(100000)

func _faster() -> void:
	_speed = (_speed + 1) % SPEEDS.size()
	_rate.text = "×%d" % int(SPEEDS[_speed])

func decide() -> void:
	playing = false
	while is_inside_tree() and _loading:
		await get_tree().process_frame
	if not is_inside_tree() or not command:
		return
	playing = true
	_time_left()
	while playing and scene.active and _left_hours() > 0:
		if not await _advance(24, 0.22):
			break
		await get_tree().create_timer(0.24).timeout
		if not is_inside_tree():
			return
	var done := playing
	playing = false
	_time_left()
	if scene.active and done:
		say(Kit.t("ui.battle.week_done_long"))

func _finish(fought: bool) -> void:
	cancel()
	field.live = false
	if command:
		_play.text = Kit.t("ui.battle.play")
		for b in _buttons.values():
			b.disabled = true
		_rest.text = Kit.t("ui.battle.over")
		for b in _foot.get_children():
			if b is Button and b != _foot.get_child(-1):
				b.disabled = true
	if _summary:
		_summary.queue_free()
	_summary = Summary.create(scene, mine, _left_side(), fought and field.visible)
	_summary.leave.connect(close)
	_summary.look.connect(func() -> void:
		field.live = true
		_summary.queue_free()
		_summary = null)
	add_child(_summary)

func _on_turn(_s: int) -> void:
	if is_inside_tree() and not scene.is_empty() and scene.active and scene.has("units"):
		await _load(1.0)

func close() -> void:
	playing = false
	if _dirty:
		Game.refresh()
	closed.emit()

func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventKey:
		if e.pressed and not e.echo:
			_key(e)
		get_viewport().set_input_as_handled()

func _key(e: InputEventKey) -> void:
	if e.keycode == KEY_ESCAPE:
		if field.order != "" or _retreating:
			cancel()
		elif not field.selected.is_empty():
			field.select([])
		else:
			close()
	elif scene.is_empty() or not field.visible:
		return
	elif e.keycode == KEY_SPACE and command:
		toggle_play()
	elif e.keycode == KEY_F:
		field.fit()
	elif e.keycode in [KEY_EQUAL, KEY_PLUS, KEY_KP_ADD]:
		field.magnify(1.25)
	elif e.keycode in [KEY_MINUS, KEY_KP_SUBTRACT]:
		field.magnify(0.8)
	elif e.keycode >= KEY_1 and e.keycode < KEY_1 + ORDERS.size():
		var o: String = ORDERS[e.keycode - KEY_1]
		if _buttons.has(o) and not _buttons[o].disabled:
			_press(o)
