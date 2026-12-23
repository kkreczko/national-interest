class_name Pyramid
extends Control

var ages: Array = []

func _init() -> void:
	custom_minimum_size = Vector2(200, 210)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func _draw() -> void:
	if ages.is_empty():
		return
	var top := 0.0
	for a in ages:
		top = maxf(top, a[0] + a[1] + a[2])
	var h := size.y / ages.size()
	var colors := [Look.SEA_DEEP, Look.STEEL, Look.OCHRE]
	for i in ages.size():
		var y := size.y - (i + 1) * h
		draw_string(Look.condensed, Vector2(0, y + h - 2), "%d–%d" % [i * 5, i * 5 + 4] if i < ages.size() - 1 else "%d+" % (i * 5), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.CHALK_DIM)
		var x := 48.0
		for e in 3:
			var w: float = (size.x - 52) * float(ages[i][e]) / maxf(top, 1e-9)
			draw_rect(Rect2(x, y + 1, w, h - 2), colors[e])
			x += w
