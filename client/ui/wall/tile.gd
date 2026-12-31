class_name Tile
extends Control

signal pressed(t: Tile, e: InputEventMouseButton, part: String)
const HEAD := 40.0
const SIDE := 16.0
const FOOT := 14.0
const CORNER := 24.0
const BUTTON := 28.0
const LEAST := 0.72
var spec := {}
var id := 0
var ink := Look.TEXT
var title := Kit.text("", 16, Look.TEXT, Look.ui_bold)
var value := Kit.text("", 20, Look.TEXT, Look.ui_bold)
var field := Field.new()
var lifted := false
var slim := false
var _tools := HBoxContainer.new()
var _over := false
var _corner := false

class Field extends Control:
	var inner: Control
	var down := 0.0
	var part := 1.0
	var _squeeze := 1.0
	const CLOSE := 1.2

	func _init() -> void:
		clip_contents = true
		mouse_filter = Control.MOUSE_FILTER_PASS
		resized.connect(anew)

	func put(c: Control) -> void:
		if inner and inner != c:
			remove_child(inner)
			inner.queue_free()
		inner = c
		if c.get_parent() == null:
			add_child(c)
		if not c.minimum_size_changed.is_connected(fit):
			c.minimum_size_changed.connect(fit, CONNECT_DEFERRED)
		anew()

	func _elastic() -> bool:
		return inner is Lines or inner is Steps or inner is Scatter or inner is Areas or inner is Chamber or inner.has_meta("elastic")

	func anew() -> void:
		_squeeze = 1.0
		fit()

	func fit() -> void:
		if not is_instance_valid(inner) or size.x < 4.0:
			return
		if _elastic():
			inner.custom_minimum_size = Vector2.ZERO
		var need := inner.get_combined_minimum_size()
		var plain := clampf(size.x / maxf(need.x, 1.0), Tile.LEAST, 1.0)
		_stretch(plain * _squeeze)
		var over := inner.size.y * part / maxf(size.y, 1.0)
		if over > 1.005 and _squeeze / over >= 1.0 / CLOSE and part / over >= Tile.LEAST:
			_squeeze /= over
			_stretch(plain * _squeeze)
		_shift(0.0)

	func _stretch(to: float) -> void:
		part = to
		inner.scale = Vector2(part, part)
		inner.size = Vector2(maxf(size.x / part, inner.get_combined_minimum_size().x), size.y / part)
		inner.size.y = maxf(size.y / part, inner.get_combined_minimum_size().y)

	func spare() -> float:
		return maxf(inner.size.y * part - size.y, 0.0) if is_instance_valid(inner) else 0.0

	func _shift(by: float) -> void:
		down = clampf(down + by, 0.0, spare())
		inner.position.y = -roundf(down)
		get_parent().queue_redraw()

	func _gui_input(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed and e.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN] and spare() > 1.0:
			var was := down
			_shift(-48.0 if e.button_index == MOUSE_BUTTON_WHEEL_UP else 48.0)
			if down != was:
				accept_event()

static func of(s: Dictionary) -> Tile:
	var t := Tile.new()
	t.spec = s
	t.id = int(s.id)
	return t

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	for l: Label in [title, value]:
		l.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(l)
	title.clip_text = true
	title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	add_child(field)
	_tools.add_theme_constant_override("separation", 0)
	for x: Array in [["onward", "open"], ["tools", "options"], ["close", "remove"]]:
		var b := Button.new()
		b.focus_mode = Control.FOCUS_NONE
		b.custom_minimum_size = Vector2(BUTTON, BUTTON)
		b.tooltip_text = Kit.t("wall.tile." + x[1])
		b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		for st: Array in [["normal", Look.NIGHT_RULE], ["hover", Look.TEXT], ["pressed", Look.TEXT]]:
			b.add_theme_stylebox_override(st[0], Look.box(st[1], Color.TRANSPARENT, 0, 0))
		var s := Sign.of(x[0], 14.0)
		s.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		b.add_child(s)
		b.mouse_entered.connect(func() -> void: s.set_tone(Look.OVER))
		b.mouse_exited.connect(func() -> void: s.set_tone(Look.TEXT))
		b.pressed.connect(func() -> void: pressed.emit(self, null, x[1]))
		_tools.add_child(b)
	add_child(_tools)
	_tools.visible = false
	resized.connect(_lay)
	_lay()

func say(name: String, number := "") -> void:
	title.text = str(spec.name) if str(spec.get("name", "")) != "" else name
	value.text = number
	_lay()

func set_slim(on: bool) -> void:
	if on != slim:
		slim = on
		_lay()

func put(c: Control) -> void:
	field.put(c)

func _lay() -> void:
	title.visible = not slim
	value.visible = not slim and value.text != ""
	var room := value.get_combined_minimum_size().x if value.visible else 0.0
	value.position = Vector2(size.x - SIDE - room, 9)
	value.size = Vector2(room, 26)
	title.position = Vector2(SIDE, 12)
	title.size = Vector2(maxf(size.x - SIDE * 2.0 - (room + 12.0 if room > 0.0 else 0.0), 0.0), 24)
	var top := 6.0 if slim else HEAD
	field.position = Vector2(SIDE, top)
	field.size = Vector2(maxf(size.x - SIDE * 2.0, 0.0), maxf(size.y - top - (4.0 if slim else FOOT), 0.0))
	_tools.reset_size()
	_tools.position = Vector2(size.x - _tools.size.x, 3)
	queue_redraw()

func _process(_dt: float) -> void:
	var over := is_visible_in_tree() and Rect2(Vector2.ZERO, size).has_point(get_local_mouse_position()) and _mine()
	var corner := over and _at_corner(get_local_mouse_position())
	if over != _over or corner != _corner:
		_over = over
		_corner = corner
		_tools.visible = over
		value.modulate.a = 0.0 if over else 1.0
		queue_redraw()

func _mine() -> bool:
	var n: Node = get_viewport().gui_get_hovered_control()
	while n:
		if n == self:
			return true
		n = n.get_parent()
	return false

func _at_corner(p: Vector2) -> bool:
	return p.x > size.x - CORNER and p.y > size.y - CORNER

func _get_cursor_shape(p: Vector2) -> CursorShape:
	return Control.CURSOR_FDIAGSIZE if _at_corner(p) else Control.CURSOR_MOVE if p.y < HEAD or slim else Control.CURSOR_ARROW

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
		var part := "size" if _at_corner(e.position) else "move" if e.position.y < HEAD or slim else ""
		if part != "" or not e.pressed:
			pressed.emit(self, e, part)
			accept_event()

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.CARD if lifted else Look.SHEET)
	draw_rect(Rect2(0, 0, size.x, 3), ink)
	var spare := field.spare()
	if spare > 1.0:
		var long := field.size.y
		var bar := maxf(long * long / (long + spare), 24.0)
		draw_rect(Rect2(size.x - 7.0, field.position.y, 3, long), Look.CARD)
		draw_rect(Rect2(size.x - 7.0, field.position.y + (long - bar) * field.down / spare, 3, bar), Look.RULE)
	if _over or lifted:
		var tone := Look.TEXT if _corner else Look.RULE
		var e := size - Vector2(5, 5)
		draw_rect(Rect2(e.x - 13.0, e.y - 2.0, 13, 2), tone)
		draw_rect(Rect2(e.x - 2.0, e.y - 13.0, 2, 13), tone)
