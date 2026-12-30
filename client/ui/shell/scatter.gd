class_name Scatter
extends Control

const FOOT := 40.0
const HEAD := 24.0
const DOT := 4.5
var dots: Array = []
var titles := ["", ""]
var say: Array = []
var line := Vector2.ZERO
var _x := [0.0, 1.0]
var _y := [0.0, 1.0]
var _left := 40.0
var _at := -1

static func of(list: Array, names: Array, words: Array, fit: Vector2, tall := 430.0) -> Scatter:
	var s := Scatter.new()
	s.dots = list
	s.titles = names
	s.say = words
	s.line = fit
	s._x = _wide(Tie.room(PackedFloat64Array(list.map(func(d: Dictionary) -> float: return d.x))))
	s._y = _wide(Tie.room(PackedFloat64Array(list.map(func(d: Dictionary) -> float: return d.y))))
	s.custom_minimum_size = Vector2(320, tall)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.mouse_filter = Control.MOUSE_FILTER_PASS
	s.mouse_exited.connect(func() -> void:
		s._at = -1
		s.queue_redraw())
	return s

static func _wide(r: Array) -> Array:
	var room := maxf(float(r[1]) - float(r[0]), 1e-6)
	return [r[0] - room * 0.04, r[1] + room * 0.04]

func beyond() -> Array:
	return dots.filter(func(d: Dictionary) -> bool: return not _in(d))

func _in(d: Dictionary) -> bool:
	return d.x >= _x[0] and d.x <= _x[1] and d.y >= _y[0] and d.y <= _y[1]

func _spot(x: float, y: float) -> Vector2:
	return Vector2(lerpf(_left, size.x - 8.0, inverse_lerp(_x[0], _x[1], x)), lerpf(size.y - FOOT, HEAD, inverse_lerp(_y[0], _y[1], y)))

func _steps(r: Array, most: int) -> Array:
	var step := Lines.round_step(r[1] - r[0], most)
	var out: Array = []
	var v := ceilf(r[0] / step) * step
	while v <= r[1]:
		out.append(0.0 if absf(v) < step * 0.01 else v)
		v += step
	return out

func _draw() -> void:
	var rows := _steps(_y, 5)
	_left = 0.0
	for v: float in rows:
		_left = maxf(_left, Look.ui.get_string_size(say[1].call(v), HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x + 10.0)
	for v: float in rows:
		var y := roundf(_spot(_x[0], v).y)
		draw_rect(Rect2(_left, y, size.x - 8.0 - _left, 1), Look.NIGHT_RULE)
		Drawn.put(self, Look.ui, Vector2(0, y + 4.5), say[1].call(v), HORIZONTAL_ALIGNMENT_RIGHT, _left - 8.0, 12, Look.TEXT_DIM)
	var floor_y := size.y - FOOT
	for v: float in _steps(_x, 5):
		var x := roundf(_spot(v, _y[0]).x)
		draw_rect(Rect2(x, HEAD, 1, floor_y - HEAD), Look.NIGHT_RULE)
		var words: String = say[0].call(v)
		var w := Look.ui.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x
		draw_string(Look.ui, Vector2(clampf(x - w * 0.5, _left, size.x - w), floor_y + 16.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
	draw_rect(Rect2(_left, floor_y, size.x - 8.0 - _left, 2), Look.TEXT)
	Drawn.put(self, Look.ui_bold, Vector2(0, 13), titles[1], HORIZONTAL_ALIGNMENT_LEFT, size.x, 14, Look.TEXT)
	Drawn.put(self, Look.ui_bold, Vector2(0, size.y - 4.0), titles[0], HORIZONTAL_ALIGNMENT_RIGHT, size.x - 8.0, 14, Look.TEXT)
	_fit()
	for i in dots.size():
		if _in(dots[i]) and int(dots[i].rank) > 0:
			_dot(dots[i], Look.TEXT if dots[i].rank == 1 else Book.ink("record").darkened(0.42))
	for d: Dictionary in dots:
		if d.rank == 0 and _in(d):
			_dot(d, Look.fill(Look.RED), DOT + 3.0)
	_names()
	if _at >= 0:
		_tell(dots[_at])

func _dot(d: Dictionary, ink: Color, wide := DOT) -> void:
	var at := _spot(d.x, d.y)
	draw_circle(at, wide + 1.5, Look.SHEET, true, -1.0, true)
	draw_circle(at, wide, ink, true, -1.0, true)

func _fit() -> void:
	var a := Vector2(_x[0], line.x * _x[0] + line.y)
	var b := Vector2(_x[1], line.x * _x[1] + line.y)
	if absf(line.x) > 1e-12:
		for k in 2:
			var e := a if k == 0 else b
			var y := clampf(e.y, _y[0], _y[1])
			e = Vector2((y - line.y) / line.x if y != e.y else e.x, y)
			if k == 0:
				a = e
			else:
				b = e
	if a.x < b.x and a.y >= _y[0] and a.y <= _y[1]:
		draw_dashed_line(_spot(a.x, a.y), _spot(b.x, b.y), Book.ink("record"), 2.0, 7.0, true, true)

func _names() -> void:
	var order := dots.filter(func(d: Dictionary) -> bool: return d.named and _in(d))
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.rank < b.rank if a.rank != b.rank else a.weight > b.weight)
	var taken: Array = []
	for d: Dictionary in order:
		var main: bool = d.rank == 0
		var font: Font = Look.ui_bold if main else Look.ui
		var px := 15 if main else 12
		var w := font.get_string_size(d.name, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x
		var at := _spot(d.x, d.y)
		for place: Vector2 in [Vector2(11.0, 5.0), Vector2(-11.0 - w, 5.0), Vector2(-w * 0.5, -11.0), Vector2(-w * 0.5, 20.0)]:
			var box := Rect2(at + place - Vector2(0, px), Vector2(w, px + 3.0))
			if box.position.x < _left or box.end.x > size.x or box.position.y < HEAD or box.end.y > size.y - FOOT:
				continue
			if taken.any(func(r: Rect2) -> bool: return r.intersects(box)):
				continue
			taken.append(box)
			draw_string_outline(font, at + place, d.name, HORIZONTAL_ALIGNMENT_LEFT, -1, px, 5, Look.SHEET)
			draw_string(font, at + place, d.name, HORIZONTAL_ALIGNMENT_LEFT, -1, px, Look.TEXT if d.rank < 2 else Look.TEXT_DIM)
			break

func _tell(d: Dictionary) -> void:
	var at := _spot(d.x, d.y)
	draw_circle(at, DOT + 4.0, Look.TEXT, false, 2.0, true)
	var words := "%s   %s   %s" % [d.name, say[0].call(d.x), say[1].call(d.y)]
	var w := Look.ui_medium.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 16.0
	var left := clampf(at.x - w * 0.5, 0.0, maxf(size.x - w, 0.0))
	var top := at.y - 36.0 if at.y > HEAD + 40.0 else at.y + 14.0
	draw_rect(Rect2(left, top, w, 22), Look.TEXT)
	draw_string(Look.ui_medium, Vector2(left + 8.0, top + 16.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.OVER)

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var best := -1
		var near := 18.0
		for i in dots.size():
			if _in(dots[i]):
				var far: float = e.position.distance_to(_spot(dots[i].x, dots[i].y))
				if far < near:
					near = far
					best = i
		if best != _at:
			_at = best
			mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if best >= 0 and int(dots[best].id) >= 0 else Control.CURSOR_ARROW
			queue_redraw()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _at >= 0 and int(dots[_at].id) >= 0:
		Game.open_panel.emit("country", {"country": dots[_at].id})

func table() -> Array:
	return [[Kit.t("shell.export.state")] + titles] + dots.map(func(d: Dictionary) -> Array: return [d.name, float(d.x), float(d.y)])
