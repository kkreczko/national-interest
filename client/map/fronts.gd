extends MeshInstance3D

var wars: Array = []
var _store: RefCounted
var _verts := PackedVector3Array()
var _uvs := PackedVector2Array()
var _custom := PackedFloat32Array()

func setup(store: RefCounted, m: ShaderMaterial) -> void:
	_store = store
	material_override = m
	custom_aabb = AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

func refresh() -> void:
	var r: Dictionary = await Net.ask("nations.wars")
	if r.ok and r.result is Array:
		feed(r.result)

func feed(list: Array) -> void:
	wars = list
	_verts.clear()
	_uvs.clear()
	_custom.clear()
	for w: Dictionary in wars:
		if w.get("until") != null:
			continue
		for f: Array in w.get("front", []):
			_arrow(int(f[0]), clampf(absf(float(f[1])), 0.0, 1.0), w)
	if _verts.is_empty():
		mesh = null
		return
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = _verts
	a[Mesh.ARRAY_TEX_UV] = _uvs
	a[Mesh.ARRAY_CUSTOM0] = _custom
	var out := ArrayMesh.new()
	out.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	mesh = out

func _index(x: Variant) -> int:
	if x is Dictionary:
		return int(x.get("id", x.get("country", -1)))
	return int(x)

func _arrow(region: int, progress: float, w: Dictionary) -> void:
	var target := _centre(region)
	var home: int = _store.owner_of[region]
	var attackers: Array = w.get("attackers", []).map(_index)
	var side: Array = w.get("defenders", []).map(_index) if home in attackers else attackers
	var from := Vector2.INF
	var best := INF
	for i in _store.owner_of.size():
		if _store.owner_of[i] in side:
			var p := _centre(i)
			p.x += 8192.0 * roundf((target.x - p.x) / 8192.0)
			var d := p.distance_to(target)
			if d < best:
				best = d
				from = p
	if from == Vector2.INF:
		return
	var way := (target - from).normalized()
	var long := clampf(best * 0.75, 5.0, 60.0)
	var end := target + way * long * 0.1
	var start := end - way * long * (0.55 + 0.45 * progress)
	var bow := Vector2(-way.y, way.x) * long * 0.16
	var width := clampf(long * 0.075, 0.6, 3.2)
	var n := 22
	var last_l := Vector2.ZERO
	var last_r := Vector2.ZERO
	for i in n + 1:
		var t := float(i) / n
		var on := start.lerp(end, t) + bow * sin(t * PI)
		var d := ((end - start) + bow * cos(t * PI) * PI).normalized()
		var body := width * lerpf(0.45, 1.0, t) if t < 0.78 else width * 2.3 * (1.0 - t) / 0.22
		var side_v := Vector2(-d.y, d.x) * body
		if i > 0:
			if i == int(ceil(n * 0.78)):
				var wide := Vector2(-d.y, d.x) * width * 2.3
				last_l = on + wide - d * 0.01
				last_r = on - wide - d * 0.01
				side_v = wide * 0.999
			_strip(last_l, last_r, on + side_v, on - side_v, float(i - 1) / n, t, target)
		last_l = on + side_v
		last_r = on - side_v

func _strip(a: Vector2, b: Vector2, c: Vector2, d: Vector2, t0: float, t1: float, anchor: Vector2) -> void:
	for p: Array in [[a, t0, 0.0], [b, t0, 1.0], [d, t1, 1.0], [a, t0, 0.0], [d, t1, 1.0], [c, t1, 0.0]]:
		_verts.append(Vector3(p[0].x, 0, p[0].y))
		_uvs.append(Vector2(p[1], p[2]))
		_custom.append_array([anchor.x, p[1], 1.0, 0.0])

func _centre(i: int) -> Vector2:
	var l: Array = _store.atlas.region_labels[i]
	return Vector2(l[0], l[1])
