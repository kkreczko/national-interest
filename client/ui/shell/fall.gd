class_name Fall
extends Control

const LINE := 15.0
const HEAD := 20.0
var steps: Array = []
var say := Callable()
var foot := 40.0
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
	f._high = high + room * 0.05
	f.resized.connect(f._fit.bind(height))
	return f

func _fit(height: float) -> void:
	var room := size.x / maxi(steps.size(), 1) - 6.0
	var most := 1.0
	for x: Dictionary in steps:
		most = maxf(most, roundf(Look.ui.get_multiline_string_size(str(x.name), HORIZONTAL_ALIGNMENT_CENTER, room, 12).y / Look.ui.get_height(12)))
	foot = most * LINE + 10.0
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
		var whole: bool = x.get("whole", false)
		var a := _y(0.0) if whole else _y(x.from)
		var b := _y(x.to)
		var good: float = float(x.value) * float(x.get("good", -1.0))
		var ink: Color = x.get("tone", Look.TEXT) if whole else Look.TEXT_DIM if good == 0.0 else Look.fill(Look.GREEN if good > 0.0 else Look.RED)
		draw_rect(Rect2(left, minf(a, b), wide, maxf(absf(a - b), 2.0)), ink)
		if whole and _low > 0.0:
			var cut := size.y - foot - 10.0
			draw_colored_polygon(PackedVector2Array([Vector2(left - 2.0, cut + 6.0), Vector2(left + wide + 2.0, cut), Vector2(left + wide + 2.0, cut + 4.0), Vector2(left - 2.0, cut + 10.0)]), Look.SHEET)
		if i < steps.size() - 1:
			draw_rect(Rect2(left + wide, roundf(b), room - wide, 1), Look.RULE)
		var value: String = say.call(x.value) if whole else ("+" if float(x.value) > 0.0 else "") + str(say.call(x.value))
		Drawn.put(self, Look.condensed_bold, Vector2(i * room, minf(a, b) - 5.0), value, HORIZONTAL_ALIGNMENT_CENTER, room, 14, Look.TEXT)
		draw_multiline_string(Look.ui, Vector2(i * room + 3.0, size.y - foot + 15.0), str(x.name), HORIZONTAL_ALIGNMENT_CENTER, room - 6.0, 12, -1, Look.TEXT_DIM)
		for word: String in str(x.name).split(" "):
			Drawn.note(self, word, Look.ui.get_string_size(word, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x, room - 6.0)
	draw_rect(Rect2(0, roundf(_y(0.0)), size.x, 2), Look.TEXT)

func table() -> Array:
	return [["", Export.value(self), Kit.t("shell.export.shown")]] + steps.map(func(x: Dictionary) -> Array: return [str(x.name), float(x.value) * Export.per(self), str(say.call(x.value))])
