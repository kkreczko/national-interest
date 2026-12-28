class_name Pull
extends Control

var value := 0.0
var reach := 1.0
var good := 1
var was := NAN
var tall := 13.0
var tone: Variant = null

static func of(amount: float, most: float, better := 1, before := NAN, color: Variant = null, thick := 13.0) -> Pull:
	var p := Pull.new()
	p.value = amount
	p.reach = maxf(most, 1e-9)
	p.good = better
	p.was = before
	p.tone = color
	p.tall = thick
	p.custom_minimum_size = Vector2(80, thick + 5.0)
	p.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	p.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	p.mouse_filter = Control.MOUSE_FILTER_PASS
	return p

static func most(values: Array) -> float:
	var top := 0.0
	for v: float in values:
		top = maxf(top, absf(v))
	for s: float in [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0]:
		if top <= s:
			return s
	return top

func _draw() -> void:
	var mid := roundf(size.x * 0.5)
	draw_rect(Rect2(0, 0, size.x, tall), Look.NIGHT_RULE)
	var w := roundf(mid * clampf(absf(value) / reach, 0.0, 1.0))
	var ink: Color = tone if tone != null else Look.TEXT_DIM if good == 0 else Look.GREEN if signf(value) == good else Look.fill(Look.RED)
	if w > 0.0:
		draw_rect(Rect2(mid if value > 0.0 else mid - w, 0, w, tall), ink)
	draw_rect(Rect2(mid - 1.0, -2, 2, tall + 4.0), Look.TEXT)
	if not is_nan(was):
		draw_rect(Rect2(mid + roundf(mid * clampf(was / reach, -1.0, 1.0)) - 1.0, tall, 3, 5), Look.TEXT)
