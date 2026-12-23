extends Node
## Wspólny wygląd mapy i paneli. Kolory i kroje pisma bierzemy tylko stąd.
## Pomysł: atlas gabinetowy. Morze i ramy w zgaszonym granacie, lądy jak druk offsetowy, cynober tylko dla spraw pilnych.

const INK := Color("1d2b33")        ## tekst na papierze, kontury na mapie
const PAPER := Color("e6e6dc")      ## papier dokumentów i gazety
const PAPER_DIM := Color("d3d5ca")
const DESK := Color("22323a")       ## ramy, paski, tła paneli
const DESK_DEEP := Color("16232a")
const DESK_LINE := Color("3b505a")
const CHALK := Color("e9eeec")      ## tekst na ciemnym
const CHALK_DIM := Color("a3b4b8")
const SEA := Color("7f9ea6")
const SEA_DEEP := Color("5f828d")
const CINNABAR := Color("c8452f")   ## alarm, wojna, strata
const MOSS := Color("5d8a5a")       ## poprawa, zysk
const OCHRE := Color("cf9a3a")      ## uwaga, zaznaczenie
const STEEL := Color("4f7f9b")      ## informacja, akcje

var ui: Font
var ui_medium: Font
var ui_bold: Font
var condensed: Font
var condensed_bold: Font
var serif: Font
var serif_bold: Font
var serif_italic: Font
var theme: Theme

func _ready() -> void:
	ui = load("res://assets/fonts/Barlow-Regular.ttf")
	ui_medium = load("res://assets/fonts/Barlow-Medium.ttf")
	ui_bold = load("res://assets/fonts/Barlow-SemiBold.ttf")
	condensed = load("res://assets/fonts/BarlowCondensed-Medium.ttf")
	condensed_bold = load("res://assets/fonts/BarlowCondensed-SemiBold.ttf")
	serif = _weight("Vollkorn-Variable.ttf", 400)
	serif_bold = _weight("Vollkorn-Variable.ttf", 750)
	serif_italic = _weight("Vollkorn-Italic-Variable.ttf", 400)
	theme = _build()
	get_tree().root.theme = theme

func _weight(file: String, w: int) -> Font:
	var f := FontVariation.new()
	f.base_font = load("res://assets/fonts/" + file)
	f.variation_opentype = {"wght": w}
	return f

func box(bg: Color, border := Color.TRANSPARENT, radius := 3, pad := 10) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.set_corner_radius_all(radius)
	s.set_content_margin_all(pad)
	if border.a > 0:
		s.border_color = border
		s.set_border_width_all(1)
	return s

## Kolor na skali −1..1 (źle–dobrze).
func score(x: float) -> Color:
	return CHALK_DIM.lerp(MOSS.lightened(0.25) if x > 0 else CINNABAR.lightened(0.15), clampf(absf(x), 0, 1))

func _build() -> Theme:
	var t := Theme.new()
	t.default_font = ui
	t.default_font_size = 16
	t.set_color("font_color", "Label", CHALK)
	t.set_stylebox("panel", "PanelContainer", box(DESK, DESK_LINE, 4, 12))
	t.set_stylebox("panel", "Panel", box(DESK, DESK_LINE, 4, 12))
	t.set_stylebox("panel", "TooltipPanel", box(DESK_DEEP, DESK_LINE, 3, 8))
	t.set_color("font_color", "TooltipLabel", CHALK)
	for kind in ["Button", "OptionButton", "MenuButton", "CheckBox", "CheckButton"]:
		t.set_font("font", kind, ui_medium)
		t.set_color("font_color", kind, CHALK)
		t.set_color("font_hover_color", kind, Color.WHITE)
		t.set_color("font_pressed_color", kind, Color.WHITE)
		t.set_color("font_disabled_color", kind, CHALK_DIM.darkened(0.3))
	for kind in ["Button", "OptionButton", "MenuButton"]:
		t.set_stylebox("normal", kind, box(DESK.lightened(0.07), DESK_LINE, 3, 8))
		t.set_stylebox("hover", kind, box(DESK.lightened(0.14), STEEL, 3, 8))
		t.set_stylebox("pressed", kind, box(STEEL.darkened(0.25), STEEL, 3, 8))
		t.set_stylebox("disabled", kind, box(DESK, DESK_LINE.darkened(0.2), 3, 8))
		t.set_stylebox("focus", kind, box(Color.TRANSPARENT, OCHRE, 3, 8))
	for kind in ["LineEdit", "TextEdit"]:
		t.set_stylebox("normal", kind, box(DESK_DEEP, DESK_LINE, 3, 8))
		t.set_stylebox("focus", kind, box(DESK_DEEP, OCHRE, 3, 8))
		t.set_color("font_color", kind, CHALK)
		t.set_color("font_placeholder_color", kind, CHALK_DIM.darkened(0.15))
	return t
