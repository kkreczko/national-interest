class_name Hemicycle
extends Control

var parties: Array = []
var total := 1

func _init() -> void:
	custom_minimum_size = Vector2(320, 175)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func show_parties(list: Array) -> void:
	parties = list.filter(func(p: Dictionary) -> bool: return int(p.seats) > 0)
	parties.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.views[0] < b.views[0])
	total = 0
	for p in parties:
		total += int(p.seats)
	queue_redraw()

func _draw() -> void:
	if total <= 0:
		return
	var center := Vector2(size.x / 2, size.y - 10)
	var outer := minf(size.x / 2 - 6, size.y - 18)
	var rows := clampi(int(sqrt(total / 6.0)) + 1, 2, 12)
	var inner := outer * 0.42
	var spots: Array = []
	var weight := 0.0
	for r in rows:
		weight += inner + (outer - inner) * r / maxf(rows - 1, 1)
	var shown := mini(total, 520)
	for r in rows:
		var radius := inner + (outer - inner) * r / maxf(rows - 1, 1)
		var n := maxi(2, roundi(shown * radius / weight))
		for i in n:
			spots.append([PI - PI * i / (n - 1), radius])
	spots.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0])
	var dot := minf((outer - inner) / rows * 0.4, PI * inner / maxf(shown * inner / weight, 1) * 0.42)
	var at := 0
	var seats := 0
	for i in spots.size():
		while at < parties.size() - 1 and float(i) / spots.size() >= float(seats + int(parties[at].seats)) / total:
			seats += int(parties[at].seats)
			at += 1
		draw_circle(center + Vector2(cos(spots[i][0]), -sin(spots[i][0])) * spots[i][1], maxf(dot, 1.5), Color(parties[at].color), true, -1, true)
	draw_string(Look.condensed_bold, center + Vector2(-60, -4), str(total), HORIZONTAL_ALIGNMENT_CENTER, 120, 26, Look.CHALK)
