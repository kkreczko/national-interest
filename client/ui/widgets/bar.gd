class_name Bar
extends Control

var value := 0.0:
	set(v):
		value = v
		queue_redraw()
var color := Look.BLUE
var signed := false

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(Look.RULE, 0.38))
	if signed:
		var mid := size.x * 0.5
		var w := clampf(value, -1, 1) * mid
		draw_rect(Rect2(minf(mid, mid + w), 0, absf(w), size.y), color)
		draw_rect(Rect2(mid - 0.5, -1, 1, size.y + 2), Look.TEXT_DIM)
	else:
		draw_rect(Rect2(0, 0, size.x * clampf(value, 0, 1), size.y), color)
		for i in range(1, 4):
			draw_rect(Rect2(size.x * i / 4.0, 0, 1, size.y), Color(Look.SHEET, 0.6))
