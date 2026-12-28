class_name Compass
extends VBoxContainer

static func of(views: Array, other: Array = []) -> Compass:
	var c := Compass.new()
	c.add_theme_constant_override("separation", 4)
	for i in 4:
		var axis: String = ["econ", "social", "auth", "foreign"][i]
		var m := Mark.new()
		m.value = float(views[i])
		m.other = float(other[i]) if other.size() == 4 else NAN
		m.custom_minimum_size = Vector2(120, 14)
		m.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		m.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var a := Kit.text(I18n.t("axis.%s.low" % axis), 13, Look.TEXT_DIM)
		var b := Kit.text(I18n.t("axis.%s.high" % axis), 13, Look.TEXT_DIM)
		a.custom_minimum_size.x = 118
		b.custom_minimum_size.x = 118
		a.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		c.add_child(Kit.told([a, m, b], "view." + axis, "", 8))
	return c

class Mark extends Control:
	var value := 0.0
	var other := NAN
	func _draw() -> void:
		var y := size.y / 2
		draw_line(Vector2(0, y), Vector2(size.x, y), Look.RULE, 2)
		draw_line(Vector2(size.x / 2, y - 4), Vector2(size.x / 2, y + 4), Look.TEXT_DIM, 1)
		if not is_nan(other):
			draw_arc(Vector2(size.x * (0.5 + other * 0.5), y), 5, 0, TAU, 20, Look.TEXT_DIM, 1.5, true)
		draw_circle(Vector2(size.x * (0.5 + value * 0.5), y), 5, Look.AMBER, true, -1, true)
