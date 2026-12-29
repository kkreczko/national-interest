class_name Switch
extends HBoxContainer

static func of(list: Array, now: String, pick: Callable, across := 74.0) -> Switch:
	var s := Switch.new()
	s.add_theme_constant_override("separation", 2)
	s.size_flags_horizontal = Control.SIZE_SHRINK_END
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	for x: Dictionary in list:
		var on := str(x.id) == now
		var b := Button.new()
		b.text = str(x.name)
		b.focus_mode = Control.FOCUS_NONE
		b.custom_minimum_size = Vector2(across, 28)
		b.add_theme_font_size_override("font_size", Look.sized(14))
		b.disabled = not Game.can_act()
		var ground := Look.TEXT if on else Look.NIGHT_RULE
		for st: String in ["normal", "hover", "pressed", "disabled", "focus"]:
			b.add_theme_stylebox_override(st, Look.box(Look.RULE if st == "hover" and not on else ground, Color.TRANSPARENT, 0, 6))
		for k: String in ["font_color", "font_hover_color", "font_pressed_color", "font_disabled_color", "font_focus_color"]:
			b.add_theme_color_override(k, Look.OVER if on else Look.TEXT)
		if x.has("topic"):
			Cards.attach(b, str(x.topic), "", x.get("params", {}))
		else:
			Cards.skip(b)
		if not on:
			b.pressed.connect(func() -> void: pick.call(str(x.id)))
		s.add_child(b)
	return s
