extends MultiMeshInstance3D

func setup(store: RefCounted, m: ShaderMaterial) -> void:
	var raw: PackedFloat32Array = (store.blobs.symbols as PackedByteArray).to_float32_array()
	store.blobs.erase("symbols")
	var n := raw.size() / 5
	var out := PackedFloat32Array()
	out.resize(n * 16)
	for i in n:
		var a := i * 5
		var b := i * 16
		out[b] = 1.0
		out[b + 5] = 1.0
		out[b + 10] = 1.0
		out[b + 11] = raw[a + 1]
		out[b + 12] = raw[a + 3]
		out[b + 13] = raw[a + 4]
		out[b + 14] = raw[a + 2]
		out[b + 15] = raw[a]
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	multimesh.mesh = _quad()
	multimesh.instance_count = n
	multimesh.buffer = out
	material_override = m
	custom_aabb = AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

func _quad() -> ArrayMesh:
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(-0.5, 0, -0.5), Vector3(0.5, 0, -0.5), Vector3(0.5, 0, 0.5), Vector3(-0.5, 0, 0.5)])
	a[Mesh.ARRAY_TEX_UV] = PackedVector2Array([Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 1)])
	a[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 0, 2, 3])
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	return m
