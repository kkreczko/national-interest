class_name Hud
extends Control

const RAIL := ["cabinet", "economy", "exchange", "budget", "law", "powers", "society", "people", "intel", "foreign", "military", "tech", "climate", "interest", "press", "chronicle"]
const LAYERS := ["political", "war", "relations", "approval", "mood", "unrest", "radicalism", "population", "gdp", "growth", "inflation", "unemployment", "borders", "transport", "power", "digital", "amenity", "housing", "price", "stock", "stability", "shadow", "press_freedom", "damage", "faith_practice", "faith_tension", "epidemic", "flight", "refugees", "climate_temp", "climate_temp_anomaly", "climate_rain", "climate_rain_anomaly", "climate_soil", "climate_drought", "climate_crops", "climate_river", "climate_hazard", "climate_warning"]
const RAIL_W := 84.0
const DRAWER_W := 640.0
const WIDE := {"economy": 800.0, "exchange": 860.0, "interest": 760.0, "law": 780.0, "tools": 800.0}
const TOP_H := 72.0
const CLEAR := 620.0
const CLEAR_WINGED := 460.0
var _top := HBoxContainer.new()
var _figures := HBoxContainer.new()
var _zone := Control.new()
var _edge := ColorRect.new()
var _row := HBoxContainer.new()
var _drawers: Array[Drawer] = []
var _panel: PanelBase
var _buttons := {}
var _progress := Bar.new()
var _turn := Button.new()
var _legend := VBoxContainer.new()
var _good := OptionButton.new()
var _layers: Control
var _tip := PanelContainer.new()
var _title := HBoxContainer.new()
var god: GodBar
var inbox := Inbox.new()

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_build_band()
	_zone.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_zone)
	Screen.frame(_zone)
	_build_top()
	_build_rail()
	_row.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	_row.offset_left = RAIL_W
	_row.offset_top = TOP_H
	_row.add_theme_constant_override("separation", 0)
	_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_zone.add_child(_row)
	_row.add_to_group(Toasts.SOLID)
	_build_layers()
	_build_alert()
	if Game.mode() != "play":
		god = GodBar.new()
		god.beside = _layers
		_zone.add_child(god)
	Game.refreshed.connect(_refresh)
	Game.focus_changed.connect(func(_c: int) -> void: _refresh())
	Game.answers_awaited.connect(func(_n: int) -> void: turn_state())
	Game.turn_progress.connect(func(done: int, total: int) -> void:
		_progress.visible = true
		_progress.value = float(done) / maxf(total, 1))
	Game.turn_finished.connect(func(_s: int) -> void: _progress.visible = false)
	Game.selected.connect(_on_selected)
	Screen.changed.connect(_settle)
	_settle()
	_refresh()

func _bar_box() -> StyleBox:
	var s := StyleBoxTexture.new()
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.texture_margin_bottom = 8
	s.content_margin_left = 14
	s.content_margin_right = 14
	s.content_margin_bottom = 7
	return Look.over(s, "band")

func _build_band() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	p.custom_minimum_size.y = TOP_H
	p.add_theme_stylebox_override("panel", _bar_box())
	add_child(p)

func _build_top() -> void:
	var p := MarginContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	p.custom_minimum_size.y = TOP_H
	for side: Array in [["margin_left", 14], ["margin_right", 14], ["margin_bottom", 7]]:
		p.add_theme_constant_override(side[0], side[1])
	_top.add_theme_constant_override("separation", 24)
	p.add_child(_top)
	_zone.add_child(p)
	_title.add_theme_constant_override("separation", 10)
	_top.add_child(_title)
	_figures.add_theme_constant_override("separation", 24)
	_top.add_child(_figures)
	_top.add_child(Kit.fill())
	var length := OptionButton.new()
	var options := [1, 3, 6, 12]
	for m in options:
		length.add_item(Kit.t("ui.turn.%d" % m))
	for x in Game.status.meta.players:
		if int(x.id) == Game.player:
			length.select(maxi(options.find(int(x.turn_months)), 0))
	length.item_selected.connect(func(i: int) -> void:
		await Net.ask("game.settings", {"turn_months": options[i]})
		Game.refresh())
	Look.dress(length, "night")
	Cards.attach(length, "turn")
	length.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_top.add_child(length)
	Look.dress(_turn, "seal")
	_turn.add_theme_font_override("font", Look.caps_bold)
	_turn.add_theme_font_size_override("font_size", Look.sized(21))
	_turn.custom_minimum_size = Vector2(190, 46)
	_turn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_turn.pressed.connect(func() -> void:
		if Game.awaited > 0:
			Net.ask("minds.hurry")
		else:
			Game.open_panel.emit("end_turn", {}))
	_top.add_child(_turn)
	var m := Kit.cross(func() -> void: Game.open_panel.emit("menu", {}))
	m.icon = Look.icon("menu")
	m.add_theme_color_override("icon_normal_color", Look.IVORY)
	m.add_theme_color_override("icon_hover_color", Look.BRASS)
	_top.add_child(m)
	_progress.color = Look.BRASS
	_progress.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	_progress.offset_top = TOP_H - 5
	_progress.offset_bottom = TOP_H
	_progress.visible = Game.busy
	add_child(_progress)

func _build_rail() -> void:
	var p := PanelContainer.new()
	var back := StyleBoxTexture.new()
	back.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	back.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	back.content_margin_top = 8
	p.add_theme_stylebox_override("panel", Look.over(back, "rail"))
	p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	p.offset_top = TOP_H
	p.offset_right = RAIL_W
	var c := VBoxContainer.new()
	c.add_theme_constant_override("separation", 0)
	var items: Array = RAIL.duplicate()
	if Game.mode() != "play":
		items.append("tools")
	for name in items:
		var b := Medal.create(name)
		b.pressed.connect(func() -> void: toggle(name))
		_buttons[name] = b
		c.add_child(b)
	p.add_child(c)
	p.add_to_group(Toasts.SOLID)
	_zone.add_child(p)
	_edge.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	_edge.offset_left = -2
	_edge.offset_top = TOP_H - 2
	_edge.color = Look.BRASS
	_edge.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_zone.add_child(_edge)
	resized.connect(_fit_rail)
	_fit_rail()

func _fit_rail() -> void:
	var h := clampf(floorf((size.y - TOP_H - 12.0) / maxf(1.0, _buttons.size())), 40.0, 63.0)
	for b in _buttons.values():
		b.custom_minimum_size = Vector2(RAIL_W, h)
		b.queue_redraw()

func _build_layers() -> void:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.plate("card", 14, 12))
	p.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT)
	p.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	p.grow_vertical = Control.GROW_DIRECTION_BEGIN
	p.offset_right = -14
	p.offset_bottom = -14
	p.custom_minimum_size.x = 250
	var c := Kit.col(6)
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
		_good.visible = l in ["price", "stock"]
		Game.show_layer(l, {"good": goods[_good.selected][0]} if _good.visible else {})
	o.item_selected.connect(func(_i: int) -> void: send.call())
	_good.item_selected.connect(func(_i: int) -> void: send.call())
	Game.layer_changed.connect(func(l: String, a: Dictionary) -> void:
		o.select(LAYERS.find(l))
		_good.visible = a.has("good")
		_draw_legend())
	c.add_child(o)
	c.add_child(_good)
	c.add_child(_legend)
	_layers = p
	p.add_child(c)
	p.add_to_group(Toasts.SOLID)
	_zone.add_child(p)

func _build_alert() -> void:
	var a := VBoxContainer.new()
	a.add_theme_constant_override("separation", 8)
	a.mouse_filter = Control.MOUSE_FILTER_IGNORE
	a.add_child(inbox)
	a.add_to_group(Toasts.SOLID)
	a.add_to_group(Toasts.WINDOW)
	a.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT)
	a.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	a.offset_top = TOP_H + 14
	a.offset_right = -14
	_zone.add_child(a)

func _draw_legend() -> void:
	for m in get_tree().get_nodes_in_group("map"):
		if m.has_signal("legend_changed") and not m.legend_changed.is_connected(_fill_legend):
			m.legend_changed.connect(_fill_legend)
	_fill_legend()

func _fill_legend() -> void:
	Kit.clear(_legend)
	for m in get_tree().get_nodes_in_group("map"):
		if not m.has_method("legend"):
			continue
		var l: Dictionary = m.legend()
		if not l.has("colors") or l.colors.is_empty():
			continue
		var g := GradientTexture1D.new()
		g.gradient = Gradient.new()
		g.gradient.colors = PackedColorArray(l.colors)
		var at := PackedFloat32Array()
		for i in l.colors.size():
			at.append(float(i) / maxf(l.colors.size() - 1, 1))
		g.gradient.offsets = at
		var t := TextureRect.new()
		t.texture = g
		t.stretch_mode = TextureRect.STRETCH_SCALE
		t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		t.custom_minimum_size = Vector2(220, 10)
		_legend.add_child(t)
		_legend.add_child(Kit.row([Kit.text(str(l.get("low", "")), 13, Look.TEXT_DIM), Kit.fill(), Kit.text(str(l.get("high", "")), 13, Look.TEXT_DIM)]))
		for x: Array in l.get("marks", []):
			var spot := ColorRect.new()
			spot.color = x[0]
			spot.custom_minimum_size = Vector2(14, 14)
			spot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			_legend.add_child(Kit.row([spot, Kit.text(x[1], 13, Look.TEXT_DIM)], 6))

func turn_state() -> void:
	var asks := Game.busy and Game.awaited > 0
	_turn.disabled = Game.busy and not asks
	_turn.tooltip_text = Kit.t("minds.wait.stop.about") if asks else ""
	_turn.text = Kit.t("minds.wait.stop", {"n": I18n.num(Game.awaited, 0)}) if asks else Kit.t("ui.counting") if Game.busy else Kit.t("ui.end_turn")

func _refresh() -> void:
	if not Game.has_game():
		return
	turn_state()
	var c := Game.me()
	Kit.clear(_title)
	_title.add_child(Panels.swatch(c, 58))
	var names := Kit.col(-2)
	var n := Kit.link(Game.country_name(c), func() -> void: Game.open_panel.emit("country", {"country": c}), 23)
	n.add_theme_font_override("font", Look.caps_bold)
	n.add_theme_color_override("font_color", Look.IVORY)
	n.add_theme_color_override("font_hover_color", Look.BRASS)
	Cards.attach(n, "country:%d" % c)
	names.add_child(n)
	names.add_child(Kit.text(I18n.date(Game.date()) + ("" if Game.mode() == "play" else " · " + Kit.t("mode." + Game.mode())), 16, Look.BRASS, Look.caps))
	names.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_title.add_child(names)
	var worn: Dictionary = await Net.ask("people.skin", {"country": c})
	if worn.ok and is_inside_tree():
		Look.wear(str(worn.result.skin))
	var r: Dictionary = await Net.ask("world.country", {"country": c})
	if not r.ok or not is_inside_tree():
		return
	Kit.clear(_figures)
	var x: Dictionary = r.result
	var m: Dictionary = x.macro
	if x.has("treasury"):
		_figure("treasury", I18n.local(x.treasury, c), Look.IVORY if x.treasury > 0 else Look.BRIGHT_RED, "budget")
	var balance: float = (m.revenue - m.spending) / maxf(m.gdp, 1e-9)
	_figure("balance", Kit.signed(balance) + "%", Look.score_night(balance * 25), "budget")
	_figure("growth", Kit.signed(m.growth) + "%", Look.score_night(m.growth * 20), "economy")
	_figure("inflation", I18n.percent(m.inflation), Look.score_night(-(m.inflation - 0.03) * 12), "economy")
	_figure("unemployment", I18n.percent(m.unemployment), Look.score_night(-(m.unemployment - 0.06) * 12), "economy")
	_figure("approval", I18n.percent(x.politics.approval, 0), Look.score_night(x.politics.approval * 2 - 1), "society")
	_figure("stability", I18n.percent(x.politics.stability, 0), Look.score_night(x.politics.stability * 2 - 1), "cabinet")
	if x.politics.has("capital"):
		_figure("capital", "%s (+%s)" % [I18n.num(x.politics.capital, 0), I18n.num(x.politics.capital_gain, 1)], Look.BRASS, "law")
	if x.has("services"):
		_figure("covert", I18n.num(x.services.points, 0), Look.IVORY, "intel")
	for d in _drawers:
		d.panel.reload()

func _figure(key: String, value: String, color: Color, panel: String) -> void:
	var b := FigureButton.create("balance_gdp" if key == "balance" else key, [Kit.number(value, color, Look.scale("figure", 21)), Kit.text(Kit.t("top." + key), 14, Look.IVORY_DIM)])
	b.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			open(panel))
	_figures.add_child(b)

func is_open() -> bool:
	return not _drawers.is_empty()

func close(d: Drawer = null) -> void:
	if _drawers.is_empty():
		return
	Sound.play("ui.close")
	_drop(d if d else _latest())
	_settle()

func _latest() -> Drawer:
	for d in _drawers:
		if d.panel == _panel:
			return d
	return _drawers[-1]

func _drop(d: Drawer) -> void:
	_drawers.erase(d)
	_row.remove_child(d)
	d.queue_free()
	if d.panel == _panel:
		_panel = _drawers[-1].panel if not _drawers.is_empty() else null

func _find(name: String) -> Drawer:
	for d in _drawers:
		if d.key == name:
			return d
	return null

func room() -> float:
	return Screen.zone().size.x - RAIL_W - (CLEAR_WINGED if Screen.winged() and not god else CLEAR)

func _span(what: String) -> float:
	return _drawers.reduce(func(sum: float, d: Drawer) -> float: return sum + float(d.get(what)), 0.0)

func _settle() -> void:
	var most: int = Screen.panels if Screen.panels > 0 else 9
	while _drawers.size() > 1 and (_drawers.size() > most or _span("base") > room()):
		var last := _latest()
		var spare := _drawers.filter(func(d: Drawer) -> bool: return d != last)
		var loose := spare.filter(func(d: Drawer) -> bool: return not d.pinned)
		_drop((loose if not loose.is_empty() else spare)[0])
	var limit := Screen.zone().size.x - RAIL_W
	for d in _drawers:
		d.custom_minimum_size.x = minf(d.wide, limit)
		d.offer(most > 1 and room() >= DRAWER_W * 2.0)
	_edge.visible = Screen.winged()
	var end := RAIL_W + minf(_span("wide"), limit)
	_row.offset_right = end
	Game.covered = Screen.zone().position.x + end if is_open() else 0.0
	if god:
		god.fit(end)
	for k in _buttons:
		_buttons[k].mark(_find(k) != null)

func toggle(name: String) -> void:
	if name == "press":
		_buttons[name].mark(false)
		Game.open_panel.emit("press", {})
		return
	var d := _find(name)
	if d and not d.panel.args.has("person"):
		close(d)
	else:
		open(name)

func open(name: String, a := {}) -> void:
	if not ResourceLoader.exists("res://ui/panels/%s.gd" % name):
		return
	Sound.play("ui.open")
	var d := _find(name)
	if d:
		d.fill(a)
	else:
		d = Drawer.create(name, a, WIDE.get(name, DRAWER_W) * Look.form.across)
		d.closing.connect(func() -> void: close(d))
		d.grown.connect(_settle)
		_drawers.append(d)
		_row.add_child(d)
	_panel = d.panel
	_settle()

func _on_selected(entity: String) -> void:
	if entity.begins_with("region:"):
		open("region", {"region": int(entity.get_slice(":", 1))})
	elif entity.begins_with("country:"):
		open("country", {"country": int(entity.get_slice(":", 1))})
	else:
		for name: String in ["region", "country"]:
			if _find(name):
				close(_find(name))
