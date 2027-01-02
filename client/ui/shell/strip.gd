class_name Strip
extends Control

const TALL := 62.0
const SIGNED := 1500.0
const FIELD := 196.0
const SMALL := 46.0
const ROOM := 190.0
const FIGURES := [["treasury", "coins", "budget"], ["balance", "scales", "budget"], ["growth", "growth", "economy"], ["inflation", "price", "economy"], ["unemployment", "jobless", "economy"], ["approval", "hand", "society"], ["stability", "pillar", "cabinet"], ["capital", "stamp", "law"]]
var home := 340.0
var _seal := PanelContainer.new()
var _name := HBoxContainer.new()
var _row := HBoxContainer.new()
var _side := HBoxContainer.new()
var alerts := Alerts.new()
var _seek := Seek.new()

class Seek extends Button:
	func _init() -> void:
		focus_mode = Control.FOCUS_NONE
		mouse_default_cursor_shape = Control.CURSOR_IBEAM
		custom_minimum_size = Vector2(FIELD, 38)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		for st in ["normal", "hover", "pressed"]:
			var s := Look.box(Look.SHEET if st == "normal" else Look.CARD, Look.NIGHT_RULE, 0, 0)
			s.set_border_width_all(2)
			add_theme_stylebox_override(st, s)

	func _draw() -> void:
		var base := size.y * 0.5 + 5.5
		if size.x < FIELD:
			Sign.put(self, "find", Vector2((size.x - 22.0) * 0.5, (size.y - 22.0) * 0.5), 22.0, Look.TEXT)
			return
		Sign.put(self, "find", Vector2(10, (size.y - 20.0) * 0.5), 20.0, Look.TEXT)
		draw_string(Look.ui, Vector2(38, base), Kit.t("find.field"), HORIZONTAL_ALIGNMENT_LEFT, size.x - 100.0, 15, Look.TEXT)
		draw_string(Look.ui, Vector2(0, base), "Ctrl K", HORIZONTAL_ALIGNMENT_RIGHT, size.x - 10.0, 13, Look.TEXT_DIM)

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_seal.add_theme_stylebox_override("panel", _box(Look.TEXT, 16))
	_name.add_theme_constant_override("separation", 14)
	_seal.add_child(_name)
	_seal.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	add_child(_seal)
	_row.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_row.add_theme_constant_override("separation", 0)
	add_child(_row)
	_side.set_anchors_and_offsets_preset(Control.PRESET_RIGHT_WIDE)
	_side.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_side.add_theme_constant_override("separation", 8)
	_side.add_child(alerts)
	_seek.pressed.connect(func() -> void: Game.open_panel.emit("find", {}))
	_side.add_child(Cards.tell(_seek, "own.find", {"kind": "term", "name": Kit.t("find.field"), "about": Kit.t("find.about")}))
	_side.add_child(_menu())
	add_child(_side)
	alerts.minimum_size_changed.connect(func() -> void: fit.call_deferred(home))
	_row.minimum_size_changed.connect(func() -> void: fit.call_deferred(home))
	fit(home)

func _menu() -> Button:
	var menu := Button.new()
	menu.custom_minimum_size = Vector2(58, TALL)
	menu.focus_mode = Control.FOCUS_NONE
	for st in ["normal", "hover", "pressed"]:
		menu.add_theme_stylebox_override(st, Look.box(Look.CARD if st != "normal" else Color.TRANSPARENT, Color.TRANSPARENT, 0, 0))
	var mark := Sign.of("menu", 24)
	mark.position = Vector2(17, (TALL - 24.0) * 0.5)
	menu.add_child(mark)
	menu.pressed.connect(func() -> void: Game.open_panel.emit("menu", {}))
	return Cards.skip(menu)

static func _box(c: Color, pad: float) -> StyleBoxFlat:
	var s := Look.box(c, Color.TRANSPARENT, 0, 0)
	s.content_margin_left = pad
	s.content_margin_right = pad
	return s

func fit(wide: float) -> void:
	home = wide
	_seal.offset_right = wide
	_row.offset_left = wide + 22.0
	var free := size.x - _row.offset_left - 66.0
	for s: Sign in _row.find_children("*", "Sign", true, false):
		if s.has_meta("figure"):
			s.visible = free >= SIGNED
	var left := free - _row.get_combined_minimum_size().x - 20.0
	_seek.custom_minimum_size.x = FIELD if left >= FIELD + ROOM else SMALL
	alerts.fit(left - _seek.custom_minimum_size.x - 8.0)
	_row.offset_right = -_side.get_combined_minimum_size().x - 8.0

func find_right() -> float:
	return _side.position.x + _seek.position.x + _seek.size.x

func show_country(c: int) -> void:
	Kit.clear(_name)
	var f := Panels.swatch(c, 46)
	f.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var frame := PanelContainer.new()
	frame.add_theme_stylebox_override("panel", Look.box(Look.OVER, Color.TRANSPARENT, 0, 2))
	frame.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	frame.add_child(f)
	_name.add_child(frame)
	var words := Kit.col(-3)
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var n := Kit.link(Game.country_name(c), func() -> void: Game.open_panel.emit("country", {"country": c}), 23)
	n.add_theme_font_override("font", Look.hero)
	for st in ["normal", "hover", "pressed"]:
		n.add_theme_stylebox_override(st, Look.empty())
	for k in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
		n.add_theme_color_override(k, Look.OVER)
	Cards.attach(n, "country:%d" % c)
	words.add_child(n)
	words.add_child(Kit.text(I18n.date(Game.date()) + ("" if Game.mode() == "play" else ", " + Kit.t("mode." + Game.mode())), 15, Look.OVER, Look.ui_medium))
	_name.add_child(words)

func fill(x: Dictionary, c: int, go: Callable) -> void:
	Kit.clear(_row)
	var m: Dictionary = x.macro
	var balance: float = (m.revenue - m.spending) / maxf(m.gdp, 1e-9)
	var p: Dictionary = x.politics
	var said := {
		"balance": [Kit.signed(balance) + "%", balance, 1], "growth": [Kit.signed(m.growth) + "%", float(m.growth), 1], "inflation": [I18n.percent(m.inflation), float(m.inflation), -1],
		"unemployment": [I18n.percent(m.unemployment), float(m.unemployment), -1], "approval": [I18n.percent(p.approval, 0), float(p.approval), 1], "stability": [I18n.percent(p.stability, 0), float(p.stability), 1],
	}
	if x.has("treasury"):
		said.treasury = [I18n.local(x.treasury, c).trim_suffix(" " + str(Game.defs.countries[c].currency.code)), float(x.treasury), 1]
	if p.has("capital"):
		said.capital = [I18n.num(p.capital, 0), float(p.capital), 1]
	for f: Array in FIGURES:
		if not said.has(f[0]):
			continue
		var s: Array = said[f[0]]
		Trend.note("top." + f[0], s[1])
		_row.add_child(_figure(f, s, go))
		_row.add_child(Kit.fill())
	fit.call_deferred(home)

func _figure(f: Array, s: Array, go: Callable) -> Control:
	var words := Kit.col(-3)
	var value := Kit.text(str(s[0]), Look.scale("figure", 22), Look.TEXT, Look.ui_bold)
	words.add_child(Kit.row([value, Trend.arrow(Trend.way("top." + str(f[0]), {"treasury": absf(s[1]) * 0.005, "approval": 0.005, "stability": 0.005, "capital": 0.5}.get(f[0], 0.0005)), int(s[2]))], 7))
	words.add_child(Kit.text(Kit.t("shell.top." + str(f[0]), {"coin": Game.defs.countries[Game.me()].currency.code}), 13, Look.TEXT_DIM))
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	words.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var mark := Sign.of(str(f[1]), 28, Look.TEXT)
	mark.set_meta("figure", true)
	var r := Kit.row([mark, words], 8)
	r.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	r.size_flags_vertical = Control.SIZE_EXPAND_FILL
	r.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	r.mouse_filter = Control.MOUSE_FILTER_STOP
	for c: Control in r.find_children("*", "Control", true, false):
		c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	Cards.attach(r, "balance_gdp" if f[0] == "balance" else str(f[0]))
	r.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			go.call(str(f[2])))
	return r
