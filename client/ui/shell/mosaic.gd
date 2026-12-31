class_name Mosaic
extends Control

const NAMES := 178.0
const LAST := 74.0
const FOOT := 24.0
const TALLEST := 24.0
const SHORTEST := 15.0
const WIDEST := 46.0
const NARROW := 7.0
var rows: Array = []
var start := 0
var say: Callable
var ramp := PackedColorArray()
var span := [0.0, 1.0]
var _names := NAMES
var _at := Vector2i(-1, -1)

static func of(list: Array, from: int, words: Callable, colours: PackedColorArray, low: float, high: float) -> Mosaic:
	var m := Mosaic.new()
	m.rows = list
	m.start = from
	m.say = words
	m.ramp = colours
	m.span = [low, high if high > low else low + 1e-9]
	for r: Dictionary in list:
		m._names = maxf(m._names, Look.ui.get_string_size(str(r.name), HORIZONTAL_ALIGNMENT_LEFT, -1, m._px()).x + 12.0)
	m.custom_minimum_size = Vector2(420.0, m._row() * list.size() + FOOT)
	m.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	m.mouse_filter = Control.MOUSE_FILTER_PASS
	m.mouse_exited.connect(func() -> void:
		m._at = Vector2i(-1, -1)
		m.queue_redraw())
	return m

func _row() -> float:
	return clampf(520.0 / maxf(rows.size(), 1.0), SHORTEST, TALLEST)

func _px() -> int:
	return 14 if _row() > 19.0 else 12

func _long() -> int:
	return rows[0].values.size() if not rows.is_empty() else 0

func _step() -> int:
	var n := 1
	for k: int in [1, 3, 6, 12, 24, 60]:
		n = k
		if (size.x - _names - LAST) / ceilf(float(_long()) / k) >= NARROW:
			break
	return n

func _fields() -> int:
	return ceili(float(_long()) / _step())

func _value(r: int, k: int) -> float:
	var part: Array = rows[r].values.slice(k * _step(), (k + 1) * _step()).filter(func(v: Variant) -> bool: return v != null)
	return NAN if part.is_empty() else part.reduce(func(n: float, v: float) -> float: return n + v, 0.0) / part.size()

func _wide() -> float:
	return minf((size.x - _names - LAST) / maxf(_fields(), 1.0), WIDEST)

func _field(r: int, k: int) -> Rect2:
	var wide := _wide()
	var from := Vector2(roundf(_names + k * wide), roundf(r * _row()))
	return Rect2(from, Vector2(roundf(_names + (k + 1) * wide), roundf((r + 1) * _row())) - from - Vector2.ONE)

func _colour(v: float) -> Color:
	var x := clampf(inverse_lerp(span[0], span[1], v), 0.0, 1.0) * (ramp.size() - 1)
	var i := mini(int(x), ramp.size() - 2)
	return ramp[i].lerp(ramp[i + 1], x - i)

func _draw() -> void:
	var tall := _row()
	var px := _px()
	for r in rows.size():
		var y := r * tall + tall * 0.5 + px * 0.36
		var on := r == _at.y
		draw_string(Look.ui_bold if on else Look.ui, Vector2(0, y), str(rows[r].name), HORIZONTAL_ALIGNMENT_LEFT, _names - 10.0, px, Look.TEXT)
		var last := NAN
		for k in _fields():
			var v := _value(r, k)
			var box := _field(r, k)
			draw_rect(box, Look.CARD if is_nan(v) else _colour(v))
			if on and k == _at.x:
				draw_rect(box, Look.TEXT, false, 2.0)
			last = v if not is_nan(v) else last
		if not is_nan(last):
			draw_string(Look.ui_bold, Vector2(_field(r, _fields()).position.x + 8.0, y), say.call(last), HORIZONTAL_ALIGNMENT_LEFT, LAST, px, Look.TEXT)
	_years(rows.size() * tall)
	if _at.y >= 0:
		_tell()

func _years(y: float) -> void:
	var free := 0.0
	for k in _fields():
		var month := start + k * _step()
		var x := _field(0, k).position.x
		if (k == 0 or posmod(month, 12) < _step()) and x >= free:
			var words := I18n.date(month) if _step() == 1 and _long() <= 24 else str(int(month / 12.0))
			draw_string(Look.ui, Vector2(x, y + 17.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
			free = x + Look.ui.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x + 14.0

func _tell() -> void:
	var v := _value(_at.y, _at.x)
	var from := start + _at.x * _step()
	var to := mini(from + _step(), start + _long()) - 1
	var words := "%s   %s   %s" % [rows[_at.y].name, I18n.date(from) if to <= from else "%s – %s" % [I18n.date(from), I18n.date(to)], say.call(v) if not is_nan(v) else "–"]
	var w := Look.ui_medium.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 16.0
	var box := _field(_at.y, _at.x)
	var top := box.position.y - 26.0 if box.position.y >= 26.0 else box.end.y + 4.0
	var left := clampf(box.get_center().x - w * 0.5, 0.0, maxf(size.x - w, 0.0))
	draw_rect(Rect2(left, top, w, 22), Look.TEXT)
	draw_string(Look.ui_medium, Vector2(left + 8.0, top + 16.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.OVER)

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var now := Vector2i(-1, -1)
		var r := int(e.position.y / _row())
		if r >= 0 and r < rows.size() and e.position.x >= 0.0 and e.position.y < rows.size() * _row():
			now = Vector2i(clampi(int((e.position.x - _names) / _wide()), 0, _fields() - 1), r)
		if now != _at:
			_at = now
			mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if now.y >= 0 else Control.CURSOR_ARROW
			queue_redraw()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _at.y >= 0:
		Game.open_panel.emit("region", {"region": int(rows[_at.y].region)})

func table() -> Array:
	var out: Array = [[Kit.t("shell.export.month")] + rows.map(func(r: Dictionary) -> String: return str(r.name))]
	for i in _long():
		out.append([I18n.date(start + i)] + rows.map(func(r: Dictionary) -> Variant: return r.values[i] if r.values[i] != null else ""))
	return out
