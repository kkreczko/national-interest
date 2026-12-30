class_name Slope
extends Control

const APART := 19.0
const HEAD := 26.0
var items: Array = []
var titles: Array = []
var say := Callable()
var _low := 0.0
var _high := 1.0

static func of(list: Array, ends: Array, words: Callable) -> Slope:
	var s := Slope.new()
	s.items = list
	s.titles = ends
	s.say = words
	s._low = INF
	s._high = -INF
	for x: Dictionary in list:
		s._low = minf(s._low, minf(x.from, x.to))
		s._high = maxf(s._high, maxf(x.from, x.to))
	if s._high - s._low < 1e-9:
		s._high = s._low + 1.0
	s.custom_minimum_size = Vector2(320, HEAD + maxf(list.size() * (APART + 14.0), 160.0))
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.mouse_filter = Control.MOUSE_FILTER_PASS
	return s

func _y(v: float) -> float:
	return lerpf(size.y - 10.0, HEAD + 10.0, (v - _low) / (_high - _low))

func _places(key: String) -> Array:
	var order: Array = range(items.size())
	order.sort_custom(func(a: int, b: int) -> bool: return items[a][key] > items[b][key])
	var out: Array = []
	out.resize(items.size())
	var y := HEAD + 10.0 - APART
	for i: int in order:
		y = maxf(_y(items[i][key]), y + APART)
		out[i] = y
	var floor_y := size.y - 10.0
	order.reverse()
	for i: int in order:
		out[i] = minf(out[i], floor_y)
		floor_y = out[i] - APART
	return out

func _draw() -> void:
	var left := roundf(size.x * 0.34)
	var right := size.x - left
	var a := _places("from")
	var b := _places("to")
	draw_rect(Rect2(left, HEAD, 1, size.y - HEAD), Look.RULE)
	draw_rect(Rect2(right, HEAD, 1, size.y - HEAD), Look.RULE)
	Drawn.put(self, Look.ui, Vector2(0, 14), str(titles[0]), HORIZONTAL_ALIGNMENT_RIGHT, left, 13, Look.TEXT_DIM)
	Drawn.put(self, Look.ui, Vector2(right, 14), str(titles[1]), HORIZONTAL_ALIGNMENT_LEFT, left, 13, Look.TEXT_DIM)
	var order: Array = range(items.size())
	order.sort_custom(func(m: int, n: int) -> bool: return not items[m].get("main", false) and items[n].get("main", false))
	for i: int in order:
		var x: Dictionary = items[i]
		var main: bool = x.get("main", false)
		var ink: Color = x.tone
		var font: Font = Look.ui_bold if main else Look.ui
		var from := Vector2(left, _y(x.from))
		var to := Vector2(right, _y(x.to))
		draw_line(from, to, ink, 4.0 if main else 1.5, true)
		draw_circle(from, 5.0 if main else 3.0, ink, true, -1.0, true)
		draw_circle(to, 5.0 if main else 3.0, ink, true, -1.0, true)
		draw_line(from, Vector2(left - 12.0, a[i]), ink, 1.0, true)
		draw_line(to, Vector2(right + 12.0, b[i]), ink, 1.0, true)
		Drawn.put(self, font, Vector2(0, a[i] + 5.0), str(x.name) + "  " + str(say.call(x.from)), HORIZONTAL_ALIGNMENT_RIGHT, left - 16.0, 14, ink)
		Drawn.put(self, font, Vector2(right + 16.0, b[i] + 5.0), str(say.call(x.to)) + "  " + str(x.name), HORIZONTAL_ALIGNMENT_LEFT, left - 16.0, 14, ink)

func table() -> Array:
	return [[Kit.t("shell.export.state")] + titles] + items.map(func(x: Dictionary) -> Array: return [str(x.name), float(x.from), float(x.to)])
