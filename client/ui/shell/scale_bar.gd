class_name ScaleBar
extends Control

const FOOT := 17.0
var parts: Array = []
var top := 1.0
var marks: Array = []
var ticks := 4
var tall := 18.0
var words := Callable()

static func of(list: Array, most := 1.0, points := [], thick := 18.0, label := Callable(), steps := 4) -> ScaleBar:
	var b := ScaleBar.new()
	b.parts = list
	b.top = most
	b.marks = points
	b.tall = thick
	b.words = label
	b.ticks = steps
	b.custom_minimum_size = Vector2(80, thick + (FOOT + 4.0 if label.is_valid() else 5.0))
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.mouse_filter = Control.MOUSE_FILTER_PASS
	return b

func _draw() -> void:
	draw_rect(Rect2(0, 0, size.x, tall), Look.NIGHT_RULE)
	var x := 0.0
	for p: Array in parts:
		var w := size.x * clampf(float(p[0]) / top, 0.0, 1.0)
		draw_rect(Rect2(x, 0, maxf(w - (1.0 if parts.size() > 1 else 0.0), 1.0 if w > 0.0 else 0.0), tall), p[1])
		x += w
	for i in ticks + 1:
		var at := roundf((size.x - 1.0) * i / ticks)
		draw_rect(Rect2(at, tall + 1.0, 1, 4), Look.RULE)
		if words.is_valid():
			var how := HORIZONTAL_ALIGNMENT_LEFT if i == 0 else HORIZONTAL_ALIGNMENT_RIGHT if i == ticks else HORIZONTAL_ALIGNMENT_CENTER
			var from := 0.0 if i == 0 else at - 80.0 if i == ticks else at - 40.0
			Drawn.put(self, Look.ui, Vector2(from, tall + FOOT), words.call(top * i / ticks), how, 80, 13, Look.TEXT_DIM)
	for m: Variant in marks:
		var at := roundf(size.x * clampf(float(m) / top, 0.0, 1.0))
		draw_rect(Rect2(at - 1.5, -4, 3, tall + 8), Look.TEXT)
