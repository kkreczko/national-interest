class_name FaceSign
extends Control

const DIR := "res://assets/cast/signs/"
const PLAIN := Color("5b6470")
const BADGES := {
	"head_of_state": "star", "head_of_government": "star",
	"army_chief": "chevrons", "intelligence_chief": "chevrons", "defense": "chevrons", "interior": "chevrons",
}
const LEAST := 0.27
const MOST := 0.82
const TURN := 0.42
const CHROMA := [0.7, 0.95, 1.0, 0.6, 0.12]
static var _inks := {}
static var _materials := {}

static func of(p: Dictionary, side := 40.0, colour: Variant = null, office := "", ring: Variant = null) -> FaceSign:
	var w := FaceSign.new()
	var seed := int(p.get("face", 0))
	var ground: Color = PLAIN if colour == null else Color(colour)
	w.custom_minimum_size = Vector2(side, side)
	w.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	w.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	w.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var face := _layer(Portrait.pick(seed, bool(p.get("female", false)), int(p.get("age", 50)), Portrait.home(p), str(p.get("role", "")), DIR), _material(ground, ring, side))
	face.flip_h = (seed / 7) % 2 == 1
	w.add_child(face)
	var badge := badge_of(office if office != "" else str(p.get("office", "")))
	if badge != "":
		w.add_child(_layer(load(DIR + "badges/%s.webp" % badge), _material(ground, null, side)))
	return w

static func badge_of(office: String) -> String:
	return BADGES.get(office, "")

static func _layer(image: Texture2D, material: ShaderMaterial) -> TextureRect:
	var t := TextureRect.new()
	t.texture = image
	t.material = material
	t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	t.mouse_filter = Control.MOUSE_FILTER_IGNORE
	t.set_anchors_preset(Control.PRESET_FULL_RECT)
	return t

static func _material(ground: Color, ring: Variant, side: float) -> ShaderMaterial:
	var width := maxf(1.0, side / 40.0) if ring != null else 0.0
	var key := "%s %s %s" % [ground.to_html(false), "" if ring == null else Color(ring).to_html(), width]
	var held: WeakRef = _materials.get(key)
	if held != null and held.get_ref() != null:
		return held.get_ref()
	var m := ShaderMaterial.new()
	m.shader = load("res://ui/widgets/face_sign.gdshader")
	m.set_shader_parameter("inks", inks(ground).map(func(c: Color) -> Vector3: return Vector3(c.r, c.g, c.b)))
	m.set_shader_parameter("ring", Color.TRANSPARENT if ring == null else Color(ring))
	m.set_shader_parameter("ring_width", width)
	_materials[key] = weakref(m)
	return m

static func inks(colour: Color) -> Array:
	var key := colour.to_html(false)
	if not _inks.has(key):
		var lab := _lab(colour)
		var ground := clampf(lab.x, LEAST, MOST)
		var shade := ground * 0.72 if ground >= TURN else ground + 0.25
		var top := maxf(ground, shade)
		var levels := [ground * 0.38, shade, ground, top + (0.975 - top) * 0.55, 0.975]
		var out := []
		for i in 5:
			out.append(_colour(Vector3(levels[i], lab.y * CHROMA[i], lab.z * CHROMA[i])))
		_inks[key] = out
	return _inks[key]

static func _lab(c: Color) -> Vector3:
	var l := c.srgb_to_linear()
	var a := pow(0.4122214708 * l.r + 0.5363325363 * l.g + 0.0514459929 * l.b, 1.0 / 3.0)
	var b := pow(0.2119034982 * l.r + 0.6806995451 * l.g + 0.1073969566 * l.b, 1.0 / 3.0)
	var d := pow(0.0883024619 * l.r + 0.2817188376 * l.g + 0.6299787005 * l.b, 1.0 / 3.0)
	return Vector3(0.2104542553 * a + 0.7936177850 * b - 0.0040720468 * d, 1.9779984951 * a - 2.4285922050 * b + 0.4505937099 * d, 0.0259040371 * a + 0.7827717662 * b - 0.8086757660 * d)

static func _colour(lab: Vector3) -> Color:
	var a := pow(lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z, 3.0)
	var b := pow(lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z, 3.0)
	var d := pow(lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z, 3.0)
	return Color(4.0767416621 * a - 3.3077115913 * b + 0.2309699292 * d, -1.2684380046 * a + 2.6097574011 * b - 0.3413193965 * d, -0.0041960863 * a - 0.7034186147 * b + 1.7076147010 * d).clamp().linear_to_srgb()
