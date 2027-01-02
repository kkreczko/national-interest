class_name Shell
extends Control

const RAIL := ["decide", "state", "law", "money", "economy", "society", "world", "force", "record", "wall"]
const LAYERS := ["political", "war", "relations", "approval", "mood", "unrest", "radicalism", "population", "gdp", "growth", "inflation", "unemployment", "borders", "transport", "power", "digital", "housing", "price", "stock", "stability", "shadow", "press_freedom", "damage", "faith_practice", "faith_tension", "epidemic", "flight", "refugees", "made", "flow_good", "flow_trade", "flow_people", "flow_refugees", "climate_temp", "climate_temp_anomaly", "climate_rain", "climate_rain_anomaly", "climate_soil", "climate_drought", "climate_crops", "climate_river", "climate_hazard", "climate_warning"]
const WIDE := {"economy": 800.0, "economy/goods": 1560.0, "economy/goods_chain": 1560.0, "exchange": 860.0, "interest": 760.0, "law": 780.0, "tools": 800.0, "guide": 1080.0, "chronicle/why": 940.0, "chronicle/chain": 1560.0}
const HEAD := 74.0
const PAGE := 664.0
const ROOMY := 1900.0
const DOCKED := 3000.0
const MAP := 240.0
const BROAD := 1500.0
const GLIDE := 0.18
const EXPLAIN := 340.0
const LEGEND := 200.0
const BESIDE := 756.0
var inbox := Desk.new()
var god: GodBar
var _zone := Control.new()
var _strip := Strip.new()
var _rail := Rail.new()
var _contents := Contents.new()
var _head := ColorRect.new()
var _place := Kit.text("", 23, Look.OVER, Look.hero)
var _title := Kit.text("", 32, Look.OVER, Look.hero)
var _close: Button
var _save := MenuButton.new()
var _pin := MenuButton.new()
var _page: Page
var _deeds := Deeds.new()
var _ends := {}
var _glide: Tween
var _desk := PanelContainer.new()
var _desk_name := Kit.text("", 23, Look.TEXT, Look.hero)
var _count := Kit.text("", 23, Look.TEXT, Look.hero)
var _lengths := HBoxContainer.new()
var _footing := Footing.new()
var _turn := Button.new()
var _turn_words := Label.new()
var _turn_until := Label.new()
var _turn_sign := Sign.of("leaf", 34, Look.OVER)
var _progress := ColorRect.new()
var _layers := PanelContainer.new()
var _good := OptionButton.new()
var _legend := VBoxContainer.new()
var _told := ColorRect.new()
var _hint := Kit.para("", 15, Look.TEXT_DIM)
var _last := {}
var _domain := ""
var _seeking := false
var covered := false
var hung := false
var walls := Walls.new()
var wall: Wall
var _tack: Tack
var _finder: Finder

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var band := ColorRect.new()
	band.color = Look.PAPER
	band.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	band.offset_bottom = Strip.TALL
	add_child(band)
	_zone.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_zone)
	Screen.frame(_zone)
	_build_desk()
	_build_layers()
	_told.color = Look.SHEET
	_hint.text = Kit.t("shell.explain")
	_hint.position = Vector2(20, HEAD + 20.0)
	_hint.size.x = EXPLAIN - 40.0
	_told.add_child(_hint)
	_zone.add_child(_told)
	_zone.add_child(_deeds)
	_deeds.turned.connect(_settle)
	_zone.add_child(_contents)
	_zone.add_child(_head)
	_zone.add_child(_rail)
	_zone.add_child(_strip)
	_head.add_child(_place)
	_head.add_child(_title)
	_close = Button.new()
	for st in ["normal", "hover", "pressed"]:
		_close.add_theme_stylebox_override(st, Look.empty())
	_close.focus_mode = Control.FOCUS_NONE
	_close.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	var x := Sign.of("close", 22, Look.OVER)
	x.position = Vector2(12, (HEAD - 42.0) * 0.5)
	_close.add_child(x)
	_close.pressed.connect(func() -> void: close())
	_head.add_child(_close)
	for m: MenuButton in [_save, _pin]:
		m.flat = true
		m.focus_mode = Control.FOCUS_NONE
		m.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		m.add_theme_font_override("font", Look.ui_medium)
		m.add_theme_font_size_override("font_size", 15)
		for st in ["normal", "hover", "pressed", "focus", "disabled", "hover_pressed"]:
			m.add_theme_stylebox_override(st, Look.empty())
		for ink in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
			m.add_theme_color_override(ink, Look.OVER)
		_head.add_child(m)
	_pin.about_to_popup.connect(_list_pins)
	_pin.get_popup().index_pressed.connect(func(i: int) -> void:
		var spec: Variant = _pin.get_popup().get_item_metadata(i)
		if spec is Dictionary:
			walls.pin(spec))
	_save.about_to_popup.connect(_offer)
	_save.get_popup().index_pressed.connect(_keep)
	_contents.chosen.connect(func(panel: String, tab: String) -> void: open(panel, {"tab": tab} if tab != "" else {}))
	_rail.chosen.connect(toggle)
	add_child(walls)
	wall = Wall.new(walls)
	wall.visible = false
	wall.closed.connect(func() -> void: hang(false))
	_zone.add_child(wall)
	_zone.move_child(wall, _told.get_index())
	_tack = Tack.new(func() -> Page: return _page if not covered else null)
	add_child(_tack)
	Game.pinned.connect(walls.pin)
	walls.read()
	for c: Control in [_rail, _contents, _head, _told, _deeds, _desk, _layers, _strip._seal, wall]:
		c.add_to_group(Toasts.SOLID)
	_desk.add_to_group(Toasts.WINDOW)
	if Game.mode() != "play":
		god = GodBar.new()
		god.beside = _layers
		_zone.add_child(god)
		god._strip.resized.connect(_settle.call_deferred)
	Game.refreshed.connect(_refresh)
	Game.focus_changed.connect(func(_c: int) -> void: _refresh())
	Game.answers_awaited.connect(func(_n: int) -> void: turn_state())
	Game.turn_progress.connect(func(done: int, total: int) -> void:
		_progress.visible = true
		_progress.anchor_right = float(done) / maxf(total, 1))
	Game.turn_finished.connect(func(_s: int) -> void: _progress.visible = false)
	Game.selected.connect(_on_selected)
	Screen.changed.connect(func() -> void:
		_settle()
		get_tree().root.propagate_call("queue_redraw"))
	inbox.changed.connect(_tell_desk)
	resized.connect(_settle)
	_settle()
	_refresh()

func _build_desk() -> void:
	var s := Look.box(Look.SHEET, Color.TRANSPARENT, 0, 0)
	_desk.add_theme_stylebox_override("panel", s)
	_zone.add_child(_desk)
	var c := Kit.col(0)
	_desk.add_child(c)
	var top := MarginContainer.new()
	for side: Array in [["margin_left", 14], ["margin_right", 14], ["margin_top", 15], ["margin_bottom", 12]]:
		top.add_theme_constant_override(side[0], side[1])
	_desk_name.text = Kit.t("shell.desk")
	top.add_child(Kit.row([Kit.wide(_desk_name), _count]))
	c.add_child(top)
	var list := Kit.scroll(inbox)
	inbox.get_parent().add_theme_constant_override("margin_right", 0)
	c.add_child(list)
	c.add_child(_footing)
	_lengths.add_theme_constant_override("separation", 0)
	c.add_child(_lengths)
	_turn.focus_mode = Control.FOCUS_NONE
	_turn.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	_turn.custom_minimum_size.y = 92
	for st: Array in [["normal", Look.TEXT], ["hover", Color("fdf8ee")], ["pressed", Color("fdf8ee")], ["disabled", Look.NIGHT_RULE]]:
		_turn.add_theme_stylebox_override(st[0], Look.box(st[1], Color.TRANSPARENT, 0, 0))
	_turn.pressed.connect(func() -> void:
		if Game.awaited > 0:
			Net.ask("minds.hurry")
		else:
			Game.open_panel.emit("end_turn", {}))
	_turn_words = Kit.text("", 23, Look.OVER, Look.hero)
	_turn_until = Kit.text("", 15, Look.OVER, Look.ui_medium)
	for l: Label in [_turn_words, _turn_until]:
		l.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
		_turn.add_child(l)
	_turn.add_child(_turn_sign)
	_progress.color = Look.TEXT_DIM
	_progress.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	_progress.offset_bottom = 8
	_progress.anchor_right = 0.0
	_progress.visible = Game.busy
	_progress.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_turn.add_child(_progress)
	c.add_child(_turn)

func _build_lengths(slim: bool) -> void:
	Kit.clear(_lengths)
	_lengths.visible = not slim and Game.mode() == "play"
	var now := Inbox.turn()
	for m: int in [1, 3, 6, 12]:
		var b := Button.new()
		b.text = Kit.t("shell.turn.%d" % m)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.focus_mode = Control.FOCUS_NONE
		b.add_theme_font_size_override("font_size", 15)
		for st: Array in [["normal", Look.CARD if m == now else Look.SHEET], ["hover", Look.NIGHT_RULE], ["pressed", Look.NIGHT_RULE]]:
			var box := Look.box(st[1], Color.TRANSPARENT, 0, 0)
			box.content_margin_top = 7
			box.content_margin_bottom = 7
			box.border_color = Look.TEXT
			box.border_width_top = 3 if m == now else 0
			b.add_theme_stylebox_override(st[0], box)
		b.add_theme_color_override("font_color", Look.TEXT if m == now else Look.TEXT_DIM)
		b.pressed.connect(func() -> void:
			await Net.ask("game.settings", {"turn_months": m})
			Game.refresh())
		Cards.attach(b, "turn")
		_lengths.add_child(b)

func _build_layers() -> void:
	var s := Look.box(Look.SHEET, Color.TRANSPARENT, 0, 0)
	s.set_content_margin_all(10)
	_layers.add_theme_stylebox_override("panel", s)
	_layers.custom_minimum_size.x = LEGEND
	var c := Kit.col(8)
	var o := OptionButton.new()
	for l in LAYERS:
		o.add_item(Kit.t("climate.layer." + l.trim_prefix("climate_") if l.begins_with("climate_") else "layer." + l))
	var goods: Array = Game.defs.goods.map(func(g: Dictionary) -> Array: return [g.id, I18n.pick(g.name)])
	goods.sort_custom(func(a: Array, b: Array) -> bool: return a[1].naturalnocasecmp_to(b[1]) < 0)
	for g in goods:
		_good.add_item(g[1])
	_good.visible = false
	var send := func() -> void:
		var l: String = LAYERS[o.selected]
		_good.visible = l in ["price", "stock", "flow_good"]
		Game.show_layer(l, {"good": goods[_good.selected][0]} if _good.visible else {})
	o.item_selected.connect(func(_i: int) -> void: send.call())
	_good.item_selected.connect(func(_i: int) -> void: send.call())
	Game.layer_changed.connect(func(l: String, a: Dictionary) -> void:
		o.select(LAYERS.find(l))
		_good.visible = a.has("good")
		if a.has("good"):
			_good.select(goods.find_custom(func(g: Array) -> bool: return g[0] == str(a.good)))
		_draw_legend())
	for x: OptionButton in [o, _good]:
		x.fit_to_longest_item = false
		x.clip_text = true
		x.custom_minimum_size.x = LEGEND - 50.0
		for st: Array in [["normal", Look.SHEET], ["hover", Look.CARD], ["pressed", Look.CARD]]:
			var box := Look.box(st[1], Color.TRANSPARENT, 0, 4)
			box.content_margin_left = 34
			x.add_theme_stylebox_override(st[0], box)
		x.add_theme_color_override("font_pressed_color", Look.TEXT)
	var mark := Sign.of("layers", 20)
	mark.position = Vector2(4, 5)
	o.add_child(mark)
	c.add_child(Kit.row([Kit.wide(o), Poster.square("wall", func() -> void: Game.pinned.emit({"kind": "map", "layer": Game.layer, "args": Game.layer_args.duplicate(), "look": "near"}))], 4))
	c.get_child(0).get_child(1).tooltip_text = Kit.t("wall.pin.map")
	for x: Control in [_good, _legend]:
		c.add_child(x)
	_layers.add_child(c)
	_zone.add_child(_layers)

func _draw_legend() -> void:
	for m in get_tree().get_nodes_in_group("map"):
		if m.has_signal("legend_changed") and not m.legend_changed.is_connected(_fill_legend):
			m.legend_changed.connect(_fill_legend)
	_fill_legend()

func _fill_legend() -> void:
	Kit.clear(_legend)
	for m in get_tree().get_nodes_in_group("map"):
		legend_into(_legend, m.legend() if m.has_method("legend") else {})
	_legend.visible = _legend.get_child_count() > 0
	_place_layers.call_deferred()

static func legend_into(box: Container, l: Dictionary, flat := false) -> void:
	if flat:
		Kit.clear(box)
	if not l.has("colors") or l.colors.is_empty():
		return
	var steps := HBoxContainer.new()
	steps.add_theme_constant_override("separation", 1)
	for color: Color in l.colors:
		var spot := ColorRect.new()
		spot.color = color
		spot.custom_minimum_size.y = 14
		steps.add_child(Kit.wide(spot))
	var low := Kit.text(str(l.get("low", "")), 13, Look.TEXT_DIM)
	var high := Kit.text(str(l.get("high", "")), 13, Look.TEXT_DIM)
	if flat:
		steps.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		steps.custom_minimum_size.x = LEGEND * 0.8
		steps.size_flags_horizontal = Control.SIZE_FILL
		box.add_child(Kit.row([low, steps, high], 8))
	else:
		box.add_child(steps)
		box.add_child(Kit.row([low, Kit.fill(), high]))
	for x: Array in l.get("marks", []):
		var spot := ColorRect.new()
		spot.color = x[0]
		spot.custom_minimum_size = Vector2(14, 14)
		spot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var r := Kit.row([spot, Kit.text(x[1], 13, Look.TEXT_DIM)], 6)
		(box.get_child(0) if flat else box).add_child(r)

func _place_layers() -> void:
	_layers.reset_size()
	_layers.position = Vector2(_desk.position.x - _layers.size.x - 14.0, _floor() - _layers.size.y - 14.0)
	Game.veil = Rect2(Screen.zone().position + _layers.position, _layers.size)

func turn_state() -> void:
	var asks := Game.busy and Game.awaited > 0
	_turn.disabled = Game.busy and not asks
	_turn.tooltip_text = Kit.t("minds.wait.stop.about") if asks else ""
	var tone := Look.TEXT if _turn.disabled else Look.OVER
	var slim: bool = inbox.slim
	_turn_words.text = Kit.t("minds.wait.stop", {"n": I18n.num(Game.awaited, 0)}) if asks else Kit.t("ui.counting") if Game.busy else Kit.t("shell.turn.short" if slim else "ui.end_turn")
	_turn_until.text = Kit.t("shell.turn.until", {"date": I18n.date(Game.date() + Inbox.turn())})
	_turn_until.visible = not slim
	_turn_words.add_theme_font_size_override("font_size", 15 if slim else 22)
	_turn_words.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER if slim else HORIZONTAL_ALIGNMENT_LEFT
	_turn_words.offset_left = 0.0 if slim else 20.0
	_turn_words.offset_top = 56.0 if slim else 18.0
	_turn_until.offset_left = 20.0
	_turn_until.offset_top = 49.0
	_turn_sign.position = Vector2((_desk.size.x - 34.0) * 0.5, 16.0) if slim else Vector2(_desk.size.x - 58.0, 29.0)
	for l: Label in [_turn_words, _turn_until]:
		l.add_theme_color_override("font_color", tone)
	_turn_sign.set_tone(tone)

func _tell_desk() -> void:
	_count.text = str(inbox.calls.size())
	_count.visible = not inbox.calls.is_empty()
	turn_state()

func _refresh() -> void:
	if not Game.has_game():
		return
	turn_state()
	var c := Game.me()
	_strip.show_country(c)
	_build_lengths(inbox.slim)
	var r: Dictionary = await Net.ask("world.country", {"country": c})
	if not r.ok or not is_inside_tree():
		return
	_strip.fill(r.result, c, func(name: String) -> void: open(name))
	if _page:
		_page.panel.reload()
	_contents.refresh()
	_explain()

func cover(on: bool) -> void:
	covered = on
	if on:
		Cards.close_all()
	else:
		_explain.call_deferred()

func _explain() -> void:
	if covered or _seeking or not _told.visible or not Cards.stack.is_empty() or _page == null:
		return
	_seeking = true
	var page := _page
	var topic := Book.topic("%s/%s" % [page.key, page.panel.tab])
	var whose := "country:%d" % (page.panel._id() if page.key == "country" else Game.me())
	var told: CardView = null
	if topic != "":
		told = await Cards.open(topic, whose)
	if told == null and page == _page and is_instance_valid(page):
		for c: Control in _leads(page.panel.body):
			if not is_instance_valid(c) or not c.is_inside_tree() or not Cards.stack.is_empty():
				break
			told = await Cards.open(str(c.get_meta("card")), Cards.subject_of(c), c.get_meta("card_params", {}))
			if told != null:
				break
	if told == null and page == _page and is_instance_valid(page) and page.panel.whole and not covered and Cards.stack.is_empty():
		await Cards.open(Book.basis("%s/%s" % [page.key, page.panel.tab]), whose)
	_seeking = false
	if covered:
		Cards.close_all()
	elif page != _page:
		_explain.call_deferred()

func _leads(body: Node) -> Array:
	var figures: Array = []
	var rest: Array = []
	for c: Control in body.find_children("*", "Control", true, false):
		if not c.has_meta("card") or not c.is_visible_in_tree():
			continue
		if c is BaseButton or c.has_meta("heading"):
			rest.append(c)
		else:
			figures.append(c)
	return (figures + rest)

func _settle() -> void:
	var z := Screen.zone().size
	var roomy := z.x >= ROOMY
	var listed := _page != null and _domain != ""
	var left := Rail.WIDE + (Contents.WIDE if listed else 0.0)
	var act := Deeds.WIDE if _page != null and _deeds.on else 0.0
	var short := _page != null and _page.wide >= BROAD and _page.wide > z.x - left - Desk.WIDE - act - MAP
	inbox.set_slim(is_open() and (not roomy or short))
	_footing.set_slim(inbox.slim)
	var desk := Desk.SLIM if inbox.slim else Desk.WIDE
	_strip.position = Vector2.ZERO
	_strip.size = Vector2(z.x, Strip.TALL)
	_strip.fit(Rail.WIDE + Contents.WIDE)
	if is_instance_valid(_finder):
		_finder.right = _strip.find_right()
	_rail.position = Vector2(0, Strip.TALL)
	_rail.size = Vector2(Rail.WIDE, z.y - Strip.TALL)
	_desk.position = Vector2(z.x - desk, Strip.TALL)
	_desk.size = Vector2(desk, z.y - Strip.TALL)
	for l: Label in [_desk_name, _count]:
		l.add_theme_font_size_override("font_size", 15 if inbox.slim else 22)
	_count.visible = not inbox.calls.is_empty()
	_contents.visible = listed
	_head.visible = _page != null
	var end := 0.0
	if _page:
		var wide := minf(_page.wide, z.x - left - desk - act - MAP)
		_head.position = Vector2(Rail.WIDE, Strip.TALL)
		_head.size = Vector2(left - Rail.WIDE + wide + act, HEAD)
		_place.position = Vector2(20, HEAD * 0.5 - _place.get_combined_minimum_size().y * 0.5 + 2.0)
		_title.position = Vector2(left - Rail.WIDE + 28.0, HEAD * 0.5 - _title.get_combined_minimum_size().y * 0.5 - 2.0)
		_close.position = Vector2(_head.size.x - 56.0, 10)
		_close.size = Vector2(46, HEAD - 20)
		_contents.position = Vector2(Rail.WIDE, Strip.TALL + HEAD)
		_contents.size = Vector2(Contents.WIDE, z.y - Strip.TALL - HEAD)
		_page.position = Vector2(left, Strip.TALL + HEAD)
		_page.custom_minimum_size.x = wide
		_page.size = Vector2(wide, z.y - Strip.TALL - HEAD)
		_deeds.position = Vector2(left + wide, Strip.TALL + HEAD)
		_deeds.size = Vector2(Deeds.WIDE, z.y - Strip.TALL - HEAD)
		end = left + wide + act
		if z.x >= DOCKED:
			_told.position = Vector2(end - 2.0, Strip.TALL + HEAD)
			_told.size = Vector2(EXPLAIN + 2.0, z.y - Strip.TALL - HEAD)
			_hint.position.y = 20.0
			end += EXPLAIN
			_head.size.x += EXPLAIN
			_close.position.x += EXPLAIN
		_put_save()
	_deeds.visible = _page != null and _deeds.on
	_told.visible = _page != null and z.x >= DOCKED
	_ends = {}
	for c: Control in [_head, _contents, _deeds, _told] + ([_page] if _page else []):
		_ends[c] = c.position.x
	_hang(end, z, desk)
	Cards.set_dock(Rect2(Screen.zone().position + _told.position, _told.size) if _told.visible else Rect2())
	Game.covered = Screen.zone().position.x + (z.x - desk if wall.visible else end) if is_open() or wall.visible else 0.0
	if god:
		god.right = z.x - desk
		god.fit(maxf(end, Rail.WIDE))
	_rail.mark(_domain, "wall" if wall.visible else "")
	turn_state()
	_build_lengths(inbox.slim)
	_shrink.call_deferred(desk)
	_window(end, z.x - desk)

func _slide() -> void:
	if not Screen.trial():
		glide()

func glide() -> void:
	if _glide:
		_glide.kill()
	_glide = create_tween()
	_glide.tween_method(_shift, 1.0, 0.0, GLIDE).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	_shift(1.0)

func _shift(part: float) -> void:
	if _page == null:
		return
	var way := _page.size.x + (Contents.WIDE if _contents.visible else 0.0) + (Deeds.WIDE if _deeds.visible else 0.0)
	for c: Control in _ends:
		c.position.x = float(_ends[c]) - part * way

func _ask_deeds() -> void:
	if _page == null:
		return
	var p := _page.panel
	_deeds.show_page("%s/%s" % [_page.key, p.tab], p)
	var asked := str(p.args.get("item", ""))
	p.args.erase("item")
	if asked != "" and asked != "motion" and not asked.contains(":"):
		Cards.close_all()
		Cards.open(asked, "country:%d" % Game.me())

func _hang(end: float, z: Vector2, desk: float) -> void:
	var from := maxf(end, Rail.WIDE)
	var on := hung and (_page == null or z.x - desk - from >= BESIDE)
	wall.position = Vector2(from, Strip.TALL)
	wall.size = Vector2(z.x - desk - from, _floor() - Strip.TALL)
	wall.visible = on
	_layers.visible = not on
	get_viewport().disable_3d = on and is_equal_approx(z.x, Screen.view().x)

func hang(on: bool) -> void:
	if on == hung and (not on or wall.visible):
		return
	Sound.play("ui.open" if on else "ui.close")
	hung = on
	_settle()
	if on and not wall.visible and _page:
		_drop()
		_domain = ""
		_settle()

func _shrink(desk: float) -> void:
	_desk.size = Vector2(desk, Screen.zone().size.y - Strip.TALL)
	_place_layers()
	turn_state()

func _floor() -> float:
	return god._strip.position.y if god else _zone.size.y

func _window(from: float, to: float) -> void:
	var z := Screen.zone()
	Game.clear = Rect2(z.position.x + maxf(from, Rail.WIDE), Strip.TALL, to - maxf(from, Rail.WIDE), _floor() - Strip.TALL)

func is_open() -> bool:
	return _page != null

func close(_which: Variant = null) -> void:
	if _page == null:
		hang(false)
		return
	Sound.play("ui.close")
	_drop()
	_domain = ""
	_settle()

func _drop() -> void:
	_zone.remove_child(_page)
	_page.queue_free()
	_page = null

func find() -> void:
	if is_instance_valid(_finder):
		_finder.close()
		return
	_finder = Finder.new()
	_finder.right = _strip.find_right()
	_zone.add_child(_finder)

func toggle(name: String) -> void:
	if name == "wall":
		hang(not wall.visible)
		return
	if name == _domain:
		close()
		return
	var d := Book.domain(name)
	if d.is_empty():
		open(name)
		return
	var last: Array = _last.get(name, [])
	if last.is_empty():
		for a: Dictionary in d.areas:
			if not a.tabs.is_empty():
				last = [a.of, a.tabs[0]]
				break
	open(last[0], {"tab": last[1]})

func _offers() -> void:
	_save.text = Kit.t("shell.export")
	_save.visible = _page != null and not Export.charts(_page.panel).is_empty()
	_pin.text = Kit.t("wall.pin")
	_pin.visible = _page != null and Excerpt.allowed(_page.panel)
	_put_save()
	_explain()

func _put_save() -> void:
	_save.size = _save.get_combined_minimum_size()
	_save.position = Vector2(_close.position.x - _save.size.x - 12.0, (HEAD - _save.size.y) * 0.5)
	_pin.size = _pin.get_combined_minimum_size()
	_pin.position = Vector2((_save.position.x if _save.visible else _close.position.x) - _pin.size.x - (22.0 if _save.visible else 12.0), _save.position.y)

func _list_pins() -> void:
	var m := _pin.get_popup()
	m.clear()
	var all := Excerpt.sections(_page.panel)
	for i in all.size():
		var s: Dictionary = all[i]
		if s.items.is_empty():
			continue
		m.add_item(s.name)
		m.set_item_metadata(m.item_count - 1, Excerpt.spec(_page.panel, i))
		var n := 0
		while Excerpt.nth(s, n) != null:
			var called := str(Excerpt.nth(s, n).get_meta("called", s.name))
			m.add_item(Kit.t("wall.pin.chart_of", {"name": called}) if called != s.name else Kit.t("wall.pin.chart") if n == 0 else Kit.t("wall.pin.chart_n", {"n": n + 1}))
			m.set_item_indent(m.item_count - 1, 2)
			m.set_item_metadata(m.item_count - 1, Excerpt.spec(_page.panel, i, n, called))
			n += 1

func _offer() -> void:
	var m := _save.get_popup()
	m.clear()
	for x: Dictionary in Export.charts(_page.panel):
		m.add_separator(x.name)
		for k: String in ["numbers", "picture"]:
			m.add_item(Kit.t("shell.export." + k))
			m.set_item_metadata(m.item_count - 1, [x, k])

func _keep(i: int) -> void:
	var x: Array = _save.get_popup().get_item_metadata(i)
	if not is_instance_valid(x[0].chart):
		return
	if x[1] == "numbers":
		Export.numbers(x[0])
	else:
		Export.picture(x[0])

func open(name: String, a := {}) -> void:
	if name == "press":
		Game.open_panel.emit("press", {})
		return
	if not ResourceLoader.exists("res://ui/panels/%s.gd" % name):
		return
	Sound.play("ui.open")
	var fresh := _page == null
	if _page:
		_drop()
	a = a.duplicate()
	var found := Book.find(name, str(a.get("tab", "")))
	_page = Page.create(name, a, WIDE.get("%s/%s" % [name, a.get("tab", "")], WIDE.get(name, PAGE)))
	_page.panel.done.connect(_ask_deeds)
	_deeds.on = Game.mode() == "play" and name != "decisions"
	_zone.add_child(_page)
	_zone.move_child(_page, _contents.get_index())
	_page.add_to_group(Toasts.SOLID)
	_page.grown.connect(_settle)
	_page.filled.connect(_offers)
	if found.is_empty():
		_domain = ""
		_title.text = _page.panel.title()
		_place.text = ""
		_head.color = Look.TEXT
	else:
		var tab: String = _page.panel.tab if _page.panel.tab != "" else found[2]
		_domain = found[0].id
		_last[_domain] = [name, tab]
		_head.color = Book.ink(_domain)
		_place.text = Kit.t("shell.domain." + _domain)
		_title.text = Kit.t("tab." + tab) if tab != "" else _page.panel.title()
		_contents.show_domain(found[0], found[1].id, name, tab)
	_settle()
	if fresh:
		_slide()
	_explain.call_deferred()

func _on_selected(entity: String) -> void:
	if entity.begins_with("region:"):
		open("region", {"region": int(entity.get_slice(":", 1))})
	elif entity.begins_with("country:"):
		open("country", {"country": int(entity.get_slice(":", 1))})
	elif _page and _page.key in ["region", "country"]:
		close()
