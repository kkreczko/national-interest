extends Node

signal dressed
const SKINS := ["gilded", "marble", "tent", "cell"]

var INK: Color
var PAPER: Color
var PAPER_DIM: Color
var DESK_DEEP: Color
var SEA: Color
var SEA_DEEP: Color

var TEXT: Color
var TEXT_DIM: Color
var SHEET: Color
var CARD: Color
var RULE: Color
var EDGE: Color

var RED: Color
var GREEN: Color
var AMBER: Color
var BLUE: Color

var NIGHT: Color
var NIGHT_RULE: Color
var IVORY: Color
var IVORY_DIM: Color
var BRASS: Color
var BRIGHT_RED: Color
var BRIGHT_GREEN: Color

var HOT: Color
var TAB: Color
var OVER: Color
var SAID: Color
var SAID_TEXT: Color
var HEARD: Color
var WARNED: Color
var SHADE: Color
var PALE := Color(0.95, 0.93, 0.88)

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
var hero: Font
var theme: Theme
var _plates := {}
var _worn := []
var _art := {}
var skin := ""
var look := ""
var plain := false
var form := {}
var land := {}
var _sizes := {}
var _fills := {}

func _init() -> void:
	look = Looks.chosen()
	plain = look != ""
	form = Looks.FORMS[look]
	land = Looks.MAPS.get(look, {})
	_sizes = Looks.SIZES.get(look, {})
	for k: String in Looks.TONES[look]:
		set(k, Color(Looks.TONES[look][k]))
	var strong: Dictionary = Looks.FILLS.get(look, {})
	for k: String in strong:
		_fills[get(k)] = Color(strong[k])

func _ready() -> void:
	var faces: Dictionary = Looks.FACES[look]
	for k: String in faces:
		if faces[k] is Array:
			set(k, _face(faces[k]))
	for k: String in faces:
		if faces[k] is String:
			set(k, get(faces[k]))
	theme = _build()
	get_tree().root.theme = theme

func _face(spec: Array) -> Font:
	var base: Font = load("res://assets/fonts/" + str(spec[0]))
	if spec.size() == 1:
		return base
	var f := FontVariation.new()
	f.base_font = base
	if spec[1] is Dictionary:
		f.opentype_features = spec[1]
	else:
		f.variation_opentype = {"wght": spec[1]}
	if spec.size() > 2:
		f.spacing_top = spec[2][0]
		f.spacing_bottom = spec[2][1]
	if str(spec[0]).begins_with("Barlow"):
		f.spacing_space = 1
	return f

func sized(n: int) -> int:
	return int(_sizes.get(str(n), n))

func scale(role: String, n: int) -> int:
	return int(_sizes.get(role, n))

func fill(c: Color) -> Color:
	return _fills.get(c, c)

func camp(ours: bool) -> Color:
	if look == "d":
		return Color(Looks.SERIES.d[3]) if ours else fill(RED)
	return BLUE if ours else RED

func colours(table: Dictionary, name := "") -> PackedColorArray:
	var out := PackedColorArray()
	for c: String in (table[look] if name == "" else table[look][name]):
		out.append(Color(c))
	return out

func domain(key: String) -> Array:
	return Looks.DOMAINS[Looks.ROOMS.get(key, "record")].map(func(c: String) -> Color: return Color(c))

func flat(name: String, pad_x := -1.0, pad_y := -1.0) -> StyleBoxFlat:
	var spec: Array = Looks.PLATES[look][name if Looks.PLATES[look].has(name) else Looks.ALIAS[name]]
	var s := box(Color(spec[0]), Color.TRANSPARENT, spec[3])
	s.border_color = Color(spec[1])
	s.border_width_left = spec[2][0]
	s.border_width_top = spec[2][1]
	s.border_width_right = spec[2][2]
	s.border_width_bottom = spec[2][3]
	var pads: Array = spec[4] if spec.size() > 4 else [pad_x, pad_y]
	s.content_margin_left = pads[0]
	s.content_margin_right = pads[0]
	s.content_margin_top = pads[1]
	s.content_margin_bottom = pads[1]
	return s

func over(s: StyleBoxTexture, name: String) -> StyleBox:
	if not plain:
		return hang(s, name)
	var f := flat(name)
	for side: Side in [SIDE_LEFT, SIDE_TOP, SIDE_RIGHT, SIDE_BOTTOM]:
		f.set_content_margin(side, maxf(s.get_content_margin(side), 0.0) if Looks.PLATES[look][name].size() < 5 else 0.0)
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

func plate(name: String, pad_x := 14.0, pad_y := 6.0, edge := 14.0) -> StyleBox:
	var key := "%s/%s/%s/%s" % [name, pad_x, pad_y, edge]
	if _plates.has(key):
		return _plates[key]
	if plain:
		_plates[key] = flat(name, pad_x, pad_y)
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
	name = Looks.ALIAS.get(name, name)
	if plain and not _art.has(name):
		var im := Image.create_empty(8, 8, false, Image.FORMAT_RGBA8)
		im.fill(Color(Looks.PLATES[look].get(name, ["00000000"])[0]))
		_art[name] = ImageTexture.create_from_image(im)
	if not _art.has(name):
		_art[name] = load("res://assets/ui/%s%s.png" % [skin + "/" if skin != "" else "", name])
	return _art[name]

func hang(s: StyleBoxTexture, name: String) -> StyleBoxTexture:
	s.texture = art(name)
	_worn.append([weakref(s), name])
	return s

func wear(name: String) -> void:
	if plain or name == skin or name != "" and not SKINS.has(name):
		return
	skin = name
	_art.clear()
	_worn = _worn.filter(func(x: Array) -> bool: return x[0].get_ref() != null)
	for x in _worn:
		x[0].get_ref().texture = art(x[1])
	dressed.emit()

func contrast(a: Color, b: Color) -> float:
	var x := a.srgb_to_linear().get_luminance() + 0.05
	var y := b.srgb_to_linear().get_luminance() + 0.05
	return maxf(x, y) / minf(x, y)

func lift(c: Color, ground: Color, least := 3.2) -> Color:
	var out := c
	for i in 12:
		if contrast(out, ground) >= least:
			break
		out = Color.from_ok_hsl(c.ok_hsl_h, c.ok_hsl_s, minf(out.ok_hsl_l + 0.05, 0.95))
	return out

func empty(pad := 0.0) -> StyleBoxEmpty:
	var s := StyleBoxEmpty.new()
	s.set_content_margin_all(pad)
	return s

func thread(state: String) -> StyleBox:
	if form.link == 0:
		return empty()
	var s := box(Color.TRANSPARENT, Color.TRANSPARENT, 0, 0)
	s.border_color = RULE if state == "normal" else TEXT
	s.border_width_bottom = form.link
	return s

func reach(list: Array) -> float:
	if not plain:
		return 1.0
	var most := 0.0
	for x in list:
		most = maxf(most, absf(float(x.value)))
	for step: float in [0.05, 0.1, 0.2, 0.5]:
		if most <= step:
			return 1.0 / step
	return 1.0

func paint_head(head: Control, tone: Color) -> void:
	for c in head.get_children():
		if c is Label:
			c.add_theme_color_override("font_color", tone)
			c.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		else:
			for k in ["icon_normal_color", "icon_hover_color", "icon_pressed_color"]:
				c.add_theme_color_override(k, tone)

func icon(name: String) -> Texture2D:
	if look == "d" and Sign.shapes().has(name):
		return Sign.texture(name, 64)
	return load("res://assets/icons/%s.svg" % name)

func flag(iso2: String) -> Texture2D:
	var p := "res://assets/flags/%s.png" % iso2.to_lower()
	return load(p) if ResourceLoader.exists(p) else null

func score(x: float) -> Color:
	if plain:
		return TEXT if absf(x) < 0.2 else GREEN if x > 0 else RED
	return TEXT_DIM.lerp(GREEN if x > 0 else RED, clampf(absf(x) * 1.6, 0, 1))

func score_night(x: float) -> Color:
	if plain:
		return IVORY if absf(x) < 0.3 else BRIGHT_GREEN if x > 0 else BRIGHT_RED
	return IVORY.lerp(BRIGHT_GREEN if x > 0 else BRIGHT_RED, clampf(absf(x) * 1.4, 0, 1))

func dress(b: Button, kind: String) -> void:
	var set: Array = {
		"primary": ["primary", "primary_hover", "button_down", IVORY],
		"seal": ["seal", "seal_hover", "seal", IVORY],
		"night": ["dark_button", "dark_hover", "dark_hover", IVORY],
	}[kind]
	var words: Color = OVER if plain and kind != "night" else set[3]
	var off := kind == "primary" or plain
	b.add_theme_stylebox_override("normal", plate(set[0]))
	b.add_theme_stylebox_override("hover", plate(set[1]))
	b.add_theme_stylebox_override("pressed", plate(set[2]))
	b.add_theme_stylebox_override("disabled", plate("button_off" if off else "dark_button"))
	for c in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
		b.add_theme_color_override(c, words)
	b.add_theme_color_override("font_disabled_color", TEXT_DIM if off else IVORY_DIM)

func _build() -> Theme:
	var t := Theme.new()
	t.default_font = ui
	t.default_font_size = scale("17", 17)
	t.set_color("font_color", "Label", TEXT)
	t.set_stylebox("panel", "PanelContainer", plate("sheet", 26, 22, 44))
	t.set_stylebox("panel", "Panel", plate("sheet", 26, 22, 44))
	t.set_stylebox("panel", "TooltipPanel", plate("dark", 16, 12))
	t.set_color("font_color", "TooltipLabel", IVORY)
	for kind in ["Button", "OptionButton", "MenuButton", "CheckBox", "CheckButton"]:
		t.set_font("font", kind, ui_medium)
		t.set_color("font_color", kind, TEXT)
		t.set_color("font_focus_color", kind, TEXT)
		t.set_color("font_hover_color", kind, HOT)
		t.set_color("font_pressed_color", kind, OVER)
		t.set_color("font_hover_pressed_color", kind, OVER)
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
		t.set_color("font_hover_pressed_color", kind, HOT)
		for i in ["checkbox_unchecked_color", "checkbox_checked_color"]:
			t.set_color(i, kind, TEXT)
	t.set_color("button_unchecked_color", "CheckButton", TEXT_DIM)
	if look == "d":
		for s: Array in [["unchecked", false], ["checked", true]]:
			t.set_icon(s[0], "CheckButton", _switch(s[1]))
			t.set_icon(s[0] + "_disabled", "CheckButton", _switch(s[1]))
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
		t.set_color("caret_color", kind, HOT)
		t.set_color("selection_color", kind, Color(BLUE, 0.35))
		t.set_color("font_placeholder_color", kind, Color(TEXT_DIM, 0.75))
	t.set_stylebox("panel", "PopupMenu", plate("card", 10, 8))
	t.set_stylebox("hover", "PopupMenu", box(TEXT, Color.TRANSPARENT, 0, 4))
	t.set_color("font_color", "PopupMenu", TEXT)
	t.set_color("font_hover_color", "PopupMenu", OVER)
	t.set_constant("v_separation", "PopupMenu", 8)
	t.set_stylebox("panel", "PopupPanel", plate("card", 10, 8))
	t.set_stylebox("panel", "ItemList", plate("field", 6, 6, 8))
	t.set_stylebox("focus", "ItemList", empty())
	t.set_stylebox("hovered", "ItemList", box(Color(BLUE, 0.16), Color.TRANSPARENT, 0, 4))
	t.set_stylebox("selected", "ItemList", box(TEXT, Color.TRANSPARENT, 0, 4))
	t.set_stylebox("selected_focus", "ItemList", box(TEXT, Color.TRANSPARENT, 0, 4))
	t.set_color("font_color", "ItemList", TEXT)
	t.set_color("font_hovered_color", "ItemList", HOT)
	t.set_color("font_selected_color", "ItemList", OVER)
	for kind in ["VScrollBar", "HScrollBar"]:
		t.set_stylebox("scroll", kind, box(Color(RULE, 0.25), Color.TRANSPARENT, 0, 3))
		t.set_stylebox("grabber", kind, box(RULE, Color.TRANSPARENT, 0, 3))
		t.set_stylebox("grabber_highlight", kind, box(TEXT_DIM, Color.TRANSPARENT, 0, 3))
		t.set_stylebox("grabber_pressed", kind, box(TEXT, Color.TRANSPARENT, 0, 3))
	t.set_stylebox("slider", "HSlider", box(RULE, Color.TRANSPARENT, 0, 2))
	t.set_stylebox("grabber_area", "HSlider", box(TEXT, Color.TRANSPARENT, 0, 2))
	t.set_stylebox("grabber_area_highlight", "HSlider", box(HOT, Color.TRANSPARENT, 0, 2))
	var knob := GradientTexture2D.new()
	knob.width = 11
	knob.height = 22
	knob.gradient = Gradient.new()
	knob.gradient.colors = PackedColorArray([TEXT, TEXT])
	var hot: GradientTexture2D = knob.duplicate()
	hot.gradient = Gradient.new()
	hot.gradient.colors = PackedColorArray([HOT, HOT])
	t.set_icon("grabber", "HSlider", knob)
	t.set_icon("grabber_highlight", "HSlider", hot)
	return t

func _switch(on: bool) -> ImageTexture:
	var body := '<rect x="1.5" y="3.5" width="35" height="17" rx="8.5" fill="%s" stroke="#fff" stroke-width="2"/><circle cx="%s" cy="12" r="5" fill="%s"/>'
	var svg := '<svg xmlns="http://www.w3.org/2000/svg" width="38" height="24">' + body % (["#fff", "28", "#17130f"] if on else ["none", "10", "#fff"]) + "</svg>"
	var image := Image.new()
	image.load_svg_from_string(svg, 2.0)
	var icon := ImageTexture.create_from_image(image)
	icon.set_size_override(Vector2i(38, 24))
	return icon
