extends MultiMeshInstance3D

const CELLS := 64
const STEPS := 2.2
const TOP := 2048.0
const LIMIT := 512

var material: ShaderMaterial
var smallest := 16.0
var tiles := 0
var _buffer := PackedFloat32Array()
var _eye := Vector3.ZERO
var _planes: Array[Plane] = []
var _height := 14.0

func setup(m: ShaderMaterial) -> void:
	material = m
	material.set_shader_parameter("cells", float(CELLS))
	material.set_shader_parameter("steps", STEPS)
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = _patch()
	multimesh.instance_count = LIMIT
	multimesh.visible_instance_count = 0
	material_override = material
	custom_aabb = AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_buffer.resize(LIMIT * 12)

func _patch() -> ArrayMesh:
	var v := PackedVector3Array()
	var idx := PackedInt32Array()
	for z in CELLS + 1:
		for x in CELLS + 1:
			v.append(Vector3(float(x) / CELLS, 0, float(z) / CELLS))
	for z in CELLS:
		for x in CELLS:
			var a := z * (CELLS + 1) + x
			var b := a + CELLS + 1
			if (x + z) % 2 == 0:
				idx.append_array([a, a + 1, b + 1, a, b + 1, b])
			else:
				idx.append_array([a, a + 1, b, a + 1, b + 1, b])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = v
	arrays[Mesh.ARRAY_INDEX] = idx
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh

func track(camera: Camera3D, focus: Vector2, reach: float, rise: float) -> void:
	_eye = camera.global_position
	_planes = camera.get_frustum()
	_height = 14.0 * rise
	tiles = 0
	var x0 := floori((focus.x - reach) / TOP)
	var x1 := floori((focus.x + reach) / TOP)
	var z0 := floori((focus.y - reach) / TOP)
	var z1 := floori((focus.y + reach) / TOP)
	for z in range(z0, z1 + 1):
		for x in range(x0, x1 + 1):
			_walk(x * TOP, z * TOP, TOP)
	multimesh.buffer = _buffer
	multimesh.visible_instance_count = tiles

func _walk(x: float, z: float, size: float) -> void:
	var c := Vector3(x + size * 0.5, _height * 0.5, z + size * 0.5)
	var h := Vector3(size * 0.5, _height * 0.5 + 0.1, size * 0.5)
	for p in _planes:
		if p.normal.dot(c) - p.d > absf(p.normal.x) * h.x + absf(p.normal.y) * h.y + absf(p.normal.z) * h.z:
			return
	if size > smallest:
		var dx := maxf(absf(_eye.x - c.x) - h.x, 0.0)
		var dz := maxf(absf(_eye.z - c.z) - h.z, 0.0)
		var reach := size * 0.5 * STEPS
		if dx * dx + dz * dz + _eye.y * _eye.y < reach * reach:
			var s := size * 0.5
			_walk(x, z, s)
			_walk(x + s, z, s)
			_walk(x, z + s, s)
			_walk(x + s, z + s, s)
			return
	if tiles >= LIMIT:
		return
	var at := tiles * 12
	_buffer[at] = size
	_buffer[at + 3] = x
	_buffer[at + 5] = size
	_buffer[at + 10] = size
	_buffer[at + 11] = z
	tiles += 1
