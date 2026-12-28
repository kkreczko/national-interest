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
var _back: StyleBox
var _ink := Look.TEXT
var _soft := Look.TEXT_DIM

static func create(name: String, a: Dictionary, across: float) -> Drawer:
	var d := Drawer.new()
	d.key = name
	d.base = across
	d.fill(a)
	return d

func _init() -> void:
	var s := StyleBoxTexture.new()
	s.texture_margin_right = 10
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.content_margin_left = 22
	s.content_margin_right = 20
	s.content_margin_top = 16
	s.content_margin_bottom = 14
	_back = Look.over(s, "drawer")
	add_theme_stylebox_override("panel", _back)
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
	var head := Kit.row([Kit.wide(Kit.title(panel.title())), _pin, Kit.cross(func() -> void: closing.emit())])
	if Look.form.head > 0.0:
		_sign(head)
	c.add_child(head)
	c.add_child(panel)
	add_child(c)
	panel.body.minimum_size_changed.connect(_stretch, CONNECT_DEFERRED)
	offer(_offered)

func _sign(head: Control) -> void:
	var tones := Look.domain(key)
	_ink = tones[1]
	_soft = Color(_ink, 0.7)
	_back.border_color = tones[0]
	_back.border_width_top = Look.form.head
	_back.content_margin_top = 11
	head.custom_minimum_size.y = Look.form.head - 14.0
	Look.paint_head(head, _ink)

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
	_pin.add_theme_color_override("icon_normal_color", _ink if pinned and Look.plain else Look.RED if pinned else _soft)
