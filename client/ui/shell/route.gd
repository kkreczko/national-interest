class_name Route
extends Control

const SIDE := 30.0
const FOOT := 40.0
var stops: Array = []

static func of(list: Array) -> Route:
	var r := Route.new()
	r.stops = list
	r.custom_minimum_size = Vector2(360, SIDE + FOOT)
	r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r.mouse_filter = Control.MOUSE_FILTER_PASS
	return r

func _tone(state: String) -> Color:
	return {"done": Look.TEXT, "now": Look.TEXT, "failed": Look.fill(Look.RED)}.get(state, Look.RULE)

func _draw() -> void:
	var room := size.x / maxi(stops.size(), 1)
	for i in stops.size():
		var s: Dictionary = stops[i]
		var c := Vector2(roundf((i + 0.5) * room), SIDE * 0.5)
		var ink := _tone(s.state)
		if i > 0:
			draw_rect(Rect2(c.x - room + SIDE * 0.5 + 4.0, c.y - 1.5, room - SIDE - 8.0, 3), ink if s.state != "ahead" else Look.NIGHT_RULE)
		if s.state in ["done", "failed"]:
			draw_circle(c, SIDE * 0.5, ink, true, -1, true)
		else:
			draw_arc(c, SIDE * 0.5 - 1.5, 0, TAU, 48, ink, 3.0, true)
		var tall := 16.0
		Sign.put(self, str(s.sign), c - Vector2(Sign.wide(str(s.sign), tall), tall) * 0.5, tall, Look.SHEET if s.state == "done" else Look.OVER if s.state == "failed" else ink)
		var y := SIDE + 16.0
		var bright: bool = s.state in ["now", "failed"]
		Drawn.put(self, Look.ui_bold if bright else Look.ui, Vector2(c.x - room * 0.5 + 2.0, y), str(s.name), HORIZONTAL_ALIGNMENT_CENTER, room - 4.0, 13, Look.TEXT if s.state != "ahead" else Look.TEXT_DIM)
		if str(s.get("note", "")) != "":
			Drawn.put(self, Look.ui, Vector2(c.x - room * 0.5 + 2.0, y + 17.0), str(s.note), HORIZONTAL_ALIGNMENT_CENTER, room - 4.0, 13, Look.TEXT_DIM)
