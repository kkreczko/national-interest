class_name Drawer
extends PanelContainer

signal closing
signal grown
const CHROME := 58.0
const GROWTH := 160.0
var key := ""
var panel: PanelBase
var pinned := false
var base := 640.0
var wide := 640.0
var _pin: Button
var _offered := false

static func create(name: String, a: Dictionary, across: float) -> Drawer:
	var d := Drawer.new()
	d.key = name
	d.base = across
	d.fill(a)
	return d

func _init() -> void:
	var s := StyleBoxTexture.new()
	Look.hang(s, "drawer")
	s.texture_margin_right = 10
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.content_margin_left = 22
	s.content_margin_right = 20
	s.content_margin_top = 16
	s.content_margin_bottom = 14
	add_theme_stylebox_override("panel", s)
	clip_contents = true

func fill(a: Dictionary) -> void:
	Kit.clear(self)
	wide = base
	panel = load("res://ui/panels/%s.gd" % key).new()
	panel.args = a
	panel.tab = a.get("tab", "")
	_pin = Kit.cross(func() -> void:
		pinned = not pinned
		_paint())
	_pin.icon = Look.icon("pin")
	var c := Kit.col(10)
	c.add_child(Kit.row([Kit.wide(Kit.title(panel.title())), _pin, Kit.cross(func() -> void: closing.emit())]))
	c.add_child(panel)
	add_child(c)
	panel.body.minimum_size_changed.connect(_stretch, CONNECT_DEFERRED)
	offer(_offered)

func _stretch() -> void:
	if not is_instance_valid(panel):
		return
	var need := minf(ceilf(panel.body.get_combined_minimum_size().x) + CHROME, base + GROWTH)
	if need > wide:
		wide = need
		grown.emit()

func offer(on: bool) -> void:
	_offered = on
	_pin.visible = on
	_paint()

func _paint() -> void:
	_pin.tooltip_text = Kit.t("screen.unpin" if pinned else "screen.pin")
	_pin.add_theme_color_override("icon_normal_color", Look.RED if pinned else Look.TEXT_DIM)
