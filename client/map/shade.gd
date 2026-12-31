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
	for c: Array in [["ink", Look.INK], ["paper", Look.PAPER], ["desk", Look.DESK_DEEP], ["sea", Look.SEA], ["deep", Look.SEA_DEEP], ["alarm", Look.RED], ["mark", Color(Looks.LAND.mark)], ["steel", Look.BLUE]]:
		m.set_shader_parameter(c[0], c[1])
	for k: String in ["land", "border", "within", "coast"]:
		m.set_shader_parameter("map_" + k, Color(Looks.LAND[k]))
	for k: String in ["border_width", "within_width", "within_ink", "within_band", "within_wash", "coast_width", "river", "regions"]:
		m.set_shader_parameter("map_" + k, float(Looks.LAND[k]))

func put(name: String, value: Variant) -> void:
	for m in _all:
		m.set_shader_parameter(name, value)
