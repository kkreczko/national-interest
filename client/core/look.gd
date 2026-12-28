extends Node

signal dressed
const SKINS := ["gilded", "marble", "tent", "cell"]

const INK := Color("1d2b33")
const PAPER := Color("e6e6dc")
const PAPER_DIM := Color("d3d5ca")
const DESK_DEEP := Color("16232a")
const SEA := Color("7f9ea6")
const SEA_DEEP := Color("5f828d")

const TEXT := Color("1e232a")
const TEXT_DIM := Color("5d5b4c")
const SHEET := Color("d4d0bc")
const CARD := Color("c7c2ac")
const RULE := Color("8d8669")
const RED := Color("96281b")
const GREEN := Color("3d6233")
const AMBER := Color("875c0c")
const BLUE := Color("284f6b")

const NIGHT := Color("181e26")
const NIGHT_RULE := Color("3e464e")
const IVORY := Color("e8e2ce")
const IVORY_DIM := Color("a9a692")
const BRASS := Color("c79a4b")
const BRIGHT_RED := Color("e0735a")
const BRIGHT_GREEN := Color("9dbd7f")

var ui: Font
var ui_medium: Font
var ui_bold: Font
var condensed: Font
var condensed_bold: Font
var caps: Font
var caps_bold: Font
var serif: Font
var serif_bold: Font
var serif_italic: Font
var theme: Theme
var _plates := {}
var _worn := []
var _art := {}
var skin := ""

func _ready() -> void:
	ui = _figures("AlegreyaSans-Regular.ttf")
	ui_medium = _figures("AlegreyaSans-Medium.ttf")
	ui_bold = _figures("AlegreyaSans-Bold.ttf")
	condensed = ui_medium
	condensed_bold = ui_bold
	caps = load("res://assets/fonts/AlegreyaSC-Regular.ttf")
	caps_bold = load("res://assets/fonts/AlegreyaSC-Bold.ttf")
	serif = _weight("Vollkorn-Variable.ttf", 400)
	serif_bold = _weight("Vollkorn-Variable.ttf", 750)
	serif_italic = _weight("Vollkorn-Italic-Variable.ttf", 400)
	theme = _build()
	get_tree().root.theme = theme

func _figures(file: String) -> Font:
	var f := FontVariation.new()
	f.base_font = load("res://assets/fonts/" + file)
	f.opentype_features = {"lnum": 1, "tnum": 1}
	return f

func _weight(file: String, w: int) -> Font:
	var f := FontVariation.new()
	f.base_font = load("res://assets/fonts/" + file)
	f.variation_opentype = {"wght": w}
	return f

func box(bg: Color, border := Color.TRANSPARENT, radius := 0, pad := 10) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.set_corner_radius_all(radius)
	s.set_content_margin_all(pad)
	if border.a > 0:
		s.border_color = border
		s.set_border_width_all(1)
	return s

func plate(name: String, pad_x := 14.0, pad_y := 6.0, edge := 14.0) -> StyleBoxTexture:
	var key := "%s/%s/%s/%s" % [name, pad_x, pad_y, edge]
	if _plates.has(key):
		return _plates[key]
	var s := StyleBoxTexture.new()
	hang(s, name)
	s.set_texture_margin_all(edge)
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE_FIT
	s.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE_FIT
	s.content_margin_left = pad_x
	s.content_margin_right = pad_x
	s.content_margin_top = pad_y
	s.content_margin_bottom = pad_y
	_plates[key] = s
	return s

func art(name: String) -> Texture2D:
	if not _art.has(name):
		_art[name] = load("res://assets/ui/%s%s.png" % [skin + "/" if skin != "" else "", name])
	return _art[name]

func hang(s: StyleBoxTexture, name: String) -> StyleBoxTexture:
	s.texture = art(name)
	_worn.append([weakref(s), name])
	return s

func wear(name: String) -> void:
	if name == skin or name != "" and not SKINS.has(name):
		return
	skin = name
	_art.clear()
	_worn = _worn.filter(func(x: Array) -> bool: return x[0].get_ref() != null)
	for x in _worn:
		x[0].get_ref().texture = art(x[1])
	dressed.emit()

func empty(pad := 0.0) -> StyleBoxEmpty:
	var s := StyleBoxEmpty.new()
	s.set_content_margin_all(pad)
	return s

func icon(name: String) -> Texture2D:
	return load("res://assets/icons/%s.svg" % name)

func flag(iso2: String) -> Texture2D:
	var p := "res://assets/flags/%s.png" % iso2.to_lower()
	return load(p) if ResourceLoader.exists(p) else null

func score(x: float) -> Color:
	return TEXT_DIM.lerp(GREEN if x > 0 else RED, clampf(absf(x) * 1.6, 0, 1))

func score_night(x: float) -> Color:
	return IVORY.lerp(BRIGHT_GREEN if x > 0 else BRIGHT_RED, clampf(absf(x) * 1.4, 0, 1))

func dress(b: Button, kind: String) -> void:
	var set: Array = {
		"primary": ["primary", "primary_hover", "button_down", IVORY],
		"seal": ["seal", "seal_hover", "seal", IVORY],
		"night": ["dark_button", "dark_hover", "dark_hover", IVORY],
	}[kind]
	b.add_theme_stylebox_override("normal", plate(set[0]))
	b.add_theme_stylebox_override("hover", plate(set[1]))
	b.add_theme_stylebox_override("pressed", plate(set[2]))
	b.add_theme_stylebox_override("disabled", plate("dark_button" if kind != "primary" else "button_off"))
	for c in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
		b.add_theme_color_override(c, set[3])
	b.add_theme_color_override("font_disabled_color", IVORY_DIM if kind != "primary" else TEXT_DIM)

func _build() -> Theme:
	var t := Theme.new()
	t.default_font = ui
	t.default_font_size = 17
	t.set_color("font_color", "Label", TEXT)
	t.set_stylebox("panel", "PanelContainer", plate("sheet", 26, 22, 44))
	t.set_stylebox("panel", "Panel", plate("sheet", 26, 22, 44))
	t.set_stylebox("panel", "TooltipPanel", plate("dark", 16, 12))
	t.set_color("font_color", "TooltipLabel", IVORY)
	for kind in ["Button", "OptionButton", "MenuButton", "CheckBox", "CheckButton"]:
		t.set_font("font", kind, ui_medium)
		t.set_color("font_color", kind, TEXT)
		t.set_color("font_focus_color", kind, TEXT)
		t.set_color("font_hover_color", kind, RED)
		t.set_color("font_pressed_color", kind, IVORY)
		t.set_color("font_hover_pressed_color", kind, IVORY)
		t.set_color("font_disabled_color", kind, Color(TEXT_DIM, 0.6))
	for kind in ["Button", "OptionButton", "MenuButton"]:
		t.set_stylebox("normal", kind, plate("button"))
		t.set_stylebox("hover", kind, plate("button_hover"))
		t.set_stylebox("pressed", kind, plate("button_down"))
		t.set_stylebox("hover_pressed", kind, plate("button_down"))
		t.set_stylebox("disabled", kind, plate("button_off"))
		t.set_stylebox("focus", kind, empty())
	for kind in ["CheckBox", "CheckButton"]:
		for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
			t.set_stylebox(st, kind, empty(4))
		t.set_color("font_pressed_color", kind, TEXT)
		t.set_color("font_hover_pressed_color", kind, RED)
		for i in ["checkbox_unchecked_color", "checkbox_checked_color"]:
			t.set_color(i, kind, TEXT)
	t.set_color("button_unchecked_color", "CheckButton", TEXT_DIM)
	t.set_color("button_checked_color", "CheckButton", GREEN)
	t.set_constant("arrow_margin", "OptionButton", 12)
	t.set_constant("modulate_arrow", "OptionButton", 1)
	for way in ["up", "down"]:
		t.set_color(way + "_icon_modulate", "SpinBox", TEXT_DIM)
		t.set_color(way + "_hover_icon_modulate", "SpinBox", TEXT)
		t.set_color(way + "_pressed_icon_modulate", "SpinBox", RED)
		t.set_color(way + "_disabled_icon_modulate", "SpinBox", Color(TEXT_DIM, 0.4))
	for kind in ["LineEdit", "TextEdit"]:
		t.set_color("font_uneditable_color", kind, TEXT_DIM)
		t.set_color("font_readonly_color", kind, TEXT_DIM)
		t.set_stylebox("normal", kind, plate("field", 10, 7, 8))
		t.set_stylebox("read_only", kind, plate("field", 10, 7, 8))
		t.set_stylebox("focus", kind, plate("field_focus", 10, 7, 8))
		t.set_color("font_color", kind, TEXT)
		t.set_color("caret_color", kind, RED)
		t.set_color("selection_color", kind, Color(BLUE, 0.35))
		t.set_color("font_placeholder_color", kind, Color(TEXT_DIM, 0.75))
	t.set_stylebox("panel", "PopupMenu", plate("card", 10, 8))
	t.set_stylebox("hover", "PopupMenu", box(TEXT, Color.TRANSPARENT, 0, 4))
	t.set_color("font_color", "PopupMenu", TEXT)
	t.set_color("font_hover_color", "PopupMenu", IVORY)
	t.set_constant("v_separation", "PopupMenu", 8)
	t.set_stylebox("panel", "PopupPanel", plate("card", 10, 8))
	t.set_stylebox("panel", "ItemList", plate("field", 6, 6, 8))
	t.set_stylebox("focus", "ItemList", empty())
	t.set_stylebox("hovered", "ItemList", box(Color(BLUE, 0.16), Color.TRANSPARENT, 0, 4))
	t.set_stylebox("selected", "ItemList", box(TEXT, Color.TRANSPARENT, 0, 4))
	t.set_stylebox("selected_focus", "ItemList", box(TEXT, Color.TRANSPARENT, 0, 4))
	t.set_color("font_color", "ItemList", TEXT)
	t.set_color("font_hovered_color", "ItemList", RED)
	t.set_color("font_selected_color", "ItemList", IVORY)
	for kind in ["VScrollBar", "HScrollBar"]:
		t.set_stylebox("scroll", kind, box(Color(RULE, 0.25), Color.TRANSPARENT, 0, 3))
		t.set_stylebox("grabber", kind, box(RULE, Color.TRANSPARENT, 0, 3))
		t.set_stylebox("grabber_highlight", kind, box(TEXT_DIM, Color.TRANSPARENT, 0, 3))
		t.set_stylebox("grabber_pressed", kind, box(TEXT, Color.TRANSPARENT, 0, 3))
	t.set_stylebox("slider", "HSlider", box(RULE, Color.TRANSPARENT, 0, 2))
	t.set_stylebox("grabber_area", "HSlider", box(TEXT, Color.TRANSPARENT, 0, 2))
	t.set_stylebox("grabber_area_highlight", "HSlider", box(RED, Color.TRANSPARENT, 0, 2))
	var knob := GradientTexture2D.new()
	knob.width = 11
	knob.height = 22
	knob.gradient = Gradient.new()
	knob.gradient.colors = PackedColorArray([TEXT, TEXT])
	var hot: GradientTexture2D = knob.duplicate()
	hot.gradient = Gradient.new()
	hot.gradient.colors = PackedColorArray([RED, RED])
	t.set_icon("grabber", "HSlider", knob)
	t.set_icon("grabber_highlight", "HSlider", hot)
	return t
