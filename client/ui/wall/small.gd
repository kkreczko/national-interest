class_name Small
extends Button

const TALL := 260.0
var tiles: Array = []
var _places := {}

static func of(list: Array) -> Small:
	var s := Small.new()
	s.tiles = list
	s.focus_mode = Control.FOCUS_NONE
	s.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	s.custom_minimum_size = Vector2(300, TALL)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for st in ["normal", "hover", "pressed"]:
		s.add_theme_stylebox_override(st, Look.empty())
	for i in list.size():
		list[i].id = i + 1
	s._places = Pack.lay(list, Pack.WIDE)
	return s

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.CARD if is_hovered() else Look.PAPER)
	var one := Vector2((size.x + 3.0) / Pack.WIDE, (size.y + 3.0) / maxf(Pack.rows(_places), 1.0))
	for t: Dictionary in tiles:
		var at: Rect2i = _places[t.id]
		var r := Rect2(Vector2(at.position) * one, Vector2(at.size) * one - Vector2(3, 3))
		var ink := _ink(t)
		draw_rect(r, Look.NIGHT_RULE if is_hovered() else Look.CARD)
		draw_rect(Rect2(r.position, Vector2(r.size.x, 2)), ink)
		_mark(t, r.grow_individual(-5, -8, -5, -5), ink)

func _ink(t: Dictionary) -> Color:
	match str(t.kind):
		"page": return Views.room(str(t.panel), str(t.tab))
		"figure": return Book.ink(str(t.get("room", "economy")))
		"map": return Look.TEXT
	return Book.ink("record")

func _mark(t: Dictionary, r: Rect2, ink: Color) -> void:
	if r.size.x < 8.0 or r.size.y < 4.0:
		return
	match str(t.kind):
		"map":
			Sign.put(self, "globe", r.get_center() - Vector2(14, 14), 28.0, Look.RULE)
		"news":
			var y := r.position.y
			while y < r.end.y - 1.0:
				draw_rect(Rect2(r.position.x, y, r.size.x * (0.9 if int(y) % 2 == 0 else 0.7), 2), Look.RULE)
				y += 6.0
		"page":
			for i in 4:
				var tall: float = r.size.y * [0.45, 0.8, 0.6, 1.0][i]
				draw_rect(Rect2(r.position.x + r.size.x * i / 4.0, r.end.y - tall, r.size.x / 4.0 - 3.0, tall), Look.RULE)
		_:
			var run := PackedVector2Array()
			for i in 5:
				run.append(r.position + Vector2(r.size.x * i / 4.0, r.size.y * [0.8, 0.5, 0.65, 0.25, 0.1][i]))
			draw_polyline(run, ink, 1.5, true)
