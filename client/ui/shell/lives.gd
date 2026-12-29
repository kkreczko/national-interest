class_name Lives
extends Control

const ROW := 40.0
const FOOT := 20.0
const LABEL := 96.0
const SIDE := 24.0
var cohorts: Array = []
var ink := Look.TEXT
var now := 2027

static func of(list: Array, color: Color, year: int) -> Lives:
	var l := Lives.new()
	l.cohorts = list
	l.ink = color
	l.now = year
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	l.custom_minimum_size = Vector2(420, list.size() * ROW + FOOT)
	return l

func _draw() -> void:
	if cohorts.is_empty():
		return
	var first: int = cohorts.map(func(c: Dictionary) -> int: return int(c.born)).min()
	var span := maxf(now - first, 1.0)
	var room := size.x - LABEL - SIDE * 0.5
	var at := func(year: float) -> float: return LABEL + room * clampf((year - first) / span, 0.0, 1.0)
	for d in range(ceili(first / 10.0) * 10, now + 1, 10):
		var x := roundf(at.call(d))
		draw_rect(Rect2(x, 0, 1, size.y - FOOT), Look.NIGHT_RULE)
		if d % 20 == 0:
			Drawn.put(self, Look.ui, Vector2(x - 24.0, size.y - 4.0), str(d), HORIZONTAL_ALIGNMENT_CENTER, 48, 13, Look.TEXT_DIM)
	for i in cohorts.size():
		var c: Dictionary = cohorts[i]
		var y := i * ROW
		var mid := y + ROW * 0.5
		Drawn.put(self, Look.ui_bold, Vector2(0, mid + 5.0), "%d–%d" % [int(c.born), int(c.until)], HORIZONTAL_ALIGNMENT_LEFT, LABEL, 15, Look.TEXT)
		var from: float = at.call(float(c.born))
		var grown: float = at.call(float(c.until))
		draw_rect(Rect2(from, mid - 5.0, grown - from, 10), Look.RULE)
		draw_rect(Rect2(grown, mid - 1.5, at.call(now) - grown, 3), Look.RULE)
		var edge := -100.0
		var marks: Array = c.marks.duplicate()
		marks.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.year) < int(b.year))
		for m: Dictionary in marks:
			var name := Emblems.of(Emblems.MARKS, m.kind, "paper")
			var w := Sign.wide(name, SIDE)
			var x := maxf(at.call(float(m.year)) - w * 0.5, edge + 4.0)
			edge = x + w
			draw_rect(Rect2(x - 3.0, mid - SIDE * 0.5 - 2.0, w + 6.0, SIDE + 4.0), Look.SHEET)
			Sign.put(self, name, Vector2(x, mid - SIDE * 0.5), SIDE, ink if float(m.weight) >= 0.2 else Look.TEXT_DIM)
