class_name Fall
extends Control

const LINE := 15.0
const HEAD := 20.0
const SIGN := 18.0
var steps: Array = []
var say := Callable()
var say_step := Callable()
var foot := 40.0
var pick := Callable()
var _at := -1
var _low := 0.0
var _high := 1.0

static func of(list: Array, words: Callable, height := 190.0) -> Fall:
	var f := Fall.new()
	f.steps = list
	f.say = words
	f.custom_minimum_size = Vector2(320, height)
	f.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	f.mouse_filter = Control.MOUSE_FILTER_PASS
	var now := 0.0
	var low := INF
	var high := -INF
	for x: Dictionary in list:
		x.from = 0.0 if x.get("whole", false) else now
		now = float(x.value) if x.get("whole", false) else now + float(x.value)
		x.to = now
		for v: float in ([x.to] if x.get("whole", false) else [x.from, x.to]):
			low = minf(low, v)
			high = maxf(high, v)
	var room := maxf(high - low, absf(high) * 0.01)
	f._low = 0.0 if low >= 0.0 and low < room * 2.0 else low - room * (0.35 if low > 0.0 else 0.08)
	f._high = high + room * (0.35 if high < 0.0 and high < -room * 2.0 else 0.05)
	f.resized.connect(f._fit.bind(height))
	f.mouse_exited.connect(f._over.bind(-1))
	return f

func leads(f: Callable) -> Fall:
	pick = f
	return self

func _opens(i: int) -> bool:
	return i >= 0 and i < steps.size() and pick.is_valid() and steps[i].has("opens")

func _over(i: int) -> void:
	if i == _at:
		return
	_at = i
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if _opens(i) else Control.CURSOR_ARROW
	queue_redraw()

func _gui_input(e: InputEvent) -> void:
	if not pick.is_valid() or not e is InputEventMouse:
		return
	_over(clampi(int(e.position.x / maxf(size.x / maxi(steps.size(), 1), 1.0)), 0, steps.size() - 1))
	if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _opens(_at):
		accept_event()
		pick.call(steps[_at])

func _fit(height: float) -> void:
	var room := size.x / maxi(steps.size(), 1) - 6.0
	var most := 1.0
	for x: Dictionary in steps:
		most = maxf(most, roundf(Look.ui.get_multiline_string_size(str(x.name), HORIZONTAL_ALIGNMENT_CENTER, room, 12).y / Look.ui.get_height(12)))
	foot = most * LINE + 10.0 + (SIGN if range(steps.size()).any(_opens) else 0.0)
	custom_minimum_size.y = height + foot - 40.0
	queue_redraw()

func _y(v: float) -> float:
	return lerpf(size.y - foot, HEAD, (clampf(v, _low, _high) - _low) / maxf(_high - _low, 1e-9))

func _draw() -> void:
	var room := size.x / maxi(steps.size(), 1)
	var wide := minf(room - 12.0, 72.0)
	for i in steps.size():
		var x: Dictionary = steps[i]
		var left := (i + 0.5) * room - wide * 0.5
		if i == _at and _opens(i):
			draw_rect(Rect2(i * room, 0, room, size.y), Look.CARD)
		var whole: bool = x.get("whole", false)
		var a := _y(0.0) if whole else _y(x.from)
		var b := _y(x.to)
		var good: float = float(x.value) * float(x.get("good", -1.0))
		var ink: Color = x.get("tone", Look.TEXT) if whole else Look.TEXT_DIM if good == 0.0 else Look.fill(Look.GREEN if good > 0.0 else Look.RED)
		draw_rect(Rect2(left, minf(a, b), wide, maxf(absf(a - b), 2.0)), ink)
		if whole and _low > 0.0:
			var cut := size.y - foot - 10.0
			_cut(left, wide, cut)
		elif whole and _high < 0.0:
			_cut(left, wide, HEAD + 6.0)
		if i < steps.size() - 1:
			draw_rect(Rect2(left + wide, roundf(b), room - wide, 1), Look.RULE)
		var value: String = say.call(x.value) if whole else ("+" if float(x.value) > 0.0 else "") + _step(float(x.value))
		Drawn.put(self, Look.condensed_bold, Vector2(i * room, minf(a, b) - 5.0), value, HORIZONTAL_ALIGNMENT_CENTER, room, 14, Look.TEXT)
		var px := _px(str(x.name), room - 6.0)
		draw_multiline_string(Look.ui, Vector2(i * room + 3.0, size.y - foot + 15.0), str(x.name), HORIZONTAL_ALIGNMENT_CENTER, room - 6.0, px, -1, Look.TEXT_DIM)
		for word: String in str(x.name).split(" "):
			Drawn.note(self, word, Look.ui.get_string_size(word, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x, room - 6.0)
		if _opens(i):
			Sign.put(self, "onward", Vector2((i + 0.5) * room - 6.0, size.y - 15.0), 12.0, Look.TEXT if i == _at else Look.TEXT_DIM)
	draw_rect(Rect2(0, roundf(_y(0.0)), size.x, 2), Look.TEXT)

func _cut(left: float, wide: float, cut: float) -> void:
	draw_colored_polygon(PackedVector2Array([Vector2(left - 2.0, cut + 6.0), Vector2(left + wide + 2.0, cut), Vector2(left + wide + 2.0, cut + 4.0), Vector2(left - 2.0, cut + 10.0)]), Look.SHEET)

func _px(words: String, room: float) -> int:
	var px := 12
	while px > 9 and Array(words.split(" ")).any(func(w: String) -> bool: return Look.ui.get_string_size(w, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x > room):
		px -= 1
	return px

func _step(v: float) -> String:
	return str((say_step if say_step.is_valid() else say).call(v))

func table() -> Array:
	return [["", Export.value(self), Kit.t("shell.export.shown")]] + steps.map(func(x: Dictionary) -> Array: return [str(x.name), float(x.value) * Export.per(self), str(say.call(x.value)) if x.get("whole", false) else _step(float(x.value))])
