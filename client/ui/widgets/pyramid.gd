class_name Pyramid
extends Control

const LABELS := 52.0
const STAND := 0.52
var ages: Array = []
var sexes: Array = []

func _init() -> void:
	custom_minimum_size = Vector2(200, {"a": 290, "c": 320}.get(Look.look, 260))
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func _draw() -> void:
	if ages.is_empty():
		return
	var top := 1e-9
	for i in ages.size():
		var all: float = float(ages[i][0]) + float(ages[i][1]) + float(ages[i][2])
		top = maxf(top, maxf(_share(i, 0), _share(i, 1)) * all)
	var foot := 0.0 if Look.form.bars in ["track", "solid"] else 20.0
	var h := (size.y - foot) / ages.size()
	var half := (size.x - LABELS) / 2.0
	var mid := 50.0 + half
	var colors := Look.colours(Looks.STEPS)
	for i in ages.size():
		var y := size.y - foot - (i + 1) * h
		draw_string(Look.condensed, Vector2(0, y + h - (4.0 if foot > 0.0 else 2.0)), "%d–%d" % [i * 5, i * 5 + 4] if i < ages.size() - 1 else "%d+" % (i * 5), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
	if Look.form.bars == "units":
		_crowd(top, h, half, mid, foot, colors)
		return
	for i in ages.size():
		var y := size.y - foot - (i + 1) * h
		for s in 2:
			var x := mid + (1.0 if s == 1 else -1.0)
			for e in 3:
				var w: float = half * _share(i, s) * float(ages[i][e]) / top
				draw_rect(Rect2(x if s == 1 else x - w, y + 1, w, h - 2), colors[e])
				x += w if s == 1 else -w
	if Look.form.bars == "scale":
		_axis(top, half, mid, foot)

func _axis(top: float, half: float, mid: float, foot: float) -> void:
	var step := _round(top / 3.0)
	var floor_y := size.y - foot
	draw_rect(Rect2(mid - half, floor_y, half * 2.0, 1), Look.TEXT)
	for i in int(top / step) + 1:
		for way: float in ([0.0] if i == 0 else [-1.0, 1.0]):
			var x := roundf(mid + way * half * i * step / top)
			if i > 0:
				draw_rect(Rect2(x, 0, 1, floor_y), Color(Look.SHEET, 0.65))
			draw_rect(Rect2(x, floor_y, 1, 4), Look.TEXT)
			draw_string(Look.ui, Vector2(x - 40, size.y - 2), I18n.num(i * step, 0 if step >= 1.0 or i == 0 else 1), HORIZONTAL_ALIGNMENT_CENTER, 80, 12, Look.TEXT_DIM)
	draw_string(Look.ui, Vector2(0, size.y - 2), Kit.t("look.scale"), HORIZONTAL_ALIGNMENT_LEFT, 60, 12, Look.TEXT_DIM)

func _crowd(top: float, h: float, half: float, mid: float, foot: float, colors: PackedColorArray) -> void:
	var tall := h - 1.5
	var pace := tall * STAND
	var unit := _round(top / (half / pace), true)
	for i in ages.size():
		var y := size.y - foot - (i + 1) * h
		for s in 2:
			var parts: Array = range(3).map(func(e: int) -> float: return _share(i, s) * float(ages[i][e]) / unit)
			var many: float = parts[0] + parts[1] + parts[2]
			for n in int(ceilf(many)):
				var at := n + 0.5
				var e := 0 if at < parts[0] else 1 if at < parts[0] + parts[1] else 2
				var part := clampf(many - n, 0.0, 1.0)
				if part < 0.25:
					continue
				var x := mid + 2.0 + n * pace if s == 1 else mid - 2.0 - (n + 1) * pace
				Folk.stand(self, Rect2(x + pace * 0.04, y + 0.5, tall * 0.5, tall), s == 1, colors[e])
	draw_rect(Rect2(mid - 1.0, 0, 2, size.y - foot), Look.TEXT)
	Folk.stand(self, Rect2(50, size.y - 16, 7.5, 15), false, Look.TEXT)
	Folk.stand(self, Rect2(59, size.y - 16, 7.5, 15), true, Look.TEXT)
	draw_string(Look.ui_medium, Vector2(72, size.y - 3), Kit.t("look.figure", {"n": I18n.num(unit * 1000.0, 0)}), HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Look.TEXT)

func _round(x: float, up := false) -> float:
	var ten := pow(10.0, floorf(log(x) / log(10.0)))
	for k: float in [1.0, 2.0, 2.5, 5.0, 10.0]:
		if k * ten >= x * (1.0 if up else 0.75):
			return k * ten
	return ten * 10.0

func _share(i: int, s: int) -> float:
	if i >= sexes.size():
		return 0.5
	return float(sexes[i][s]) / maxf(float(sexes[i][0]) + float(sexes[i][1]), 1e-9)
