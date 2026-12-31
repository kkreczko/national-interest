class_name Sign
extends Control

const FILE := "res://assets/signs.json"
const GRID := 48.0
const STEPS := [8, 12, 16, 20, 24, 32, 36, 40, 48, 60, 64, 72, 84, 96, 120, 144, 192]
static var _shapes := {}
static var _made := {}
var sign := ""
var tall := 24.0
var tone := Look.TEXT

static func of(name: String, height := 24.0, color := Look.TEXT) -> Sign:
	var s := Sign.new()
	s.sign = name
	s.tall = height
	s.tone = color
	s.custom_minimum_size = Vector2(ceilf(wide(name, height)), height)
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	s.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	s.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return s

static func shapes() -> Dictionary:
	if _shapes.is_empty():
		_shapes = JSON.parse_string(FileAccess.get_file_as_string(FILE))
	return _shapes

static func wide(name: String, height: float) -> float:
	return height * float(shapes()[name][0]) / GRID

static func texture(name: String, pixels: int) -> Texture2D:
	var key := "%s/%d" % [name, pixels]
	if not _made.has(key):
		var shape: Array = shapes()[name]
		var im := Image.new()
		im.load_svg_from_string('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="48" viewBox="0 0 %d 48"><path fill="#fff" fill-rule="evenodd" d="%s"/></svg>' % [shape[0], shape[0], shape[1]], pixels / GRID)
		_made[key] = ImageTexture.create_from_image(im)
	return _made[key]

static func snapped_to(pixels: float) -> int:
	var best := maxi(roundi(pixels), 1)
	for s: int in STEPS:
		if s <= pixels + 1.5:
			best = s
	return best

static func put(on: CanvasItem, name: String, at: Vector2, height: float, color: Color, part := 1.0) -> void:
	var k := on.get_viewport().get_final_transform().get_scale().y
	var pixels := snapped_to(height * k)
	var t := texture(name, pixels)
	var home: Vector2 = on.get_global_transform().origin
	var spare := (height * k - pixels) * 0.5
	var spot := ((home + at) * k + Vector2(spare * float(shapes()[name][0]) / GRID, spare)).round() / k - home
	var whole := Vector2(t.get_size())
	var shown := Vector2(roundf(whole.x * part), whole.y)
	on.draw_texture_rect_region(t, Rect2(spot, shown / k), Rect2(Vector2.ZERO, shown), color)

func set_tone(c: Color) -> void:
	tone = c
	queue_redraw()

func _draw() -> void:
	put(self, sign, ((size - Vector2(wide(sign, tall), tall)) * 0.5).floor(), tall, tone)
