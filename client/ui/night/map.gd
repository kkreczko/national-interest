class_name NightMap
extends Plate

signal over(region: int)
const WIDE := 1024
const SMALLEST := 58.0
var night: NightBook
var country := -1
var at := 0.0
var _picture: Image
var _paint: ImageTexture
var _marks := Marks.new()
var _under := -1

static func make(from: RefCounted, book: NightBook) -> NightMap:
	var m := NightMap.new()
	m.night = book
	m.country = int(book.g.country)
	m.whose = m.country
	m.dress(from, "state")
	m._picture = Image.create_empty(WIDE, 3, false, Image.FORMAT_RGBAF)
	m._paint = ImageTexture.create_from_image(m._picture)
	(m.material as ShaderMaterial).set_shader_parameter("regions", m._paint)
	m.resized.connect(m._fit)
	m.clip_contents = true
	m._marks.of = m
	m._marks.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	m._marks.mouse_filter = Control.MOUSE_FILTER_IGNORE
	m.add_child(m._marks)
	return m

func show_at(t: float) -> void:
	at = t
	var away := Color(Look.CARD).srgb_to_linear()
	for i: int in store.regions.size():
		var mine: bool = store.owner_of[i] == country
		_picture.set_pixel(i, 0, Color(away.r, away.g, away.b, 0.0 if mine else 0.85))
		_picture.set_pixel(i, 1, Color(0, 0, 0, 0))
		_picture.set_pixel(i, 2, Color(float(store.owner_of[i]), 0, 0, 0))
	for r in night.regions.size():
		var id := int(night.regions[r].id)
		var x := night.region(t, r)
		var said: Array = x.votes if float(x.counted) > 0.0 else x.exit
		var best := -1
		for j in said.size():
			if float(said[j]) > 0.0 and (best < 0 or float(said[j]) > float(said[best])):
				best = j
		if best < 0:
			continue
		var ink := night.tone(best).srgb_to_linear()
		if float(x.counted) > 0.0:
			_picture.set_pixel(id, 0, Color(ink.r, ink.g, ink.b, 0.35 + 0.6 * float(x.counted)))
		else:
			_picture.set_pixel(id, 1, Color(ink.r, ink.g, ink.b, 1.0))
	_paint.update(_picture)
	_marks.queue_redraw()

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var i: int = store.pick(frame.position + e.position / size * frame.size)
		var found := night.regions.find_custom(func(x: Dictionary) -> bool: return int(x.id) == i)
		if found != _under:
			_under = found
			over.emit(found)
			_marks.queue_redraw()

class Marks extends Control:
	var of: NightMap

	func _draw() -> void:
		if of.night == null or of.frame.size.x <= 0.0:
			return
		var spots: Array = []
		for r in of.night.regions.size():
			var at: Vector2 = (of.store.town(int(of.night.regions[r].id)) - of.frame.position) / of.frame.size * size
			spots.append([r, at, of.night.region(of.at, r)])
		spots.sort_custom(func(a: Array, b: Array) -> bool: return float(a[2].all) > float(b[2].all))
		var taken: Array = []
		for s: Array in spots:
			var p: Vector2 = s[1]
			var x: Dictionary = s[2]
			var room := Rect2(p - Vector2(NightMap.SMALLEST, 15), Vector2(NightMap.SMALLEST * 2.0, 44))
			if not Rect2(Vector2.ZERO, size).has_point(p) or taken.any(func(t: Rect2) -> bool: return t.intersects(room)):
				continue
			taken.append(room)
			draw_circle(p, 11.0, Color(Look.PAPER, 0.75), true, -1, true)
			draw_arc(p, 9.0, 0.0, TAU, 40, Look.RULE, 2.0, true)
			if float(x.counted) > 0.0:
				draw_arc(p, 9.0, -PI * 0.5, -PI * 0.5 + TAU * float(x.counted), 40, Look.TEXT, 4.0, true)
			var said: Array = x.votes if float(x.counted) > 0.0 else x.exit
			var best := 0
			for j in said.size():
				if float(said[j]) > float(said[best]):
					best = j
			if float(said[best]) <= 0.0:
				continue
			var line := "%s %s" % [of.night.short(best), I18n.num(float(said[best]) * 100.0, 0)]
			var wide := Look.ui_bold.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, 15).x
			var to := Vector2(clampf(p.x - wide * 0.5, 4.0, size.x - wide - 4.0), p.y + 27.0)
			draw_string_outline(Look.ui_bold, to, line, HORIZONTAL_ALIGNMENT_LEFT, -1, 15, 6, Color(Look.PAPER, 0.9))
			draw_string(Look.ui_bold, to, line, HORIZONTAL_ALIGNMENT_LEFT, -1, 15, Look.TEXT)
