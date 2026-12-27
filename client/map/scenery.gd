extends Node3D

const KINDS := ["house", "block", "office", "tower", "church", "landmark", "factory", "coal", "gas", "nuclear", "hydro", "turbine", "solar", "oil", "crane", "quay", "hangar", "radar", "pylon"]
const REACH := [120.0, 130.0, 170.0, 230.0, 130.0, 330.0, 190.0, 260.0, 220.0, 300.0, 220.0, 220.0, 170.0, 190.0, 210.0, 170.0, 170.0, 190.0, 42.0]
const SWELL := [0.25, 0.25, 0.4, 0.6, 0.5, 2.0, 0.9, 1.2, 1.0, 1.5, 1.0, 1.2, 0.5, 0.9, 1.1, 0.9, 1.0, 1.0, 0.0]
const BIG := AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
const FLOATS := 16

var density := 1.0
var smoke_on := true
var burning: Array = []
var trees: Array[MultiMeshInstance3D] = []
var _store: RefCounted
var _shade: RefCounted
var _sets: Array[MultiMeshInstance3D] = []
var _cells := {}
var _floats := PackedFloat32Array()
var _cell := 32.0
var _key := Vector3i(-99999, 0, 0)
var _smoke: MultiMeshInstance3D
var _stacks: Array = []
var _fresh: Array = []
var _queue: Array = []
var _centre := Vector2.ZERO
var _extent := 0.0
var _away := 0.0
var _broad := 1.0
var _side := 160

func setup(store: RefCounted, shade: RefCounted) -> void:
	_store = store
	_shade = shade
	_floats = (store.blobs.props as PackedByteArray).to_float32_array()
	store.blobs.erase("props")
	_cell = store.tables.props.cell
	for r: Array in store.tables.props.runs:
		_cells[Vector3i(int(r[0]), int(r[1]), int(r[2]))] = Vector2i(int(r[3]), int(r[4]))
	var maker: RefCounted = load("res://map/models.gd").new()
	for i in KINDS.size():
		var m: ShaderMaterial = shade.make("prop")
		m.set_shader_parameter("reach", REACH[i])
		m.set_shader_parameter("swell", SWELL[i])
		if KINDS[i] == "turbine":
			m.set_shader_parameter("spin", 1.7)
		_sets.append(_holder(maker.call(KINDS[i]), m, true))
	for i in 4:
		var m: ShaderMaterial = shade.make("tree")
		m.set_shader_parameter("needle", 1.0 if i % 2 == 0 else 0.0)
		var holder := _holder(maker.conifer() if i % 2 == 0 else maker.broadleaf(), m, false)
		if i >= 2:
			holder.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		trees.append(holder)
	_smoke = _holder(_puff(), shade.make("smoke", 4), true)
	_smoke.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	wood(160)

func wood(side: int) -> void:
	_side = side
	for i in 4:
		var far := i >= 2
		var n := side
		var m: ShaderMaterial = trees[i].material_override
		m.set_shader_parameter("side", maxi(n, 1))
		m.set_shader_parameter("spacing", 0.2 if not far else 0.58)
		m.set_shader_parameter("tall", 0.18 if not far else 0.46)
		trees[i].multimesh.instance_count = 0
		var across := ceili(n * _broad)
		m.set_shader_parameter("across", maxi(across, 1))
		trees[i].multimesh.instance_count = n * across
		trees[i].set_meta("on", n > 0)

func _holder(mesh: Mesh, m: ShaderMaterial, custom: bool) -> MultiMeshInstance3D:
	var node := MultiMeshInstance3D.new()
	node.multimesh = MultiMesh.new()
	node.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	node.multimesh.use_custom_data = custom
	node.multimesh.mesh = mesh
	node.material_override = m
	node.custom_aabb = BIG
	add_child(node)
	return node

func _puff() -> ArrayMesh:
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(-1, -1, 0), Vector3(1, -1, 0), Vector3(1, 1, 0), Vector3(-1, 1, 0)])
	a[Mesh.ARRAY_TEX_UV] = PackedVector2Array([Vector2(0, 1), Vector2(1, 1), Vector2(1, 0), Vector2(0, 0)])
	a[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 0, 2, 3])
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	return m

func track(focus: Vector2, span: float, broad := 1.0) -> void:
	if broad != _broad:
		_broad = broad
		wood(_side)
		_key = Vector3i(-99999, 0, 0)
	visible = span < 340.0
	if not visible:
		return
	var near := 1.0 - smoothstep(20.0, 34.0, span)
	var wide := smoothstep(18.0, 30.0, span) * (1.0 - smoothstep(58.0, 84.0, span))
	for i in 4:
		var s := near if i < 2 else wide
		trees[i].visible = s > 0.02 and trees[i].get_meta("on")
		if trees[i].visible:
			(trees[i].material_override as ShaderMaterial).set_shader_parameter("strength", s)
	var extent := clampf(span * 1.35, 24.0, 330.0)
	var step := clampf(extent * 0.12, 4.0, 32.0)
	var key := Vector3i(roundi(focus.x / step), roundi(focus.y / step), roundi(log(extent) * 4.0))
	if key != _key:
		_key = key
		_centre = focus
		_extent = extent + step * 2.0
		_away = span * 1.1
		_queue = range(KINDS.size())
		_fresh = []

func _process(_dt: float) -> void:
	if _queue.is_empty():
		return
	var t := Time.get_ticks_usec()
	while not _queue.is_empty() and Time.get_ticks_usec() - t < 1500:
		_fill(_queue.pop_back())
	if _queue.is_empty():
		_stacks = _fresh
		_puffs()

func _fill(kind: int) -> void:
	var pile := PackedFloat32Array()
	var reach := minf(REACH[kind], _extent * 1.6)
	if REACH[kind] > _away and (density >= 1.0 or kind > 1 or _extent < 70.0):
		var wide := int(8192.0 / _cell)
		var x0 := floori((_centre.x - reach * _broad) / _cell)
		var x1 := floori((_centre.x + reach * _broad) / _cell)
		var z0 := floori((_centre.y - minf(reach, _extent)) / _cell)
		var z1 := floori((_centre.y + minf(reach, _extent)) / _cell)
		for z in range(z0, z1 + 1):
			for x in range(x0, x1 + 1):
				var run: Variant = _cells.get(Vector3i(posmod(x, wide), z, kind))
				if run == null:
					continue
				var gap := Vector2(maxf(absf((x + 0.5) * _cell - _centre.x) - _cell * 0.5, 0.0), maxf(absf((z + 0.5) * _cell - _centre.y) - _cell * 0.5, 0.0))
				gap.x /= _broad
				if gap.length_squared() < reach * reach:
					pile.append_array(_floats.slice(run.x * FLOATS, (run.x + run.y) * FLOATS))
	var mm := _sets[kind].multimesh
	var n := pile.size() / FLOATS
	_sets[kind].visible = n > 0
	if n == 0:
		return
	if KINDS[kind] in ["coal", "nuclear", "factory", "gas"]:
		for k in mini(n, 60):
			_fresh.append([Vector2(pile[k * FLOATS + 3], pile[k * FLOATS + 11]), kind, pile[k * FLOATS + 5], Vector2(pile[k * FLOATS], pile[k * FLOATS + 2])])
	if mm.instance_count < n or mm.instance_count > n * 4 + 64:
		mm.instance_count = n + n / 4
	mm.visible_instance_count = n
	pile.resize(mm.instance_count * FLOATS)
	mm.buffer = pile

func _puffs() -> void:
	_smoke.visible = smoke_on
	if not smoke_on:
		return
	var out := PackedFloat32Array()
	for s: Array in _stacks:
		var kind: String = KINDS[s[1]]
		var tops: Array = {"coal": [Vector3(0.36, 0.6, -0.18), Vector3(0.36, 0.6, 0.32), Vector3(-0.42, 1.06, 0.36)], "nuclear": [Vector3(0.36, 0.74, -0.22), Vector3(-0.22, 0.74, -0.42)], "factory": [Vector3(-0.38, 0.96, 0.62)], "gas": [Vector3(0.3, 0.8, 0.0)]}[kind]
		for t: Vector3 in tops:
			var c: float = s[3].x
			var d: float = s[3].y
			var at: Vector2 = s[0] + Vector2(c * t.x + d * t.z, -d * t.x + c * t.z)
			var chimney := kind in ["factory", "gas"] or t.x < -0.4
			for k in 5:
				_add(out, at, s[2] * t.y, 0.03 if chimney else 0.075, k * 0.0286 + fposmod(at.x * 3.7, 1.0), 0.18 if chimney else 0.0, 0.55)
	for b: Array in burning:
		for k in 8:
			var at: Vector2 = b[0] + Vector2(cos(k * 2.4), sin(k * 2.4)) * 0.35 * (k % 3)
			_add(out, at, 0.02, 0.12, k * 0.018 + b[0].x, 1.0, clampf(b[1] * 1.6, 0.3, 1.0))
	var n := out.size() / FLOATS
	var mm := _smoke.multimesh
	mm.instance_count = n
	_smoke.visible = n > 0
	if n > 0:
		mm.buffer = out

func _add(out: PackedFloat32Array, at: Vector2, y: float, size: float, seed: float, dark: float, alpha: float) -> void:
	out.append_array([size, 0.0, 0.0, at.x, 0.0, size, 0.0, y, 0.0, 0.0, size, at.y, seed, dark, alpha, 0.0])

func burn(list: Array) -> void:
	burning = list
	_puffs()
