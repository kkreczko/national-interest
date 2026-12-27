class_name Pyramid
extends Control

var ages: Array = []
var sexes: Array = []

func _init() -> void:
	custom_minimum_size = Vector2(200, 260)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func _draw() -> void:
	if ages.is_empty():
		return
	var top := 1e-9
	for i in ages.size():
		var all: float = float(ages[i][0]) + float(ages[i][1]) + float(ages[i][2])
		top = maxf(top, maxf(_share(i, 0), _share(i, 1)) * all)
	var h := size.y / ages.size()
	var half := (size.x - 52.0) / 2.0
	var mid := 50.0 + half
	var colors := [Look.SEA_DEEP, Look.BLUE, Look.AMBER]
	for i in ages.size():
		var y := size.y - (i + 1) * h
		draw_string(Look.condensed, Vector2(0, y + h - 2), "%d–%d" % [i * 5, i * 5 + 4] if i < ages.size() - 1 else "%d+" % (i * 5), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
		for s in 2:
			var x := mid + (1.0 if s == 1 else -1.0)
			for e in 3:
				var w: float = half * _share(i, s) * float(ages[i][e]) / top
				draw_rect(Rect2(x if s == 1 else x - w, y + 1, w, h - 2), colors[e])
				x += w if s == 1 else -w

func _share(i: int, s: int) -> float:
	if i >= sexes.size():
		return 0.5
	return float(sexes[i][s]) / maxf(float(sexes[i][0]) + float(sexes[i][1]), 1e-9)
