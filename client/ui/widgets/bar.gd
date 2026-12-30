class_name Bar
extends Control

var value := 0.0:
	set(v):
		value = v
		queue_redraw()
var color := Look.BLUE
var signed := false

func _draw() -> void:
	draw_rect(Rect2(0, 0, size.x, size.y - 4.0), Look.NIGHT_RULE)
	_span(0.0, size.y - 4.0)
	for i in 5:
		draw_rect(Rect2(roundf((size.x - 1.0) * i / 4.0), size.y - 3.0, 1, 3), Look.RULE)
	if signed:
		draw_rect(Rect2(roundf(size.x * 0.5) - 1.0, -2, 2, size.y), Look.TEXT)

func _span(top: float, tall: float) -> void:
	var from := size.x * 0.5 if signed else 0.0
	var w := clampf(value, -1.0 if signed else 0.0, 1.0) * (size.x * 0.5 if signed else size.x)
	if absf(value) > 0.0005 and absf(w) < 3.0:
		w = 3.0 * signf(value)
	draw_rect(Rect2(minf(from, from + w), top, absf(w), tall), Look.fill(color))
