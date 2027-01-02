extends Node3D

const BIG := AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
const WAGONS := 5

var _sets := {}
var _edges: Array = []
var _tracks: ImageTexture
var _reach := {"truck": 46.0, "engine": 80.0, "wagon": 80.0, "freighter": 430.0, "tanker": 430.0}

func setup(store: RefCounted, shade: RefCounted) -> void:
	var raw: PackedByteArray = store.blobs.tracks
	store.blobs.erase("tracks")
	store.tracks = raw.to_float32_array()
	_tracks = ImageTexture.create_from_image(Image.create_from_data(512, raw.size() / 4096, false, Image.FORMAT_RGF, raw))
	_edges = store.tables.net.edges
	var maker: RefCounted = load("res://map/models.gd").new()
	for name: String in _reach:
		var m: ShaderMaterial = shade.make("mover")
		m.set_shader_parameter("tracks", _tracks)
		m.set_shader_parameter("reach", _reach[name])
		var ship: bool = name in ["freighter", "tanker"]
		m.set_shader_parameter("floating", 1.0 if ship else 0.0)
		m.set_shader_parameter("size", 0.24 if ship else 0.05 if name == "truck" else 0.072)
		m.set_shader_parameter("swell", 0.045 if ship else 0.012)
		m.set_shader_parameter("speed", 0.32 if ship else 0.2 if name == "truck" else 0.42)
		m.set_shader_parameter("lane", 0.12 if ship else 0.017 if name == "truck" else 0.0)
		var node := MultiMeshInstance3D.new()
		node.multimesh = MultiMesh.new()
		node.multimesh.transform_format = MultiMesh.TRANSFORM_3D
		node.multimesh.use_custom_data = true
		node.multimesh.mesh = maker.call(name)
		node.material_override = m
		node.custom_aabb = BIG
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
		_sets[name] = node
	feed({})

func feed(states: Dictionary) -> void:
	var piles := {}
	for name: String in _reach:
		piles[name] = PackedFloat32Array()
	for e: Array in _edges:
		if e.size() < 11 or e[4] <= 0.0:
			continue
		var load := 0.55
		var closed: bool = e[5] >= 3
		if states.has(int(e[0])):
			load = states[int(e[0])][0]
			closed = states[int(e[0])][1] > 0.9
		if closed:
			continue
		var flow: float = e[4] * load
		var long: float = e[10]
		var rng := int(e[0]) * 7919
		match int(e[3]):
			0:
				_put(piles.truck, e, clampi(int(long / 26.0 * (0.4 + log(1.0 + flow) * 0.45)) + 1, 1, 40), rng, 0.0)
			1:
				var n := clampi(int(long / 60.0 * (0.4 + log(1.0 + flow) * 0.3)) + 1, 1, 10)
				_put(piles.engine, e, n, rng, 0.0)
				for w in WAGONS:
					_put(piles.wagon, e, n, rng, 0.072 * (w + 1))
			2:
				_put(piles.tanker if int(e[0]) % 3 == 0 else piles.freighter, e, clampi(int(long / 190.0 * (0.3 + log(1.0 + flow) * 0.24)) + 1, 1, 24), rng, 0.0)
	for name: String in _reach:
		var mm: MultiMesh = _sets[name].multimesh
		mm.instance_count = piles[name].size() / 16
		mm.buffer = piles[name]

func _put(out: PackedFloat32Array, e: Array, n: int, seed: int, lag: float) -> void:
	for i in n:
		var phase := fposmod(seed * 0.6180339 + (i + 0.35 * fposmod(seed * 0.37 + i * 0.71, 1.0)) / n, 1.0)
		out.append_array([1.0, 0.0, 0.0, float(e[8]), 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, float(e[9]), float(e[10]), phase, 1.0 if (i + seed) % 2 == 0 else -1.0, lag])

func track(span: float) -> void:
	_sets.truck.visible = span < 60.0
	_sets.engine.visible = span < 95.0
	_sets.wagon.visible = span < 95.0
	_sets.freighter.visible = span < 520.0
	_sets.tanker.visible = span < 520.0
