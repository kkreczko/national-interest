class_name Hud
extends Control

const RAIL := ["cabinet", "economy", "budget", "law", "society", "people", "intel", "foreign", "military", "press", "chronicle"]
const LAYERS := ["political", "relations", "approval", "mood", "unrest", "radicalism", "population", "gdp", "growth", "inflation", "unemployment", "transport", "power", "digital", "housing", "price", "stock", "stability", "shadow", "press_freedom", "damage"]
const RAIL_W := 138.0
const DRAWER_W := 600.0
var _top := HBoxContainer.new()
var _figures := HBoxContainer.new()
var _drawer := PanelContainer.new()
var _panel: PanelBase
var _name := ""
var _buttons := {}
var _progress := Bar.new()
var _turn := Button.new()
var _legend := VBoxContainer.new()
var _good := OptionButton.new()
var _tip := PanelContainer.new()
var _title := HBoxContainer.new()

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_build_top()
	_build_rail()
	_build_drawer()
	_build_layers()
	Game.refreshed.connect(_refresh)
	Game.focus_changed.connect(func(_c: int) -> void: _refresh())
	Game.turn_progress.connect(func(done: int, total: int) -> void:
		_progress.visible = true
		_progress.value = float(done) / maxf(total, 1))
	Game.turn_finished.connect(func(_s: int) -> void: _progress.visible = false)
	Game.selected.connect(_on_selected)
	_refresh()

func _bar_box() -> StyleBoxFlat:
	var s := Look.box(Look.DESK, Color.TRANSPARENT, 0, 0)
	s.border_color = Look.DESK_LINE
	s.border_width_bottom = 1
	s.content_margin_left = 14
	s.content_margin_right = 10
	return s

func _build_top() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	p.custom_minimum_size.y = 56
	p.add_theme_stylebox_override("panel", _bar_box())
	_top.add_theme_constant_override("separation", 20)
	p.add_child(_top)
	add_child(p)
	_title.add_theme_constant_override("separation", 10)
	_top.add_child(_title)
	_figures.add_theme_constant_override("separation", 22)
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
	length.tooltip_text = Kit.t("ui.turn.about")
	length.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_top.add_child(length)
	_turn.add_theme_stylebox_override("normal", Look.box(Look.CINNABAR.darkened(0.12), Look.CINNABAR, 3, 9))
	_turn.add_theme_stylebox_override("hover", Look.box(Look.CINNABAR, Look.CHALK, 3, 9))
	_turn.add_theme_stylebox_override("disabled", Look.box(Look.DESK_DEEP, Look.DESK_LINE, 3, 9))
	_turn.custom_minimum_size.x = 170
	_turn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_turn.pressed.connect(func() -> void:
		await Game.end_turn()
		_turn_state())
	_top.add_child(_turn)
	var m := Kit.button("≡", func() -> void: Game.open_panel.emit("menu", {}))
	m.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_top.add_child(m)
	_progress.color = Look.OCHRE
	_progress.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	_progress.offset_top = 56
	_progress.offset_bottom = 60
	_progress.visible = Game.busy
	add_child(_progress)

func _build_rail() -> void:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.box(Look.DESK, Color.TRANSPARENT, 0, 8))
	p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	p.offset_top = 56
	p.offset_right = RAIL_W
	var c := VBoxContainer.new()
	c.add_theme_constant_override("separation", 2)
	var items: Array = RAIL.duplicate()
	if Game.mode() != "play":
		items.append("tools")
	for name in items:
		var b := Button.new()
		b.text = Kit.t("panel." + name)
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.toggle_mode = true
		b.add_theme_font_override("font", Look.condensed_bold)
		b.add_theme_font_size_override("font_size", 18)
		b.add_theme_stylebox_override("normal", Look.box(Color.TRANSPARENT, Color.TRANSPARENT, 3, 7))
		b.add_theme_stylebox_override("hover", Look.box(Look.DESK.lightened(0.09), Color.TRANSPARENT, 3, 7))
		b.add_theme_stylebox_override("pressed", Look.box(Look.STEEL.darkened(0.2), Color.TRANSPARENT, 3, 7))
		b.pressed.connect(func() -> void: toggle(name))
		_buttons[name] = b
		c.add_child(b)
	p.add_child(c)
	add_child(p)

func _build_drawer() -> void:
	_drawer.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	_drawer.offset_left = RAIL_W
	_drawer.offset_right = RAIL_W + DRAWER_W
	_drawer.offset_top = 56
	_drawer.offset_bottom = 0
	var s := Look.box(Color(Look.DESK, 0.97), Color.TRANSPARENT, 0, 16)
	s.border_color = Look.DESK_LINE
	s.border_width_left = 1
	s.border_width_right = 1
	_drawer.add_theme_stylebox_override("panel", s)
	_drawer.visible = false
	add_child(_drawer)

func _build_layers() -> void:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.box(Color(Look.DESK, 0.94), Look.DESK_LINE, 4, 10))
	p.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT)
	p.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	p.grow_vertical = Control.GROW_DIRECTION_BEGIN
	p.offset_right = -14
	p.offset_bottom = -14
	p.custom_minimum_size.x = 250
	var c := Kit.col(6)
	var o := OptionButton.new()
	for l in LAYERS:
		o.add_item(Kit.t("layer." + l))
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
	p.add_child(c)
	add_child(p)

func _draw_legend() -> void:
	Kit.clear(_legend)
	await get_tree().create_timer(0.3).timeout
	if not is_inside_tree():
		return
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
		_legend.add_child(Kit.row([Kit.text(str(l.get("low", "")), 13, Look.CHALK_DIM), Kit.fill(), Kit.text(str(l.get("high", "")), 13, Look.CHALK_DIM)]))

func _turn_state() -> void:
	_turn.disabled = Game.busy
	_turn.text = Kit.t("ui.counting") if Game.busy else Kit.t("ui.end_turn")

func _refresh() -> void:
	if not Game.has_game():
		return
	_turn_state()
	var c := Game.me()
	Kit.clear(_title)
	_title.add_child(Panels.swatch(c, 34))
	var names := Kit.col(-2)
	var n := Kit.link(Game.country_name(c), func() -> void: Game.open_panel.emit("country", {"country": c}), 18)
	n.add_theme_font_override("font", Look.serif_bold)
	names.add_child(n)
	names.add_child(Kit.text(I18n.date(Game.date()) + ("" if Game.mode() == "play" else " · " + Kit.t("mode." + Game.mode())), 14, Look.CHALK_DIM))
	names.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_title.add_child(names)
	var r: Dictionary = await Net.ask("world.country", {"country": c})
	if not r.ok or not is_inside_tree():
		return
	Kit.clear(_figures)
	var x: Dictionary = r.result
	var m: Dictionary = x.macro
	var cur: String = x.currency.code
	if x.has("treasury"):
		_figure("treasury", I18n.money(x.treasury, cur), Look.CHALK if x.treasury > 0 else Look.CINNABAR.lightened(0.2), "", "budget")
	var balance: float = (m.revenue - m.spending) / maxf(m.gdp, 1e-9)
	_figure("balance", Kit.signed(balance) + "%", Look.score(balance * 25), "", "budget")
	_figure("growth", Kit.signed(m.growth) + "%", Look.score(m.growth * 20), "growth", "economy")
	_figure("inflation", I18n.percent(m.inflation), Look.score(-(m.inflation - 0.03) * 12), "inflation", "economy")
	_figure("unemployment", I18n.percent(m.unemployment), Look.score(-(m.unemployment - 0.06) * 12), "unemployment", "economy")
	_figure("approval", I18n.percent(x.politics.approval, 0), Look.score(x.politics.approval * 2 - 1), "approval", "society")
	_figure("stability", I18n.percent(x.politics.stability, 0), Look.score(x.politics.stability * 2 - 1), "stability", "cabinet")
	if x.politics.has("capital"):
		_figure("capital", "%s (+%s)" % [I18n.num(x.politics.capital, 0), I18n.num(x.politics.capital_gain, 1)], Look.OCHRE.lightened(0.2), "", "law")
	if x.has("services"):
		_figure("covert", I18n.num(x.services.points, 0), Look.STEEL.lightened(0.4), "", "intel")
	if _panel and _drawer.visible:
		_panel.reload()

func _figure(key: String, value: String, color: Color, metric: String, panel: String) -> void:
	var b := FigureButton.new()
	b.metric = metric
	b.key = key
	b.add_child(Kit.number(value, color, 19))
	var l := Kit.text(Kit.t("top." + key), 12, Look.CHALK_DIM)
	b.add_child(l)
	b.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			open(panel))
	_figures.add_child(b)

func is_open() -> bool:
	return _drawer.visible

func close() -> void:
	_drawer.visible = false
	_mark("")

func _mark(name: String) -> void:
	for k in _buttons:
		_buttons[k].set_pressed_no_signal(k == name)

func toggle(name: String) -> void:
	if name == "press":
		_mark("")
		close()
		Game.open_panel.emit("press", {})
	elif _drawer.visible and _name == name and not _panel.args.has("person"):
		close()
	else:
		open(name)

func open(name: String, a := {}) -> void:
	if _panel:
		_panel = null
	Kit.clear(_drawer)
	var path := "res://ui/panels/%s.gd" % name
	if not ResourceLoader.exists(path):
		return
	_name = name
	_panel = load(path).new()
	_panel.args = a
	_panel.tab = a.get("tab", "")
	var c := Kit.col(10)
	var t := Kit.text(_panel.title(), 25, Look.CHALK, Look.serif_bold)
	c.add_child(Kit.row([Kit.wide(t), Kit.button("×", close)]))
	c.add_child(_panel)
	_drawer.add_child(c)
	_drawer.visible = true
	_mark(name)

func _on_selected(entity: String) -> void:
	if entity.begins_with("region:"):
		open("region", {"region": int(entity.get_slice(":", 1))})
	elif entity.begins_with("country:"):
		open("country", {"country": int(entity.get_slice(":", 1))})
	elif _name in ["region", "country"]:
		close()
