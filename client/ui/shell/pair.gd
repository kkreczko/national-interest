class_name Pair
extends Control

const TALL := 14.0
var ours := 0.0
var theirs := 0.0
var ink := Color.WHITE

static func of(a: float, b: float, color: Color) -> Pair:
	var s := Pair.new()
	s.ours = clampf(a, 0.0, 1.0)
	s.theirs = clampf(b, 0.0, 1.0)
	s.ink = color
	s.custom_minimum_size = Vector2(80, TALL + 4.0)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	s.mouse_filter = Control.MOUSE_FILTER_PASS
	return s

func _draw() -> void:
	var mid := TALL * 0.5 + 2.0
	var span := size.x - TALL
	var a := TALL * 0.5 + span * ours
	var b := TALL * 0.5 + span * theirs
	draw_rect(Rect2(0, mid - 1.0, size.x, 2), Look.NIGHT_RULE)
	draw_rect(Rect2(minf(a, b), mid - 2.0, absf(a - b), 4), ink)
	draw_circle(Vector2(b, mid), TALL * 0.5 - 1.0, Look.CARD)
	draw_arc(Vector2(b, mid), TALL * 0.5 - 1.5, 0.0, TAU, 24, Look.TEXT, 2.0, true)
	draw_circle(Vector2(a, mid), TALL * 0.5 - 2.0, Look.TEXT, true, -1.0, true)
