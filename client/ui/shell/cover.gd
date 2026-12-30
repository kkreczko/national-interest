class_name Cover
extends RefCounted

const WIDE := 496.0
const BAND := 74.0
const PAD := 28
const LINE := 46.0
const SIGNS := {"menu.play": "seat", "menu.scenarios": "globe", "menu.lessons": "student", "menu.observer": "eye", "menu.editor": "tools", "menu.load": "paper", "menu.record": "book", "ui.settings": "menu", "ui.quit": "close"}

class Frieze extends Control:
	func _init() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		custom_minimum_size.y = WIDE / Book.DOMAINS.size()

	func _draw() -> void:
		var side := size.x / Book.DOMAINS.size()
		for i in Book.DOMAINS.size():
			var d: Dictionary = Book.DOMAINS[i]
			var from := roundf(i * side)
			draw_rect(Rect2(from, 0, roundf((i + 1) * side) - from, size.y), Book.ink(d.id))
			var tall := 48.0
			Sign.put(self, d.sign, Vector2(from + (side - Sign.wide(d.sign, tall)) * 0.5, (size.y - tall) * 0.5), tall, Look.OVER)

class Line extends Button:
	var sign := ""

	func _init() -> void:
		focus_mode = Control.FOCUS_NONE
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		alignment = HORIZONTAL_ALIGNMENT_LEFT
		custom_minimum_size.y = LINE
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for st in ["normal", "hover", "pressed"]:
			var box := Look.box(Color.TRANSPARENT if st == "normal" else Look.CARD, Color.TRANSPARENT, 0, 0)
			box.content_margin_left = PAD + 52.0
			add_theme_stylebox_override(st, box)
		for c in ["font_color", "font_hover_color", "font_pressed_color"]:
			add_theme_color_override(c, Look.TEXT)
		add_theme_font_override("font", Look.hero)
		add_theme_font_size_override("font_size", 22)

	func _draw() -> void:
		Sign.put(self, sign, Vector2(PAD + 16.0 - Sign.wide(sign, 28.0) * 0.5, (size.y - 28.0) * 0.5), 28.0, Look.TEXT)

static var _shown: Menu

static func dress(menu: Menu, side: VBoxContainer) -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	p.offset_right = WIDE
	p.add_theme_stylebox_override("panel", Look.box(Look.SHEET, Color.TRANSPARENT, 0, 0))
	p.add_child(side)
	menu.add_child(p)
	_shown = menu
	side.add_theme_constant_override("separation", 0)
	var clear := func() -> void:
		var z := Screen.zone()
		Game.veil = Rect2()
		Game.clear = Rect2(z.position.x + WIDE, 0, z.size.x - WIDE, z.size.y)
	clear.call()
	menu.resized.connect(clear)
	Screen.changed.connect(clear)
	menu.tree_exiting.connect(func() -> void:
		Screen.changed.disconnect(clear)
		if _shown == menu and not Game.has_game():
			Game.clear = Rect2())

static func spread(menu: Menu, wide: float) -> void:
	for p in menu.get_children():
		if p is PanelContainer:
			p.offset_right = wide if wide > 0.0 else WIDE
			var z := Screen.zone()
			Game.clear = Rect2(z.position.x + p.offset_right, 0, z.size.x - p.offset_right, z.size.y)

static func front(side: VBoxContainer) -> VBoxContainer:
	side.add_child(Frieze.new())
	var words := _pad(26, 18)
	var c := Kit.col(8)
	var name := Kit.text("National\nInterest", 72, Look.TEXT, Look.hero)
	name.add_theme_constant_override("line_spacing", -26)
	c.add_child(name)
	c.add_child(Kit.para(Kit.t("menu.tagline"), 18, Look.TEXT_DIM))
	words.add_child(c)
	side.add_child(words)
	side.add_child(Kit.gap(8))
	return side

static func line(key: String, f: Callable) -> Button:
	var b := Line.new()
	b.sign = SIGNS[key]
	b.text = Kit.t(key)
	b.pressed.connect(f)
	Sound.mark(b, "")
	return b

static func page(side: VBoxContainer, key: String, back: Callable) -> VBoxContainer:
	var band := Button.new()
	band.focus_mode = Control.FOCUS_NONE
	band.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	band.custom_minimum_size.y = BAND
	band.tooltip_text = Kit.t("ui.back")
	for st in ["normal", "hover", "pressed"]:
		band.add_theme_stylebox_override(st, Look.box(Look.TEXT, Color.TRANSPARENT, 0, 0))
	band.pressed.connect(back)
	var arrow := Sign.of("back", 24, Look.OVER)
	arrow.position = Vector2(PAD - 4.0, (BAND - 24.0) * 0.5)
	band.add_child(arrow)
	var name := Kit.text(Kit.t(key), 32, Look.OVER, Look.hero)
	name.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	band.add_child(name)
	name.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	name.offset_left = PAD + 36.0
	side.add_child(band)
	var room := _pad(20, 24)
	room.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var c := Kit.col(10)
	c.size_flags_vertical = Control.SIZE_EXPAND_FILL
	room.add_child(c)
	side.add_child(room)
	return c

static func padded(c: Control) -> Control:
	var m := _pad(8, 24)
	m.add_child(c)
	return m

static func _pad(top: int, bottom: int) -> MarginContainer:
	var m := MarginContainer.new()
	for x: Array in [["margin_left", PAD], ["margin_right", PAD], ["margin_top", top], ["margin_bottom", bottom]]:
		m.add_theme_constant_override(x[0], x[1])
	return m
