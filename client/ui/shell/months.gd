class_name Months
extends Control

const SIDE := 9.0
const GAP := 3.0
var left := 1
var whole := 6

static func of(n: int, most := 6) -> Months:
	var m := Months.new()
	m.left = maxi(n, 0)
	m.whole = most
	m.custom_minimum_size = Vector2(most * (SIDE + GAP) - GAP, SIDE)
	m.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	m.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	m.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return m

func _draw() -> void:
	for i in mini(left, whole):
		draw_rect(Rect2(i * (SIDE + GAP), 0, SIDE, SIDE), Look.fill(Look.RED) if left <= 1 else Look.TEXT)
	for i in range(left, whole):
		draw_rect(Rect2(i * (SIDE + GAP), SIDE - 2.0, SIDE, 2), Look.RULE)
