class_name Tape
extends Control

const PACE := 46.0
const APART := 44.0
var items: Array = []
var _from := 0.0
var _long := 0.0
var _at := -1

static func of(list: Array) -> Tape:
	var t := Tape.new()
	t.set_meta("elastic", true)
	t.clip_contents = true
	t.mouse_filter = Control.MOUSE_FILTER_PASS
	for e: Dictionary in list:
		var words := RecordPage.brief(e)
		var date := I18n.date(int(e.date))
		var wide := 28.0 + Look.ui.get_string_size(date, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 10.0 + Look.ui_medium.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 16).x
		t.items.append({"sign": RecordPage.sign_for(str(e.key)), "date": date, "words": words, "at": t._long, "wide": wide, "great": float(e.importance) >= 60.0, "id": int(e.id)})
		t._long += wide + APART
	return t

func _process(dt: float) -> void:
	if not is_visible_in_tree() or items.is_empty() or _long <= size.x:
		return
	if Rect2(Vector2.ZERO, size).has_point(get_local_mouse_position()):
		return
	_from = fposmod(_from + PACE * dt, _long)
	queue_redraw()

func _draw() -> void:
	var y := roundf(size.y * 0.5 + 5.5)
	for turn: float in [0.0, _long] if _long > size.x else [0.0]:
		for x: Dictionary in items:
			var at: float = x.at + turn - _from
			if at > size.x or at + x.wide < 0.0:
				continue
			Sign.put(self, x.sign, Vector2(at, size.y * 0.5 - 9.0), 18.0, Look.TEXT if x.great else Look.TEXT_DIM)
			draw_string(Look.ui, Vector2(at + 28.0, y), x.date, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.TEXT_DIM)
			draw_string(Look.ui_medium, Vector2(at + 38.0 + Look.ui.get_string_size(x.date, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x, y), x.words, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, Look.TEXT)
