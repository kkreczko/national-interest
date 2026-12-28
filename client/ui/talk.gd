class_name Talk
extends VBoxContainer

const LEAST := 190.0
var person := ""
var _lines := VBoxContainer.new()
var _side := VBoxContainer.new()
var _scroll: ScrollContainer
var _input := TextEdit.new()
var _send: Button
var _hints := HFlowContainer.new()
var _ruled := Kit.dim(Kit.t("talk.rules"), 13)

static func create(p: String) -> Talk:
	var t := Talk.new()
	t.person = p
	return t

func _ready() -> void:
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	_side.custom_minimum_size.x = 250
	_side.add_theme_constant_override("separation", 8)
	var talk := Kit.col(10)
	talk.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var both := Kit.row([_side, Kit.wide(talk)], 22)
	both.size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_child(both)
	_lines.add_theme_constant_override("separation", 10)
	if Look.look == "d":
		_ruled.visible = false
		talk.add_child(_ruled)
	_scroll = Kit.scroll(_lines)
	if Look.look == "d":
		_scroll.size_flags_vertical = Control.SIZE_FILL
		_lines.minimum_size_changed.connect(_grow)
	talk.add_child(_scroll)
	talk.add_child(_hints)
	_input.custom_minimum_size.y = 76
	_input.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_input.placeholder_text = Kit.t("talk.say")
	_input.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventKey and e.pressed and e.keycode == KEY_ENTER and not e.shift_pressed:
			_input.accept_event()
			_say())
	_send = Kit.button(Kit.t("talk.send"), _say, true)
	talk.add_child(Kit.row([Kit.wide(_input), _send]))
	await _load()
	if is_inside_tree():
		_input.grab_focus()

func _load() -> void:
	var r: Dictionary = await Net.ask("people.conversation", {"person": person, "country": Game.me()})
	if not is_inside_tree():
		return
	Kit.clear(_side)
	Kit.clear(_lines)
	Kit.clear(_hints)
	if not r.ok:
		_side.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	var p: Dictionary = r.result.person
	_side.add_child(Matter.photo(p, 250) if Look.look == "d" else Portrait.of(p, 250))
	_side.add_child(Kit.para(p.name, 24, Look.TEXT, Look.serif_bold))
	_side.add_child(Kit.para(p.position, 15, Look.TEXT_DIM))
	_side.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.opinion"), 15)), Kit.signed_bar(p.opinion, 100), Kit.number(Kit.signed(p.opinion), Kit.opinion_color(p.opinion))]))
	for l in r.result.lines:
		_bubble(l.text, l.player, l.get("parts", []))
	for i in r.result.pending.size():
		_lines.add_child(_deal(r.result.pending[i], i, r.result.talk))
	for s in r.result.suggestions:
		_hints.add_child(Kit.button(Kit.t("talk.hint." + s.id), func() -> void:
			_input.text = s.text
			_input.grab_focus()))
	_down()

func _grow() -> void:
	_scroll.custom_minimum_size.y = clampf(_lines.get_combined_minimum_size().y + 6.0, LEAST, get_viewport_rect().size.y - 420.0)

func _down() -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	if is_inside_tree():
		_scroll.scroll_vertical = int(_scroll.get_v_scroll_bar().max_value)

func _said(parts: Array) -> Control:
	var box := Kit.col(4)
	var topics := {}
	for p in parts:
		var view: bool = p.kind == "opinion"
		var l := Kit.para(str(p.text), 16, Look.TEXT_DIM if view else Look.TEXT, Look.serif_italic if view else Look.serif)
		if view:
			l.tooltip_text = Kit.t("talk.opinion")
			l.mouse_filter = Control.MOUSE_FILTER_PASS
		box.add_child(l)
		for t in p.topics:
			topics[t] = true
	if not topics.is_empty():
		box.add_child(Kit.flow([Kit.dim(Kit.t("talk.rests_on"), 13)] + topics.keys().map(func(t: String) -> Control: return CardBody.link(I18n.t("metric." + t) if I18n.has("metric." + t) else Kit.t("talk.figure." + t.get_slice("/", 0)), t, "", 13)), 8))
	return box

func _bubble(s: String, mine: bool, parts := []) -> void:
	if Look.look == "d" and parts.is_empty():
		_lines.add_child(_spoken(s, mine))
		return
	var l: Control = Kit.para(s, 16, Look.SAID_TEXT if mine else Look.TEXT, Look.ui if mine else Look.serif) if parts.is_empty() else _said(parts)
	var c := Kit.wide(Kit.card(l, Look.SAID if mine else Look.HEARD), 4.0)
	_lines.add_child(Kit.row([Kit.fill(), c] if mine else [c, Kit.fill()]))

func _spoken(s: String, mine: bool) -> Control:
	var l := Kit.para(s, 18, Look.SAID_TEXT if mine else Look.TEXT)
	var c := Kit.card(l, Look.SAID if mine else Look.HEARD)
	c.size_flags_horizontal = Control.SIZE_SHRINK_END if mine else Control.SIZE_SHRINK_BEGIN
	c.custom_minimum_size.x = minf(Look.ui.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x + 30.0, 560.0)
	return c

func _deal(d: Dictionary, i: int, talk: Variant) -> Control:
	var c := Kit.col(8)
	c.add_child(Kit.text(Kit.t("talk.deal") + ": " + str(d.name), 16, Look.AMBER, Look.ui_bold))
	if d.summary != null:
		c.add_child(Kit.para(str(d.summary)))
	var ok := true
	if d.preview is Dictionary and d.preview.has("error"):
		c.add_child(Kit.para(I18n.error(str(d.preview.error)), 15, Look.AMBER))
		ok = false
	elif d.preview is Dictionary and d.preview.has("cost"):
		ActionForm.fill_preview(c, d.preview)
	var buttons := Kit.row()
	if ok:
		buttons.add_child(Kit.button(Kit.t("talk.agree"), func() -> void: _decide(talk, i, false), true))
	buttons.add_child(Kit.button(Kit.t("talk.reject"), func() -> void: _decide(talk, i, true)))
	c.add_child(buttons)
	return Kit.card(c)

func _decide(talk: Variant, i: int, reject: bool) -> void:
	await Game.act("people.confirm", {"talk": int(talk), "index": i, "reject": reject})
	if is_inside_tree():
		_load()

func _say() -> void:
	var s := _input.text.strip_edges()
	if s == "" or _send.disabled:
		return
	_send.disabled = true
	_input.text = ""
	_bubble(s, true)
	var wait := Kit.dim(Kit.t("talk.thinking"), 15)
	_lines.add_child(wait)
	_down()
	var r: Dictionary = await Net.ask("talk.send", {"person": person, "text": s})
	if not is_inside_tree():
		return
	_send.disabled = false
	if not r.ok:
		wait.queue_free()
		_input.text = s
		Game.notice.emit(r.error, true)
		return
	if r.result is Dictionary and r.result.get("note") != null:
		Game.notice.emit(Kit.t("talk.no_model") + " " + I18n.error(str(r.result.note)), true)
	await _load()
	if is_inside_tree() and r.result is Dictionary:
		if str(r.result.get("by", "")) == "rules" and r.result.get("note") == null:
			if Look.look == "d":
				_ruled.visible = true
			else:
				_lines.add_child(Kit.dim(Kit.t("talk.rules"), 13))
		for x in r.result.get("refused", []):
			_lines.add_child(Kit.para(Kit.t("talk.refused", {"what": str(x.summary), "why": I18n.error(str(x.why))}), 14, Look.AMBER))
		_down()
	Game.refresh()
