class_name PriceChart
extends LineChart

var marks: Array = []
var unit := ""

func mark(list: Array) -> void:
	marks = list
	queue_redraw()

func _label(v: float) -> String:
	return I18n.num(v, 2 if absf(v) < 100 else 0) + unit

func _draw() -> void:
	super()
	if series.is_empty():
		return
	var vals: Array = series.values()[0]
	if vals.size() < 2:
		return
	var lo: float = vals.min()
	var hi: float = vals.max()
	if hi - lo < 1e-6:
		return
	var pad := (hi - lo) * 0.08
	lo -= pad
	hi += pad
	var area := Rect2(4, 8, size.x - 66, size.y - 30)
	var step := area.size.x / (vals.size() - 1)
	var near := -1
	for i in marks.size():
		var at := int(marks[i].date) - start
		if at < 0 or at >= vals.size():
			continue
		var p := Vector2(area.position.x + at * step, area.end.y - area.size.y * (vals[at] - lo) / (hi - lo))
		draw_circle(p, 5, Look.CARD)
		draw_circle(p, 3.5, Look.GREEN if marks[i].change > 0 else Look.RED)
		if _mouse >= 0 and absf(_mouse - p.x) < maxf(step, 6.0) and (near < 0 or absf(float(marks[i].change)) > absf(float(marks[near].change))):
			near = i
	if near < 0:
		return
	var m: Dictionary = marks[near]
	var s := "%s: %s%%" % [I18n.date(int(m.date)), Kit.signed(m.change)]
	if not m.why.is_empty():
		s += " · " + RichCard.plain(str(m.why[0].text))
	draw_string(Look.condensed, Vector2(area.position.x + 4, area.end.y - 6), s, HORIZONTAL_ALIGNMENT_LEFT, area.size.x - 8, 14, Look.TEXT)
