class_name Office
extends Control

const DIR := "res://assets/rooms/"
const BEHIND := ["paul_lobe_haus", "reading_room", "large_corridor"]
const WIDE := 3.4
const ROOMS := {
	"gilded": {"middle": 0.5, "seat": 0.17, "top": 0.1, "light": Color(1.0, 0.98, 0.96)},
	"marble": {"middle": 0.37, "seat": 0.33, "top": 0.35, "light": Color(0.94, 0.97, 1.02)},
	"tent": {"middle": 0.46, "seat": 0.33, "top": 0.2, "light": Color(0.93, 0.95, 0.92)},
	"cell": {"middle": 0.36, "seat": 0.2, "top": 0.88, "light": Color(0.93, 0.96, 1.0)},
}
static var skin := ""
static var _cuts: ZIPReader
var _room: Texture2D
var _set: Dictionary

static func has(name: String) -> bool:
	return ROOMS.has(name)

static func band(who: Dictionary, name: String) -> Office:
	var o := Office.new()
	o._set = ROOMS[name]
	o._room = load(DIR + name + ".webp")
	o.clip_contents = true
	o.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	o.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	var p := Portrait.of(who, 100)
	p.seat(paint(p.image(), name, p.turned(), false))
	o.add_child(p)
	o.resized.connect(o._place.bind(p))
	return o

static func paint(image: Texture2D, name: String, turned: bool, filled := true, printed := false) -> ShaderMaterial:
	var got := _cut(image)
	if got.is_empty():
		return null
	var room: Texture2D = load(DIR + name + ".webp")
	var m := ShaderMaterial.new()
	m.shader = load("res://ui/widgets/office.gdshader")
	var wide := 0.8 * room.get_height() / room.get_width()
	var light: Color = ROOMS[name].light
	var all := {"cut": got.cut, "behind": got.behind, "room": room, "part": Vector4(ROOMS[name].middle - wide / 2.0, 0.0, wide, 1.0), "light": Vector3(light.r, light.g, light.b), "turned": turned, "filled": filled, "printed": printed}
	for k: String in all:
		m.set_shader_parameter(k, all[k])
	return m

static func _cut(image: Texture2D) -> Dictionary:
	if image == null:
		return {}
	if _cuts == null:
		_cuts = ZIPReader.new()
		if _cuts.open(DIR + "cut.zip") != OK:
			_cuts = null
			return {}
	for b: String in BEHIND:
		var path := b + "/" + image.resource_path.get_file()
		if _cuts.file_exists(path):
			var i := Image.new()
			i.load_webp_from_buffer(_cuts.read_file(path))
			return {"cut": ImageTexture.create_from_image(i), "behind": load(DIR + "behind_" + b + ".webp")}
	return {}

func _place(p: Portrait) -> void:
	custom_minimum_size.y = roundf(size.x / WIDE)
	p.size = Vector2(size.y * 0.8, size.y)
	p.position = Vector2(roundf(size.x * float(_set.seat) - p.size.x / 2.0), 0.0)
	queue_redraw()

func _draw() -> void:
	var s := _room.get_size()
	var tall := s.x * size.y / maxf(size.x, 1.0)
	draw_texture_rect_region(_room, Rect2(Vector2.ZERO, size), Rect2(0.0, (s.y - tall) * float(_set.top), s.x, tall))
