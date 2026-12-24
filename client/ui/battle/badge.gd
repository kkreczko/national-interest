extends Control

const Symbols := preload("res://ui/battle/symbols.gd")
var arm := ""
var tone := Look.BLUE
var vague := false

static func create(kind: String, color: Color, width := 34.0, unsure := false) -> Control:
	var b: Control = load("res://ui/battle/badge.gd").new()
	b.arm = kind
	b.tone = color
	b.vague = unsure
	b.custom_minimum_size = Vector2(width, width * 0.66 + 4.0)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return b

func _draw() -> void:
	Symbols.frame(self, size * 0.5, custom_minimum_size.x - 4.0, tone, "" if vague else arm, 1.0, vague)
	if vague:
		draw_string(Look.ui_bold, Vector2(0, size.y * 0.5 + 6.0), "?", HORIZONTAL_ALIGNMENT_CENTER, size.x, 18, tone.darkened(0.3))
