extends Control

var low := 0.0
var high := 1.0

func _ready() -> void:
	custom_minimum_size = Vector2(110, 12)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_SHRINK_CENTER

func _draw() -> void:
	var mid := (low + high) * 0.5
	var tone := Look.RED.lerp(Look.AMBER, clampf(mid * 2.0, 0.0, 1.0)).lerp(Look.GREEN, clampf(mid * 2.0 - 1.0, 0.0, 1.0))
	draw_rect(Rect2(0, 3, size.x, size.y - 6), Color(Look.TEXT, 0.16))
	draw_rect(Rect2(size.x * low, 1, maxf(size.x * (high - low), 4.0), size.y - 2), tone)
	draw_rect(Rect2(size.x * 0.5 - 0.5, 0, 1, size.y), Color(Look.TEXT, 0.5))
