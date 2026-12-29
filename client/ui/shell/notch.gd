class_name Notch
extends Control

var part := 0.0
var knob := 0.0

static func of(at: float, slider: HSlider) -> Notch:
	var n := Notch.new()
	n.part = clampf(at, 0.0, 1.0)
	n.custom_minimum_size = Vector2(0, 9)
	n.mouse_filter = Control.MOUSE_FILTER_IGNORE
	n.ready.connect(func() -> void:
		n.knob = float(slider.get_theme_icon("grabber").get_width())
		n.queue_redraw())
	return n

func _draw() -> void:
	var x := knob * 0.5 + part * (size.x - knob)
	draw_colored_polygon(PackedVector2Array([Vector2(x, 0), Vector2(x + 5.0, 8.0), Vector2(x - 5.0, 8.0)]), Look.HOT)
