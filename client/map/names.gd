extends MeshInstance3D

const SEAS := {"satl": 150.0, "sepac": 150.0, "nwpac": 130.0, "nepac": 130.0, "spac": 130.0, "swindian": 130.0, "arabian": 60.0, "bengal": 54.0, "philippine": 60.0, "scs": 34.0, "caribbean": 34.0, "gom": 40.0, "tasman": 60.0, "coral": 44.0, "labrador": 56.0, "useast": 70.0, "arctic": 60.0, "barents": 34.0, "norwegian": 32.0, "northsea": 19.0, "baltic": 12.0, "biscay": 17.0, "westmed": 16.0, "tyrrhenian": 13.0, "adriatic": 7.0, "ionian": 14.0, "eastmed": 17.0, "aegean": 8.0, "black": 26.0, "caspian": 17.0, "redsea": 14.0, "gulf": 13.0, "okhotsk": 46.0, "japan": 30.0, "ecs": 24.0, "yellow": 20.0, "bering": 60.0, "alaska": 50.0, "brazil": 60.0, "guinea": 46.0, "canary": 60.0, "guiana": 60.0, "timor": 26.0, "java": 22.0, "southaus": 70.0, "bothnia": 9.0, "iceland": 34.0, "laccadive": 34.0, "siam": 18.0, "hawaii": 80.0, "stlawrence": 15.0, "channel": 6.0, "irish": 6.0}

var material: ShaderMaterial
var frames: Array = []
var _store: RefCounted
var _sheet := {}
var _verts := PackedVector3Array()
var _uvs := PackedVector2Array()
var _custom := PackedFloat32Array()
var _index := PackedInt32Array()
var _basins: Array = []

func setup(store: RefCounted, m: ShaderMaterial, basins: Array) -> void:
	_store = store
	material = m
	material_override = m
	_sheet = store.tables.glyphs
	custom_aabb = AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_basins = basins


func build() -> void:
	_verts.clear()
	_uvs.clear()
	_custom.clear()
	_index.clear()
	frames = []
	var spots: Dictionary = _store.tables.names
	for i in _store.countries.size():
		var p: Variant = spots.countries[i].get(I18n.lang)
		if p != null:
			_lay(_store.country_name(i).to_upper(), "bold", p, 0.0, 1.25)
	for i in _store.regions.size():
		var p: Variant = spots.regions[i].get(I18n.lang)
		if p != null:
			frames.append([Vector2(p[0], p[1]), p[4], p[5], p[2]])
			_lay(_store.region_name(i), "italic", p, 1.0, 0.22)
	for i in _store.atlas.seas.size():
		var s: Array = _store.atlas.seas[i]
		var size: float = SEAS.get(_basins[i], 0.0)
		if size > 0.0:
			var text: String = s[0 if I18n.lang == "pl" else 1]
			_split(text, Vector2(s[2], s[3]), size)
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = _verts
	arrays[Mesh.ARRAY_TEX_UV] = _uvs
	arrays[Mesh.ARRAY_CUSTOM0] = _custom
	arrays[Mesh.ARRAY_INDEX] = _index
	var out := ArrayMesh.new()
	out.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	mesh = out

func _split(text: String, at: Vector2, size: float) -> void:
	var words := text.split(" ")
	var lines: Array[String] = [""]
	for w in words:
		if lines[-1] != "" and (lines[-1] + " " + w).length() > 11:
			lines.append(w)
		else:
			lines[-1] = (lines[-1] + " " + w).strip_edges()
	for i in lines.size():
		var y := at.y + (i - (lines.size() - 1) * 0.5) * size * 1.05
		_lay(lines[i], "italic", [at.x, y, 0.0, 0.12, size, _natural(lines[i], "italic") * size * 1.0 + size * 0.16 * lines[i].length()], 2.0, 0.3)

func _natural(text: String, face: String) -> float:
	var g: Dictionary = _sheet.faces[face]
	var sum := 0.0
	for c in text:
		sum += g.get(c, g["?"] if g.has("?") else [0.4])[0]
	return sum

func _lay(text: String, face: String, p: Array, kind: float, loosest: float) -> void:
	var g: Dictionary = _sheet.faces[face]
	var size: float = p[4]
	var length: float = p[5]
	var natural := _natural(text, face) * size
	var gap := clampf((length - natural) / maxf(text.length() - 1, 1), size * 0.02, size * loosest)
	var total := natural + gap * (text.length() - 1)
	var centre := Vector2(p[0], p[1])
	var angle: float = p[2]
	var turn: float = p[3]
	var sheet := Vector2(_sheet.size[0], _sheet.size[1])
	var em: float = _sheet.em
	var drop := size * (0.33 if face == "bold" else 0.22)
	var u := -total * 0.5
	for c in text:
		var m: Array = g.get(c, [0.4])
		var advance: float = m[0] * size
		if m.size() > 1:
			var t := (u + advance * 0.5) / length
			var a := angle + turn * t
			var on := centre + _arc(angle, turn, length, t)
			var right := Vector2(cos(a), sin(a))
			var down := Vector2(-right.y, right.x)
			var x0: float = m[5] * size - advance * 0.5
			var y0: float = m[6] * size + drop
			var w: float = m[3] / em * size
			var h: float = m[4] / em * size
			var base := _verts.size()
			for k: Array in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]:
				var v: Vector2 = on + right * (x0 + w * k[0]) + down * (y0 + h * k[1])
				_verts.append(Vector3(v.x, 0, v.y))
				_uvs.append((Vector2(m[1], m[2]) + Vector2(m[3] * k[0], m[4] * k[1])) / sheet)
				_custom.append_array([centre.x, centre.y, size, kind])
			_index.append_array([base, base + 1, base + 2, base, base + 2, base + 3])
		u += advance + gap

func _arc(angle: float, turn: float, length: float, t: float) -> Vector2:
	if absf(turn) < 0.0001:
		return Vector2(cos(angle), sin(angle)) * t * length
	var a := angle + turn * t
	var r := length / turn
	var lift := r * (1.0 - cos(turn * 0.5)) * 0.5
	return Vector2(r * (sin(a) - sin(angle)) + sin(angle) * lift, -r * (cos(a) - cos(angle)) - cos(angle) * lift)
