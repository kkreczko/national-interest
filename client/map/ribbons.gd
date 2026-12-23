extends Node3D

const MODES := {"road": [2, 0.03], "rail": [4, 0.03], "pipeline_oil": [5, 0.028], "pipeline_gas": [6, 0.028], "power": [7, 0.008]}
const WIDE := 128
const TALL := 64
const LAYER_KIND := {"power": 7, "transport": 2}

var material: ShaderMaterial
var _cells: Array = []
var _edges: ImageTexture
var _image: Image
var _cell := 512.0
var _store: RefCounted
var _fresh := MeshInstance3D.new()
var _known := []

func setup(store: RefCounted, m: ShaderMaterial) -> void:
	material = m
	_store = store
	_cell = store.tables.ribbons.cell
	var verts: PackedByteArray = store.blobs.ribbon_vertex
	var custom: PackedByteArray = store.blobs.ribbon_custom
	var index: PackedByteArray = store.blobs.ribbon_index
	for c: Array in store.tables.ribbons.cells:
		var vo := int(c[2])
		var n := int(c[3])
		var mesh := _mesh(verts.slice(vo * 12, (vo + n) * 12).to_vector3_array(), custom.slice(vo * 16, (vo + n) * 16).to_float32_array(), index.slice(int(c[4]) * 4, (int(c[4]) + int(c[5])) * 4).to_int32_array())
		var node := MeshInstance3D.new()
		node.mesh = mesh
		node.material_override = m
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		node.custom_aabb = AABB(Vector3(c[0] * _cell - 60.0, -2, c[1] * _cell - 60.0), Vector3(_cell + 120.0, 20, _cell + 120.0))
		add_child(node)
		_cells.append([node, (float(c[0]) + 0.5) * _cell])
	_fresh.material_override = m
	_fresh.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_fresh.custom_aabb = AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
	add_child(_fresh)
	for n: String in ["ribbon_vertex", "ribbon_custom", "ribbon_index"]:
		store.blobs.erase(n)
	_image = Image.create_empty(WIDE, TALL, false, Image.FORMAT_RG8)
	for e: Array in store.tables.net.edges:
		_image.set_pixel(int(e[0]) % WIDE, int(e[0]) / WIDE, Color(0.5, float(e[5]) / 3.0, 0))
	_edges = ImageTexture.create_from_image(_image)
	material.set_shader_parameter("edges", _edges)

func feed(states: Dictionary) -> void:
	for i: int in states:
		if i < WIDE * TALL:
			_image.set_pixel(i % WIDE, i / WIDE, Color(clampf(states[i][0], 0.0, 1.0), clampf(states[i][1], 0.0, 1.0), 0))
	_edges.update(_image)

func extend(edges: Array) -> void:
	var ids := edges.map(func(e: Dictionary) -> int: return int(e.i))
	if ids == _known:
		return
	_known = ids
	var verts := PackedVector3Array()
	var custom := PackedFloat32Array()
	var index := PackedInt32Array()
	for e: Dictionary in edges:
		if not MODES.has(e.mode) or maxi(int(e.a), int(e.b)) >= _store.regions.size() or int(e.i) >= WIDE * TALL:
			continue
		var kind: Array = MODES[e.mode]
		var a: Vector2 = _store.town(int(e.a))
		var b: Vector2 = _store.town(int(e.b))
		b.x = a.x + wrapf(b.x - a.x, -4096.0, 4096.0)
		var way := b - a
		var bow := way.orthogonal() * (0.1 if int(e.i) % 2 == 0 else -0.1)
		var n := clampi(int(way.length() / 1.5) + 2, 3, 400)
		var code := float(int(kind[0]) + 1 + (int(e.i) + 1) * 16)
		for k in n:
			var t := float(k) / (n - 1)
			var on := a + way * t + bow * sin(t * PI)
			var across := (way + bow * cos(t * PI) * PI).normalized().orthogonal()
			for side: float in [1.0, -1.0]:
				verts.append(Vector3(on.x, kind[1], on.y))
				custom.append_array([across.x * side, across.y * side, t * way.length(), side * code])
			if k > 0:
				var c := verts.size() - 4
				index.append_array([c, c + 1, c + 2, c + 1, c + 3, c + 2])
	_fresh.mesh = _mesh(verts, custom, index) if not verts.is_empty() else null

func _mesh(verts: PackedVector3Array, custom: PackedFloat32Array, index: PackedInt32Array) -> ArrayMesh:
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = verts
	a[Mesh.ARRAY_CUSTOM0] = custom
	a[Mesh.ARRAY_INDEX] = index
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	return mesh

func highlight(layer: String, args: Dictionary) -> void:
	var kind: int = LAYER_KIND.get(layer, -1)
	match str(args.get("good", "")):
		"natural_gas":
			kind = 6
		"crude_oil", "fuel":
			kind = 5
		"electricity":
			kind = 7
	material.set_shader_parameter("spotlight", kind)

func track(focus: Vector2, span: float) -> void:
	_fresh.position.x = 8192.0 * roundf((focus.x - 4096.0) / 8192.0)
	var half := span * 1.4 + 60.0
	for c: Array in _cells:
		var x: float = c[1]
		var shift := 8192.0 * roundf((focus.x - x) / 8192.0)
		var node: MeshInstance3D = c[0]
		node.visible = absf(x + shift - focus.x) < half + _cell * 0.5
		if node.position.x != shift:
			node.position.x = shift
