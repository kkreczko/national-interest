class_name Colonnade
extends Control

const ROOF := 46.0
const FOOT := 12.0
const HEAD := 9.0
const FLUTES := 5
var items: Array = []
var weakest := 0.5

static func of(list: Array) -> Colonnade:
	var c := Colonnade.new()
	c.items = list
	c.custom_minimum_size = Vector2(420, 232)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	return c

func _draw() -> void:
	if items.is_empty():
		return
	var top := ROOF + 10.0
	var floor_y := size.y - FOOT
	draw_colored_polygon(PackedVector2Array([Vector2(size.x * 0.5, 0), Vector2(size.x, ROOF - 6.0), Vector2(0, ROOF - 6.0)]), Look.TEXT)
	draw_rect(Rect2(6, ROOF - 3.0, size.x - 12.0, 9), Look.TEXT)
	draw_rect(Rect2(0, floor_y, size.x, 5), Look.TEXT)
	draw_rect(Rect2(8, floor_y - 5.0, size.x - 16.0, 3), Look.TEXT)
	var room := size.x / items.size()
	var tall := floor_y - 7.0 - top
	for i in items.size():
		var power := clampf(float(items[i].power), 0.0, 1.0)
		var loyal := clampf(float(items[i].loyalty), 0.0, 1.0)
		var wide := roundf(lerpf(26.0, room * 0.86, power))
		var x := roundf((i + 0.5) * room - wide * 0.5)
		var ink := Look.TEXT if loyal >= weakest else Look.fill(Look.RED)
		draw_rect(Rect2(x - 5.0, top, wide + 10.0, HEAD), ink)
		draw_rect(Rect2(x - 5.0, top + tall - HEAD, wide + 10.0, HEAD), ink)
		var shaft := tall - HEAD * 2.0
		var full := roundf(shaft * loyal)
		draw_rect(Rect2(x, top + HEAD, wide, shaft), Look.NIGHT_RULE)
		draw_rect(Rect2(x, top + HEAD + shaft - full, wide, full), ink)
		var lines := clampi(int(wide / 13.0), 1, 12)
		for k in lines:
			draw_rect(Rect2(roundf(x + wide * (k + 1.0) / (lines + 1.0)) - 1.0, top + HEAD, 2, shaft), Look.SHEET)
