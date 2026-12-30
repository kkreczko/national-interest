class_name Steps
extends Control

var values: Array = []
var names: Array = []
var tone := Look.TEXT
var words := Callable()

static func of(list: Array, labels: Array, color: Color, label: Callable, height := 130.0) -> Steps:
	var s := Steps.new()
	s.values = list
	s.names = labels
	s.tone = color
	s.words = label
	s.custom_minimum_size = Vector2(200, height)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.mouse_filter = Control.MOUSE_FILTER_PASS
	return s

func _draw() -> void:
	if values.is_empty():
		return
	var top: float = values.max()
	var floor_y := size.y - 22.0
	var room := floor_y - 22.0
	var w := size.x / values.size()
	for i in values.size():
		var h := roundf(room * float(values[i]) / maxf(top, 1e-9))
		var from := roundf(i * w)
		draw_rect(Rect2(from, floor_y - h, roundf((i + 1) * w) - from, h), tone)
		Drawn.put(self, Look.ui_bold, Vector2(from + 2, floor_y - h - 6), words.call(values[i]), HORIZONTAL_ALIGNMENT_LEFT, w, 13, Look.TEXT)
		Drawn.put(self, Look.ui, Vector2(from + 2, size.y - 4), str(names[i]), HORIZONTAL_ALIGNMENT_LEFT, w, 13, Look.TEXT_DIM)
	draw_rect(Rect2(0, floor_y, size.x, 3), Look.TEXT)

func table() -> Array:
	return [["", Kit.t("shell.export.value"), Kit.t("shell.export.shown")]] + range(values.size()).map(func(i: int) -> Array: return [str(names[i]), float(values[i]), str(words.call(values[i]))])
