class_name Span
extends Control

const TALL := 13.0
var low := 0.0
var high := 0.0
var mid := 0.0
var reach := 1.0
var good := 1.0

static func of(least: float, most: float, middle: float, better: float) -> Span:
	var s := Span.new()
	s.low = least
	s.high = most
	s.mid = middle
	s.good = better
	s.reach = maxf(maxf(absf(least), absf(most)), 1e-9) * 1.08
	s.custom_minimum_size = Vector2(120, TALL + 5.0)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	s.mouse_filter = Control.MOUSE_FILTER_PASS
	return s

func _x(v: float) -> float:
	return roundf(size.x * 0.5 * (1.0 + v / reach))

func _draw() -> void:
	draw_rect(Rect2(0, 0, size.x, TALL), Look.NIGHT_RULE)
	var unsure := low < 0.0 and high > 0.0
	var ink := Look.TEXT_DIM if unsure or good == 0.0 else Look.GREEN if signf(mid) == signf(good) else Look.fill(Look.RED)
	var a := minf(_x(low), _x(high))
	draw_rect(Rect2(a, 0, maxf(absf(_x(high) - _x(low)), 3.0), TALL), ink)
	draw_rect(Rect2(_x(mid) - 1.0, -2, 3, TALL + 4.0), Look.TEXT)
	draw_rect(Rect2(roundf(size.x * 0.5) - 1.0, -2, 2, TALL + 4.0), Look.TEXT)
