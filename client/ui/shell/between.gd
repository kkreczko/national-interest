class_name Between
extends Control

const TALL := 13.0
var low := 0.0
var high := 1.0
var mid := 0.5
var top := 1.0
var tone := Color.WHITE

static func of(least: float, most: float, middle: float, all: float, color: Color) -> Between:
	var b := Between.new()
	b.low = least
	b.high = most
	b.mid = middle
	b.top = maxf(all, 1e-9)
	b.tone = color
	b.custom_minimum_size = Vector2(120, TALL + 5.0)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.mouse_filter = Control.MOUSE_FILTER_PASS
	return b

func _x(v: float) -> float:
	return roundf(size.x * clampf(v / top, 0.0, 1.0))

func _draw() -> void:
	draw_rect(Rect2(0, 0, size.x, TALL), Look.NIGHT_RULE)
	draw_rect(Rect2(_x(low), 0, maxf(_x(high) - _x(low), 3.0), TALL), tone)
	draw_rect(Rect2(clampf(_x(mid) - 1.0, 0.0, size.x - 3.0), -2, 3, TALL + 4.0), Look.TEXT)
	for i in 5:
		draw_rect(Rect2(roundf((size.x - 1.0) * i / 4.0), TALL + 1.0, 1, 4), Look.RULE)
