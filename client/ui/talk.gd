class_name Talk
extends VBoxContainer

const LEAST := 190.0
const KINDS := ["file", "study", "report", "bill", "warning", "figure"]
var person := ""
var _lines := VBoxContainer.new()
var _side := VBoxContainer.new()
var _scroll: ScrollContainer
var _input := TextEdit.new()
var _send: Button
var _hints := HFlowContainer.new()
var _ruled := Kit.dim(Kit.t("talk.rules"), 13)
var _things := []
var _most := 0
var _laid: Array[String] = []
var _open_kind := ""
var _table := Kit.col(6)
var _name := ""
var _heard: VBoxContainer

static func create(p: String, lay := "") -> Talk:
	var t := Talk.new()
	t.person = p
	if lay != "":
		t._laid.append(lay)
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
	_ruled.visible = false
	talk.add_child(_ruled)
	_scroll = Kit.scroll(_lines)
	_scroll.size_flags_vertical = Control.SIZE_FILL
	_lines.minimum_size_changed.connect(_grow)
	talk.add_child(_scroll)
	talk.add_child(_hints)
	talk.add_child(_table)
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
	if not is_inside_tree():
		return
	_input.grab_focus()
	if Asking.talk.running:
		_follow()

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
	_name = str(p.name)
	_side.add_child(Posts.face(p, 250, Office.skin if p.get("country") != null and int(p.country) == Game.me() else ""))
	_side.add_child(Kit.para(p.name, 24, Look.TEXT, Look.serif_bold))
	_side.add_child(Kit.para(p.position, 15, Look.TEXT_DIM))
	_side.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.opinion"), 15)), Kit.signed_bar(p.opinion, 100), Kit.number(Kit.signed(p.opinion), Kit.opinion_color(p.opinion))]))
	for l in r.result.lines:
		_bubble(l.text, l.player, l.get("parts", []))
		if not l.get("laid", []).is_empty():
			_lines.add_child(_evidence(l.laid))
	for i in r.result.pending.size():
		_lines.add_child(_deal(r.result.pending[i], i, r.result.talk))
	for s in r.result.suggestions:
		_hints.add_child(Kit.button(Kit.t("talk.hint." + s.id), func() -> void:
			_input.text = s.text
			_input.grab_focus()))
	_things = r.result.get("table", [])
	_most = int(r.result.get("table_most", 0))
	_laid = _laid.filter(func(id: String) -> bool: return _things.any(func(x: Dictionary) -> bool: return x.id == id))
	_set_table()
	_down()

func _evidence(list: Array) -> Control:
	var l := Kit.para(Kit.t("talk.laid") + " " + ", ".join(list.map(func(x: Dictionary) -> String: return str(x.title))), 14, Look.TEXT_DIM)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return l

func _set_table() -> void:
	_fill_table()
	_grow()

func _fill_table() -> void:
	Kit.clear(_table)
	if _things.is_empty():
		return
	var kinds := Kit.flow([Kit.text(Kit.t("talk.table"), 15, Look.TEXT, Look.ui_bold)], 8)
	kinds.mouse_filter = Control.MOUSE_FILTER_PASS
	kinds.tooltip_text = Kit.t("talk.table.about")
	for k: String in KINDS:
		var n := _things.filter(func(x: Dictionary) -> bool: return x.kind == k).size()
		if n > 0:
			kinds.add_child(Kit.button("%s (%d)" % [Kit.t("talk.table." + k), n], _turn.bind(k), _open_kind == k))
	_table.add_child(kinds)
	for id in _laid:
		var x: Dictionary = _things.filter(func(y: Dictionary) -> bool: return y.id == id)[0]
		_table.add_child(_item(x, true))
	if _open_kind == "":
		return
	var list := Kit.col(6)
	if _laid.size() >= _most:
		list.add_child(Kit.para(Kit.t("talk.table.full", {"n": _most}), 14, Look.AMBER))
	else:
		for x: Dictionary in _things:
			if x.kind == _open_kind and not _laid.has(str(x.id)):
				list.add_child(_item(x, false))
	var s := Kit.scroll(list)
	s.size_flags_vertical = Control.SIZE_FILL
	s.custom_minimum_size.y = minf(list.get_combined_minimum_size().y + 6.0, 230.0)
	_table.add_child(s)

func _item(x: Dictionary, on: bool) -> Control:
	var words := Kit.col(-1)
	words.add_child(Kit.para(Poster.capital(str(x.title)), 15, Look.TEXT, Look.ui_bold if on else Look.ui))
	words.add_child(Kit.para(str(x.effect), 13, Look.TEXT_DIM))
	return Kit.row([Kit.wide(words), Kit.button(Kit.t("talk.table.take" if on else "talk.table"), _lay.bind(str(x.id), not on))], 12)

func _turn(k: String) -> void:
	_open_kind = "" if _open_kind == k else k
	_set_table()

func _lay(id: String, on: bool) -> void:
	if on:
		_laid.append(id)
	else:
		_laid.erase(id)
	_open_kind = ""
	_set_table()

func _grow() -> void:
	_scroll.custom_minimum_size.y = clampf(_lines.get_combined_minimum_size().y + 6.0, LEAST, maxf(LEAST, get_viewport_rect().size.y - 420.0 - _table.get_combined_minimum_size().y))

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
		box.add_child(Kit.flow([Kit.text(Kit.t("talk.rests_on"), 13, Look.TEXT_DIM)] + topics.keys().map(func(t: String) -> Control: return CardBody.link(I18n.t("metric." + t) if I18n.has("metric." + t) else Kit.t("talk.figure." + t.get_slice("/", 0)), t, "", 13)), 8))
	return box

func _bubble(s: String, mine: bool, parts := []) -> void:
	if parts.is_empty():
		_lines.add_child(_spoken(s, mine))
		return
	var l: Control = Kit.para(s, 16, Look.SAID_TEXT if mine else Look.TEXT, Look.ui if mine else Look.serif) if parts.is_empty() else _said(parts)
	var c := Kit.wide(Kit.card(l, Look.SAID if mine else Look.HEARD), 4.0)
	_lines.add_child(Kit.row([Kit.fill(), c] if mine else [c, Kit.fill()]))

func _answer(parts: Array) -> Control:
	return Kit.row([Kit.wide(Kit.card(_said(parts), Look.HEARD), 4.0), Kit.fill()])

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
	if s == "" and _laid.is_empty() or _send.disabled or Asking.talk.running:
		return
	_input.text = ""
	if not _laid.is_empty():
		_lines.add_child(_evidence(_things.filter(func(x: Dictionary) -> bool: return _laid.has(str(x.id)))))
	_send_off({"person": person, "text": s, "laid": _laid.duplicate()}, _name)
	_follow()

static func _send_off(what: Dictionary, name: String) -> void:
	var r: Dictionary = await Asking.talk.ask("talk.send", what, what.person, what.text)
	Game.refresh()
	if Asking.talk.kept.get("seen", false) or Asking.stopped(r):
		return
	Game.notice.emit(Kit.t("asking.talk.ready", {"name": name}) if r.ok else str(r.error), not r.ok)

func _follow() -> void:
	var a := Asking.talk
	_send.disabled = true
	var mine := a.key == person
	_heard = Kit.col(8)
	if mine and a.said != "":
		_heard.add_child(_spoken(a.said, true))
	var words := Kit.col(8)
	_heard.add_child(words)
	if not mine:
		_heard.add_child(Kit.dim(Kit.t("asking.talk.other"), 15))
	_heard.add_child(AskingLine.of(a))
	_lines.add_child(_heard)
	_down()
	var hear := func() -> void:
		if not is_inside_tree() or not mine:
			return
		Kit.clear(words)
		if not a.parts.is_empty():
			words.add_child(_answer(a.parts))
		_down()
	hear.call()
	a.changed.connect(hear)
	_heard.tree_exiting.connect(func() -> void:
		if a.changed.is_connected(hear):
			a.changed.disconnect(hear))
	var r: Dictionary = await a.done
	if not is_inside_tree():
		return
	_send.disabled = false
	if mine:
		a.kept = {"seen": true}
		_finish(r, a.said)
	elif is_instance_valid(_heard):
		_heard.queue_free()

func _finish(r: Dictionary, s: String) -> void:
	if not r.ok:
		await _load()
		if not is_inside_tree():
			return
		if _input.text == "":
			_input.text = s
		if not Asking.stopped(r):
			Game.notice.emit(r.error, true)
		return
	_laid.clear()
	if r.result is Dictionary and r.result.get("note") != null:
		Game.notice.emit(Kit.t("talk.no_model") + " " + I18n.error(str(r.result.note)), true)
	await _load()
	if is_inside_tree() and r.result is Dictionary:
		if str(r.result.get("by", "")) == "rules" and r.result.get("note") == null:
			_ruled.visible = true
		for x in r.result.get("refused", []):
			_lines.add_child(Kit.para(Kit.t("talk.refused", {"what": str(x.summary), "why": I18n.error(str(x.why))}), 14, Look.AMBER))
		_down()
