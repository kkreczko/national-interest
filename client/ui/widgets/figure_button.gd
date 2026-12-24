class_name FigureButton
extends VBoxContainer

static func create(topic: String, words: Array[Label]) -> FigureButton:
	var b := FigureButton.new()
	b.add_theme_constant_override("separation", -3)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.mouse_filter = Control.MOUSE_FILTER_STOP
	for l in words:
		l.mouse_filter = Control.MOUSE_FILTER_IGNORE
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.add_child(l)
	Cards.attach(b, topic)
	return b
