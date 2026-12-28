class_name Folk
extends RefCounted

static var _figures: Array = []

static func stand(on: CanvasItem, box: Rect2, woman: bool, tone: Color, part := 1.0) -> void:
	if part <= 0.02:
		return
	if _figures.is_empty():
		_figures = [Look.icon("unit_man"), Look.icon("unit_woman")]
	var t: Texture2D = _figures[1 if woman else 0]
	on.draw_texture_rect_region(t, Rect2(box.position, Vector2(box.size.x * part, box.size.y)), Rect2(0, 0, t.get_width() * part, t.get_height()), tone)
