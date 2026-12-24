class_name Medal
extends Button

var _name := ""
var _hot := false
static var _art := {}

static func create(name: String) -> Medal:
	var m := Medal.new()
	m._name = name
	m.toggle_mode = true
	m.custom_minimum_size = Vector2(84, 63)
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		m.add_theme_stylebox_override(st, Look.empty())
	m.mouse_entered.connect(func() -> void:
		m._hot = true
		m.queue_redraw())
	m.mouse_exited.connect(func() -> void:
		m._hot = false
		m.queue_redraw())
	Look.dressed.connect(m.queue_redraw)
	m.toggled.connect(func(_on: bool) -> void: m.queue_redraw())
	return m

func mark(on: bool) -> void:
	set_pressed_no_signal(on)
	queue_redraw()

func _draw() -> void:
	var k := clampf(size.y / 63.0, 0.6, 1.0)
	draw_texture_rect(Look.art("medal_on" if button_pressed else "medal_hover" if _hot else "medal"), Rect2(size.x / 2 - 24 * k, 0, 48 * k, 48 * k), false)
	draw_texture_rect(_keep("res://assets/icons/%s.svg" % _name), Rect2(size.x / 2 - 13.5 * k, 10.5 * k, 27 * k, 27 * k), false, Look.IVORY if button_pressed or _hot else Color(Look.IVORY, 0.85))
	var fit := 14 if k > 0.9 else 12
	while fit > 10 and Look.caps.get_string_size(text_of(), HORIZONTAL_ALIGNMENT_LEFT, -1, fit).x > size.x - 6:
		fit -= 1
	draw_string(Look.caps, Vector2(0, 59 * k), text_of(), HORIZONTAL_ALIGNMENT_CENTER, size.x, fit, Look.BRASS if button_pressed or _hot else Look.IVORY_DIM)

static func _keep(path: String) -> Texture2D:
	if not _art.has(path):
		_art[path] = load(path)
	return _art[path]

func text_of() -> String:
	return Kit.t("panel." + _name)
