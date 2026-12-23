class_name Bar
extends Control

var value := 0.0:
	set(v):
		value = v
		queue_redraw()
var color := Look.STEEL
var signed := false

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.DESK_DEEP.darkened(0.2))
	if signed:
		var mid := size.x * 0.5
		var w := clampf(value, -1, 1) * mid
		draw_rect(Rect2(minf(mid, mid + w), 0, absf(w), size.y), color)
		draw_rect(Rect2(mid - 0.5, -1, 1, size.y + 2), Look.CHALK_DIM)
	else:
		draw_rect(Rect2(0, 0, size.x * clampf(value, 0, 1), size.y), color)
