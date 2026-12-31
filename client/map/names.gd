extends MeshInstance3D

const WIDEST := 15.0
const SCREEN := 1080.0
const LESSER := 0.62
const SPOTS := 9
var material: ShaderMaterial
var frames: Array = []
var _store: RefCounted
var _sheet := {}
var _verts := PackedVector3Array()
var _uvs := PackedVector2Array()
var _custom := PackedFloat32Array()
var _index := PackedInt32Array()
var _reach := PackedVector2Array()

func setup(store: RefCounted, m: ShaderMaterial) -> void:
	_store = store
	material = m
	material_override = m
	_sheet = store.tables.glyphs
	custom_aabb = AABB(Vector3(-40000, -100, -10000), Vector3(100000, 300, 30000))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

func build() -> void:
	_verts.clear()
	_uvs.clear()
	_custom.clear()
	_index.clear()
	_reach.clear()
	frames = []
	var spots: Dictionary = _store.tables.names
	var seats := {}
	var towns := {}
	for n in _store.atlas.cities.size():
		var c: Array = _store.atlas.cities[n]
		towns.get_or_add(int(c[0]), []).append(n)
		if c[6] > 0:
			seats[_store.owner_of[int(c[0])]] = Vector2(c[4], c[5])
	var held := {}
	for i in _store.countries.size():
		var p: Variant = _store.place(i)
		if p != null:
			p = _aside(i, p, seats.get(i))
			frames.append([Vector2(p[0], p[1]), p[4], p[5], p[2], 0.0, i])
			_lay(_store.country_name(i), "bold", _grown(_store.country_name(i), p), _ink(i), Looks.LAND.loose)
			frames[-1].append_array([_reach[-1], _custom[-2]])
			var em := minf(_custom[-2], _capped(1.0))
			held[i] = [Vector2(p[0], p[1]), p[2], minf(_natural(_store.country_name(i), "bold") * em * 1.04, p[5]) * 0.5, em * 0.5]
	for i in _store.regions.size():
		var p: Variant = spots.regions[i].get(I18n.lang)
		if p != null:
			var home: Variant = _store.place(_store.home_of[i])
			var above: float = home[4] if home != null else 60.0
			if _store.count_of[_store.home_of[i]] < 2:
				continue
			p = _clear_of(i, p, held.get(_store.home_of[i]))
			frames.append([Vector2(p[0], p[1]), p[4], p[5], p[2], above, minf(_natural(_store.region_name(i), "italic") * p[4] * 1.22, p[5]) * 0.5, _twin(i, towns)])
			_lay(_store.region_name(i), "italic", p, 1.0 + _ink(_store.home_of[i]), 0.22)
	for sea: Dictionary in spots.seas:
		var p: Variant = sea.get(I18n.lang)
		if p != null:
			for i in p[3].size():
				_line(p[3][i], Vector2(p[0], p[1] + (i - (p[3].size() - 1) * 0.5) * p[2] * 1.05), p[2])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = _verts
	arrays[Mesh.ARRAY_TEX_UV] = _uvs
	arrays[Mesh.ARRAY_TEX_UV2] = _reach
	arrays[Mesh.ARRAY_CUSTOM0] = _custom
	arrays[Mesh.ARRAY_INDEX] = _index
	var out := ArrayMesh.new()
	out.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	mesh = out

func _twin(region: int, towns: Dictionary) -> int:
	for n: int in towns.get(region, []):
		if _store.atlas.cities[n][1 if I18n.lang == "pl" else 2] == _store.region_name(region):
			return n
	return -1

func _line(text: String, at: Vector2, size: float) -> void:
	_lay(text, "italic", [at.x, at.y, 0.0, 0.12, size, _natural(text, "italic") * size + size * 0.16 * text.length()], 3.0, 0.3)

func _ink(country: int) -> float:
	var ground: Color = _store.fill(country)
	return 10.0 if Look.contrast(ground, Look.PAPER) > Look.contrast(ground, Look.INK) else 0.0

func _aside(country: int, p: Array, seat: Variant) -> Array:
	if seat == null:
		return p
	var em := minf(p[4], WIDEST)
	var long := minf(p[5], _natural(_store.country_name(country), "bold") * em * 1.06) * 0.5
	var way := Vector2(cos(p[2]), sin(p[2]))
	var down := way.orthogonal() * -1.0
	var best := Vector2(p[0], p[1])
	var least := INF
	for k in 17:
		for j in 9:
			var at := Vector2(p[0], p[1]) + down * em * 0.35 * (k - 8) + way * long * 0.25 * (j - 4)
			var gap: Vector2 = seat - at
			gap.x = wrapf(gap.x, -4096.0, 4096.0)
			var worth := absf(k - 8.0) * 0.35 + absf(j - 4.0) * 0.4
			worth += 30.0 * clampf(1.0 - maxf(absf(gap.dot(down)) / (em * 0.5 + 7.0), absf(gap.dot(way)) / (long + 7.0)), 0.0, 1.0)
			if worth >= least:
				continue
			for x in 5:
				for y: float in [-0.4, 0.4]:
					if not _store._within(at + way * long * (x - 2) * 0.5 + down * em * y, country):
						worth += 1.6
			if worth < least:
				least = worth
				best = at
	var q := p.duplicate()
	q[0] = fposmod(best.x, 8192.0)
	q[1] = best.y
	return q

func _capped(part: float) -> float:
	return Looks.LAND.most * part * Looks.LAND.regions / SCREEN

static func over(a: Vector2, angle: float, half: float, em: float, state: Array) -> float:
	var hit := 0
	for k in SPOTS:
		var at := a + Vector2.from_angle(angle) * half * (2.0 * k / (SPOTS - 1) - 1.0) - Vector2(state[0])
		at.x = wrapf(at.x, -4096.0, 4096.0)
		at = at.rotated(-state[1])
		if absf(at.x) < state[2] + em and absf(at.y) < state[3] + em:
			hit += 1
	return float(hit) / SPOTS

func _clear_of(region: int, p: Array, state: Variant) -> Array:
	if state == null:
		return p
	var small: float = minf(p[4], _capped(LESSER)) / p[4]
	var em: float = p[4] * small * 0.5
	var half: float = minf(_natural(_store.region_name(region), "italic") * p[4] * 1.22, p[5]) * small * 0.5
	var home := Vector2(p[0], p[1])
	if over(home, p[2], half, em, state) == 0.0:
		return p
	var best := home
	var least := INF
	var way := Vector2.from_angle(p[2])
	var astray := _abroad(region, home, way * half)
	var down := way.orthogonal() * -1.0
	for k in range(-10, 11):
		for j in range(-4, 5):
			var at: Vector2 = home + down * em * k + way * half * 0.4 * j
			var worth: float = absf(k) * 0.3 + absf(j) * 0.4 + 40.0 * over(at, p[2], half, em, state)
			if worth < least and _abroad(region, at, way * half) <= astray:
				least = worth
				best = at
	var q := p.duplicate()
	q[0] = fposmod(best.x, 8192.0)
	q[1] = best.y
	return q

func _abroad(region: int, at: Vector2, along: Vector2) -> int:
	var out := 0
	for x in 5:
		var spot := at + along * (x - 2) * 0.5
		if _store.pick(Vector2(fposmod(spot.x, 8192.0), spot.y)) != region:
			out += 1
	return out

func _grown(text: String, p: Array) -> Array:
	var q := p.duplicate()
	q[4] = minf(p[4], p[5] * 0.96 / maxf(_natural(text, "bold"), 0.1))
	return q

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
				_reach.append(Vector2(total * absf(cos(angle)) + size, total * absf(sin(angle)) + size) * 0.5)
			_index.append_array([base, base + 1, base + 2, base, base + 2, base + 3])
		u += advance + gap

func _arc(angle: float, turn: float, length: float, t: float) -> Vector2:
	if absf(turn) < 0.0001:
		return Vector2(cos(angle), sin(angle)) * t * length
	var a := angle + turn * t
	var r := length / turn
	var lift := r * (1.0 - cos(turn * 0.5)) * 0.5
	return Vector2(r * (sin(a) - sin(angle)) + sin(angle) * lift, -r * (cos(a) - cos(angle)) - cos(angle) * lift)
