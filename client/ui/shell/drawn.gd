class_name Drawn
extends RefCounted

const KEY := "cut"

static func put(on: CanvasItem, font: Font, at: Vector2, words: String, how: HorizontalAlignment, room: float, px: int, ink: Color) -> void:
	on.draw_string(font, at, words, how, room, px, ink)
	note(on, words, font.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x, room)

static func note(on: CanvasItem, words: String, need: float, room: float) -> void:
	var list: Dictionary = on.get_meta(KEY, {})
	if room > 0.0 and need > room + 1.0:
		list[words] = room
	else:
		list.erase(words)
	on.set_meta(KEY, list)
