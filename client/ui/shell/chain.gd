class_name Chain
extends Control

const ROW := 38.0
const TOP := 58.0
const HEAD := 26.0
const STEP := 24.0
const LINE := 17.0
const VALUE := 96.0
const TEXT := 15
const SMALL := 14
const LABEL := 74.0
var rows: Array = []
var since := 0
var until := 0
var say := Callable()
var pick := Callable()
var _tops := PackedFloat64Array()
var _talls := PackedFloat64Array()
var _deep := PackedInt32Array()
var _at := -1

static func of(d: Dictionary, words: Callable, go: Callable) -> Chain:
	var c := Chain.new()
	c.rows = d.rows
	c.since = int(d.since)
	c.until = int(d.until)
	c.say = words
	c.pick = go
	for r: Dictionary in c.rows:
		c._deep.append(0 if r.parent == null else c._deep[int(r.parent)] + 1)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.custom_minimum_size.x = 620.0
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.resized.connect(c._fit)
	c.mouse_exited.connect(c._over.bind(-1))
	c._fit()
	return c

func _tree() -> float:
	return clampf(size.x * 0.5, 330.0, 680.0)

func _room(i: int) -> float:
	return maxf(_tree() - _deep[i] * STEP - 18.0 - (VALUE + 26.0 if rows[i].kind != "cause" or rows[i].value != null else 14.0), 60.0)

func _words(r: Dictionary) -> String:
	var s := Poster.capital(str(r.name))
	return "%s: %s" % [I18n.date(int(r.date)), str(r.name)] if r.kind == "cause" else s

func _face(r: Dictionary) -> Font:
	return Look.ui if r.kind == "cause" else Look.ui_bold if r.kind == "figure" else Look.ui_medium

func _px(r: Dictionary) -> int:
	return 20 if r.kind == "figure" else SMALL if r.kind == "cause" else TEXT

func _lines(i: int) -> int:
	return maxi(1, roundi(_face(rows[i]).get_multiline_string_size(_words(rows[i]), HORIZONTAL_ALIGNMENT_LEFT, _room(i), _px(rows[i])).y / _face(rows[i]).get_height(_px(rows[i]))))

func _fit() -> void:
	_tops.clear()
	_talls.clear()
	var y := HEAD
	for i in rows.size():
		var tall := maxf(TOP if rows[i].kind == "figure" else ROW if rows[i].kind == "part" else 26.0, _lines(i) * LINE + 10.0)
		_tops.append(y)
		_talls.append(tall)
		y += tall
	custom_minimum_size.y = y + 6.0
	queue_redraw()

func _find(y: float) -> int:
	for i in rows.size():
		if y >= _tops[i] and y < _tops[i] + _talls[i]:
			return i
	return -1

func _opens(i: int) -> bool:
	return i >= 0 and rows[i].kind == "part" and pick.is_valid()

func _over(i: int) -> void:
	if i == _at:
		return
	_at = i
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if _opens(i) else Control.CURSOR_ARROW
	queue_redraw()

func _gui_input(e: InputEvent) -> void:
	if not e is InputEventMouse:
		return
	_over(_find(e.position.y))
	if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _opens(_at):
		accept_event()
		pick.call(rows[_at])

func _pace() -> float:
	return (size.x - _tree() - 8.0) / maxi(until - since + 1, 1)

func _x(month: int) -> float:
	return _tree() + (month - since + 0.5) * _pace()

func _axis() -> void:
	var every := 1
	while every * _pace() < LABEL and every < 12:
		every += [1, 1, 3, 3, 3, 3][mini(every - 1, 5)]
	for m in range(since, until + 1):
		if (m % 12) % every != 0:
			continue
		var x := roundf(_x(m) - _pace() * 0.5)
		draw_rect(Rect2(x, HEAD - 6.0, 1, size.y - HEAD), Look.RULE if m % 12 == 0 else Look.NIGHT_RULE)
		Drawn.put(self, Look.ui_medium if m % 12 == 0 else Look.ui, Vector2(x + 4.0, 14.0), I18n.date(m), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT if m % 12 == 0 else Look.TEXT_DIM)

func _strip(i: int) -> void:
	var r: Dictionary = rows[i]
	var most: float = r.course.reduce(func(n: float, x: Array) -> float: return maxf(n, absf(float(x[1]))), 0.0)
	var mid := _tops[i] + _talls[i] * 0.5
	draw_rect(Rect2(_tree(), roundf(mid), size.x - _tree() - 8.0, 1), Look.RULE)
	if most <= 0.0:
		return
	var reach := _talls[i] * 0.5 - 4.0
	for x: Array in r.course:
		var v := float(x[1])
		if int(x[0]) < since or v == 0.0:
			continue
		var tall := absf(v) / most * reach
		var ink := Reason.tone(v, int(r.good))
		if absf(v) < most * 0.999:
			ink = Look.SHEET.lerp(ink, 0.62)
		draw_rect(Rect2(_x(int(x[0])) - _pace() * 0.36, mid - tall if v > 0.0 else mid + 1.0, _pace() * 0.72, tall), ink)

func _joint(i: int) -> void:
	if rows[i].parent == null:
		return
	var up := int(rows[i].parent)
	var x := _deep[up] * STEP + 7.0
	var y := _tops[i] + (13.0 if rows[i].kind == "cause" else _talls[i] * 0.5)
	draw_line(Vector2(x, _tops[up] + (_talls[up] + _lines(up) * LINE) * 0.5 + 2.0), Vector2(x, y), Look.RULE, 1.0)
	draw_line(Vector2(x, y), Vector2(x + STEP - 11.0, y), Look.RULE, 1.0)

func _mark(i: int) -> void:
	var r: Dictionary = rows[i]
	var up := int(r.parent)
	var y := _tops[i] + 13.0
	var early := int(r.date) < since
	var x := _tree() + 5.0 if early else _x(mini(int(r.date), until))
	if not early:
		draw_line(Vector2(x, y), Vector2(x, _tops[up] + _talls[up] - 1.0), Book.ink("record"), 1.0)
	draw_colored_polygon(PackedVector2Array([Vector2(x - 5.0, y), Vector2(x + 3.0, y - 5.0), Vector2(x + 3.0, y + 5.0)] if early else [Vector2(x, y - 5.0), Vector2(x + 5.0, y), Vector2(x, y + 5.0), Vector2(x - 5.0, y)]), Book.ink("record"))

func _draw() -> void:
	if _opens(_at):
		draw_rect(Rect2(0, _tops[_at], size.x, _talls[_at]), Look.CARD)
	_axis()
	for i in rows.size():
		_joint(i)
	for i in rows.size():
		var r: Dictionary = rows[i]
		var left := _deep[i] * STEP
		var font := _face(r)
		var px := _px(r)
		var block := _lines(i) * LINE
		var base := _tops[i] + (_talls[i] - block) * 0.5 + 13.0
		draw_multiline_string(font, Vector2(left, base + (3.0 if r.kind == "figure" else 0.0)), _words(r), HORIZONTAL_ALIGNMENT_LEFT, _room(i), px, -1, Look.TEXT_DIM if r.kind == "cause" else Look.TEXT)
		if r.kind != "cause" or r.value != null:
			var v := float(r.value)
			Drawn.put(self, Look.condensed_bold, Vector2(_tree() - VALUE - 20.0, base + (3.0 if r.kind == "figure" else 0.0)), Reason.signed(say.call(r), v), HORIZONTAL_ALIGNMENT_RIGHT, VALUE, 20 if r.kind == "figure" else 15 if r.kind == "cause" else 17, Reason.tone(v, int(r.good)))
		if r.kind == "cause":
			_mark(i)
		else:
			_strip(i)

func table() -> Array:
	return [["", Export.value(self), Kit.t("shell.export.shown"), Kit.t("why.when")]] + rows.map(func(r: Dictionary) -> Array: return ["  ".repeat(_deep[rows.find(r)]) + _words(r), null if r.value == null else float(r.value), "" if r.value == null else Reason.signed(say.call(r), float(r.value)), I18n.date(int(r.date)) if r.kind == "cause" else ""])
