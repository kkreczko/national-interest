class_name Drawer
extends PanelContainer

signal closing
var key := ""
var panel: PanelBase
var pinned := false
var wide := 640.0
var _pin: Button
var _offered := false

static func create(name: String, a: Dictionary, across: float) -> Drawer:
	var d := Drawer.new()
	d.key = name
	d.wide = across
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
	offer(_offered)

func offer(on: bool) -> void:
	_offered = on
	_pin.visible = on
	_paint()

func _paint() -> void:
	_pin.tooltip_text = Kit.t("screen.unpin" if pinned else "screen.pin")
	_pin.add_theme_color_override("icon_normal_color", Look.RED if pinned else Look.TEXT_DIM)
