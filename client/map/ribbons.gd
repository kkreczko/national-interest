extends Node3D

const LAYER_KIND := {"power": 7, "transport": 2}

var material: ShaderMaterial
var _cells: Array = []
var _edges: ImageTexture
var _image: Image
var _cell := 512.0

func setup(store: RefCounted, m: ShaderMaterial) -> void:
	material = m
	_cell = store.tables.ribbons.cell
	var verts: PackedByteArray = store.blobs.ribbon_vertex
	var custom: PackedByteArray = store.blobs.ribbon_custom
	var index: PackedByteArray = store.blobs.ribbon_index
	for c: Array in store.tables.ribbons.cells:
		var a := []
		a.resize(Mesh.ARRAY_MAX)
		var vo := int(c[2])
		var n := int(c[3])
		a[Mesh.ARRAY_VERTEX] = verts.slice(vo * 12, (vo + n) * 12).to_vector3_array()
		a[Mesh.ARRAY_CUSTOM0] = custom.slice(vo * 16, (vo + n) * 16).to_float32_array()
		a[Mesh.ARRAY_INDEX] = index.slice(int(c[4]) * 4, (int(c[4]) + int(c[5])) * 4).to_int32_array()
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
		var node := MeshInstance3D.new()
		node.mesh = mesh
		node.material_override = m
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		node.custom_aabb = AABB(Vector3(c[0] * _cell - 60.0, -2, c[1] * _cell - 60.0), Vector3(_cell + 120.0, 20, _cell + 120.0))
		add_child(node)
		_cells.append([node, (float(c[0]) + 0.5) * _cell])
	for n: String in ["ribbon_vertex", "ribbon_custom", "ribbon_index"]:
		store.blobs.erase(n)
	_image = Image.create_empty(128, 40, false, Image.FORMAT_RG8)
	for e: Array in store.tables.net.edges:
		_image.set_pixel(int(e[0]) % 128, int(e[0]) / 128, Color(0.5, float(e[5]) / 3.0, 0))
	_edges = ImageTexture.create_from_image(_image)
	material.set_shader_parameter("edges", _edges)

func feed(states: Dictionary) -> void:
	for i: int in states:
		_image.set_pixel(i % 128, i / 128, Color(clampf(states[i][0], 0.0, 1.0), clampf(states[i][1], 0.0, 1.0), 0))
	_edges.update(_image)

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
	var half := span * 1.4 + 60.0
	for c: Array in _cells:
		var x: float = c[1]
		var shift := 8192.0 * roundf((focus.x - x) / 8192.0)
		var node: MeshInstance3D = c[0]
		node.visible = absf(x + shift - focus.x) < half + _cell * 0.5
		if node.position.x != shift:
			node.position.x = shift
