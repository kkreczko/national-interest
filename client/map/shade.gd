extends RefCounted

var _all: Array[ShaderMaterial] = []

func make(name: String, priority := 0) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = load("res://map/shaders/%s.gdshader" % name)
	m.render_priority = priority
	_all.append(m)
	_colours(m)
	return m

func _colours(m: ShaderMaterial) -> void:
	for c: Array in [["ink", Look.INK], ["paper", Look.PAPER], ["desk", Look.DESK_DEEP], ["sea", Look.SEA], ["deep", Look.SEA_DEEP], ["alarm", Look.RED], ["mark", Color(Look.land.mark) if Look.plain else Look.BRASS], ["steel", Look.BLUE], ["moss", Look.GREEN]]:
		m.set_shader_parameter(c[0], c[1])
	if Look.plain:
		_plain(m)

func _plain(m: ShaderMaterial) -> void:
	m.set_shader_parameter("plain", true)
	for k: String in ["land", "border", "within", "coast"]:
		m.set_shader_parameter("map_" + k, Color(Look.land[k]))
	m.set_shader_parameter("map_lanes", float(Look.land.get("lanes", 0.4)))
	m.set_shader_parameter("map_lakes", float(Look.land.get("lakes", 1.0)))
	m.set_shader_parameter("map_regions", float(Look.land.get("regions", 0.0)))
	for k: String in ["fill", "band", "hills", "border_width", "within_width", "coast_width", "shelf", "river", "halo"]:
		m.set_shader_parameter("map_" + k, float(Look.land[k]))

func put(name: String, value: Variant) -> void:
	for m in _all:
		m.set_shader_parameter(name, value)
