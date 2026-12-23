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
	for c: Array in [["ink", Look.INK], ["paper", Look.PAPER], ["desk", Look.DESK_DEEP], ["sea", Look.SEA], ["deep", Look.SEA_DEEP], ["alarm", Look.RED], ["mark", Look.BRASS], ["steel", Look.BLUE], ["moss", Look.GREEN]]:
		m.set_shader_parameter(c[0], c[1])

func put(name: String, value: Variant) -> void:
	for m in _all:
		m.set_shader_parameter(name, value)
