extends Control

var left := 1.0
var total := 1.0
var _shown := -1.0

func _ready() -> void:
	custom_minimum_size = Vector2(62, 62)
	size_flags_vertical = Control.SIZE_SHRINK_CENTER

func turn(rest: float, whole: float) -> void:
	total = maxf(whole, 1.0)
	left = rest
	if _shown < 0.0:
		_shown = rest
	create_tween().tween_method(func(x: float) -> void:
		_shown = x
		queue_redraw(), _shown, rest, 0.7).set_trans(Tween.TRANS_CUBIC)

func _draw() -> void:
	var c := size * 0.5
	var r := minf(size.x, size.y) * 0.5 - 3.0
	var share := clampf(_shown / total, 0.0, 1.0)
	var tone := Look.BRASS if share > 0.35 else Look.BRIGHT_RED
	draw_circle(c, r, Look.NIGHT)
	if share > 0.0:
		draw_arc(c, r - 3.0, -PI * 0.5, -PI * 0.5 + TAU * share, 48, tone, 6.0, true)
	for i in 12:
		var d := Vector2.from_angle(TAU * i / 12.0)
		draw_line(c + d * (r - 9.0), c + d * (r - 12.0), Look.IVORY_DIM, 1.0)
	var hand := Vector2.from_angle(-PI * 0.5 + TAU * share)
	draw_line(c, c + hand * (r - 13.0), Look.IVORY, 2.0, true)
	draw_circle(c, 2.5, Look.IVORY)
	draw_arc(c, r, 0, TAU, 48, Look.BRASS, 1.5, true)
