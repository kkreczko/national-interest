extends RefCounted

const WHITE := Color(0.886, 0.878, 0.839)
const STONE := Color(0.706, 0.682, 0.631)
const METAL := Color(0.529, 0.565, 0.580)
const DARK := Color(0.263, 0.302, 0.325)
const GLASS := Color(0.420, 0.545, 0.596)
const RUST := Color(0.690, 0.376, 0.286)
const GOLD := Color(0.812, 0.604, 0.227)
const GREEN := Color(0.404, 0.486, 0.365)
const PANEL := Color(0.180, 0.259, 0.353)
const EARTH := Color(0.612, 0.576, 0.498)
const ROOF := Color(1, 1, 1, 0.2)
const WALL := Color(1, 1, 1, 0.5)

var _v := PackedVector3Array()
var _n := PackedVector3Array()
var _c := PackedColorArray()
var _u := PackedVector2Array()
var _tag := Vector2.ZERO

func done() -> ArrayMesh:
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = _v
	a[Mesh.ARRAY_NORMAL] = _n
	a[Mesh.ARRAY_COLOR] = _c
	a[Mesh.ARRAY_TEX_UV] = _u
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	_v = PackedVector3Array()
	_n = PackedVector3Array()
	_c = PackedColorArray()
	_u = PackedVector2Array()
	return m

func quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3, col: Color) -> void:
	tri(a, b, c, col)
	tri(a, c, d, col)

func tri(a: Vector3, b: Vector3, c: Vector3, col: Color) -> void:
	var n := (c - a).cross(b - a)
	if n.length_squared() < 1e-14:
		return
	n = n.normalized()
	for p: Vector3 in [a, b, c]:
		_v.append(p)
		_n.append(n)
		_c.append(col)
		_u.append(_tag)

func box(at: Vector3, s: Vector3, col: Color, top: Color = Color(-1, 0, 0), bevel := 0.06) -> void:
	var t := col if top.r < 0.0 else top
	var x := s.x * 0.5
	var z := s.z * 0.5
	var b := minf(bevel * minf(s.x, s.z), s.y * 0.4)
	var lo: Array[Vector3] = [at + Vector3(-x, 0, -z), at + Vector3(x, 0, -z), at + Vector3(x, 0, z), at + Vector3(-x, 0, z)]
	for i in 4:
		var j := (i + 1) % 4
		var up := Vector3(0, s.y - b, 0)
		quad(lo[j], lo[i], lo[i] + up, lo[j] + up, col)
		if b > 0.0:
			quad(lo[j] + up, lo[i] + up, _inset(lo[i], at, b) + Vector3(0, s.y, 0), _inset(lo[j], at, b) + Vector3(0, s.y, 0), t)
	var h := Vector3(0, s.y, 0)
	quad(_inset(lo[0], at, b) + h, _inset(lo[1], at, b) + h, _inset(lo[2], at, b) + h, _inset(lo[3], at, b) + h, t)

func _inset(p: Vector3, c: Vector3, b: float) -> Vector3:
	return Vector3(p.x - signf(p.x - c.x) * b, p.y, p.z - signf(p.z - c.z) * b)

func gable(at: Vector3, s: Vector3, col: Color, over := 0.08) -> void:
	var x := s.x * 0.5 + over * s.x
	var z := s.z * 0.5 + over * s.x
	var a := at + Vector3(-x, 0, -z)
	var b := at + Vector3(x, 0, -z)
	var c := at + Vector3(x, 0, z)
	var d := at + Vector3(-x, 0, z)
	var r0 := at + Vector3(0, s.y, -z)
	var r1 := at + Vector3(0, s.y, z)
	quad(r0, r1, d, a, col)
	quad(r1, r0, b, c, col)
	tri(b, a, r0, WALL if col.a < 0.3 else col)
	tri(d, c, r1, WALL if col.a < 0.3 else col)

func hip(at: Vector3, s: Vector3, col: Color) -> void:
	var x := s.x * 0.5
	var z := s.z * 0.5
	var p: Array[Vector3] = [at + Vector3(-x, 0, -z), at + Vector3(x, 0, -z), at + Vector3(x, 0, z), at + Vector3(-x, 0, z)]
	for i in 4:
		tri(p[(i + 1) % 4], p[i], at + Vector3(0, s.y, 0), col)

func lathe(at: Vector3, rings: Array, sides: int, col: Color, cap := true) -> void:
	for k in rings.size() - 1:
		for i in sides:
			var a := TAU * i / sides
			var b := TAU * (i + 1) / sides
			var r0: float = rings[k][0]
			var y0: float = rings[k][1]
			var r1: float = rings[k + 1][0]
			var y1: float = rings[k + 1][1]
			quad(at + Vector3(cos(b) * r0, y0, sin(b) * r0), at + Vector3(cos(b) * r1, y1, sin(b) * r1), at + Vector3(cos(a) * r1, y1, sin(a) * r1), at + Vector3(cos(a) * r0, y0, sin(a) * r0), rings[k][2] if rings[k].size() > 2 else col)
	if cap:
		var r: float = rings[-1][0]
		var y: float = rings[-1][1]
		for i in sides:
			var a := TAU * i / sides
			var b := TAU * (i + 1) / sides
			tri(at + Vector3(0, y, 0), at + Vector3(cos(a) * r, y, sin(a) * r), at + Vector3(cos(b) * r, y, sin(b) * r), col)

func tube(at: Vector3, r: float, h: float, col: Color, sides := 8) -> void:
	lathe(at, [[r, 0.0], [r * 0.94, h]], sides, col)

func beam(a: Vector3, b: Vector3, w: float, col: Color) -> void:
	var d := (b - a).normalized()
	var s := d.cross(Vector3.UP if absf(d.y) < 0.9 else Vector3.RIGHT).normalized() * w * 0.5
	var t := d.cross(s).normalized() * w * 0.5
	var p: Array[Vector3] = [-s - t, s - t, s + t, -s + t]
	for i in 4:
		var j := (i + 1) % 4
		quad(a + p[i], a + p[j], b + p[j], b + p[i], col)
		quad(a + p[j], a + p[i], b + p[i], b + p[j], col)

func house() -> ArrayMesh:
	box(Vector3.ZERO, Vector3(0.72, 0.52, 1.0), WALL, WALL, 0.0)
	gable(Vector3(0, 0.52, 0), Vector3(0.72, 0.48, 1.0), ROOF)
	return done()

func block() -> ArrayMesh:
	box(Vector3.ZERO, Vector3(0.8, 0.86, 1.05), WALL, WALL, 0.0)
	box(Vector3(0, 0.86, 0), Vector3(0.86, 0.14, 1.11), ROOF, ROOF, 0.18)
	return done()

func office() -> ArrayMesh:
	box(Vector3.ZERO, Vector3(1, 0.24, 1), WALL)
	box(Vector3(0, 0.24, 0), Vector3(0.78, 0.66, 0.78), GLASS.lerp(WHITE, 0.35), STONE)
	for i in 3:
		box(Vector3(0, 0.36 + i * 0.18, 0), Vector3(0.81, 0.05, 0.81), WHITE, WHITE, 0.0)
	box(Vector3(0.1, 0.9, 0.1), Vector3(0.3, 0.1, 0.3), STONE)
	return done()

func tower() -> ArrayMesh:
	box(Vector3.ZERO, Vector3(1, 0.12, 1), WALL)
	box(Vector3(0, 0.12, 0), Vector3(0.74, 0.5, 0.74), GLASS, WHITE)
	box(Vector3(0, 0.62, 0), Vector3(0.56, 0.3, 0.56), GLASS.lightened(0.12), WHITE)
	for i in 5:
		box(Vector3(0, 0.2 + i * 0.09, 0), Vector3(0.765, 0.022, 0.765), WHITE, WHITE, 0.0)
	box(Vector3(0, 0.92, 0), Vector3(0.1, 0.16, 0.1), METAL)
	return done()

func church() -> ArrayMesh:
	box(Vector3(0, 0, 0.12), Vector3(0.56, 0.42, 0.95), WALL, WALL, 0.0)
	gable(Vector3(0, 0.42, 0.12), Vector3(0.56, 0.34, 0.95), ROOF)
	box(Vector3(0, 0, -0.46), Vector3(0.34, 0.8, 0.34), WALL, WALL, 0.0)
	hip(Vector3(0, 0.8, -0.46), Vector3(0.38, 0.62, 0.38), Color(0.353, 0.467, 0.431))
	return done()

func landmark() -> ArrayMesh:
	box(Vector3.ZERO, Vector3(1.9, 0.12, 1.3), STONE, STONE.lightened(0.2))
	box(Vector3(0, 0.12, 0), Vector3(1.6, 0.46, 0.8), WHITE, STONE)
	for i in 7:
		tube(Vector3(-0.66 + i * 0.22, 0.12, 0.5), 0.045, 0.42, WHITE, 6)
	box(Vector3(0, 0.54, 0.46), Vector3(1.5, 0.08, 0.22), WHITE)
	lathe(Vector3(0, 0.58, 0), [[0.34, 0.0], [0.34, 0.2]], 12, WHITE)
	lathe(Vector3(0, 0.78, 0), [[0.36, 0.0], [0.33, 0.14], [0.22, 0.28], [0.08, 0.35], [0.05, 0.36], [0.045, 0.5]], 12, Color(0.353, 0.502, 0.463))
	beam(Vector3(0, 1.26, 0), Vector3(0, 1.62, 0), 0.03, METAL)
	quad(Vector3(0, 1.62, 0), Vector3(0.3, 1.58, 0.04), Vector3(0.3, 1.42, 0.04), Vector3(0, 1.45, 0), Color(0.784, 0.271, 0.184))
	quad(Vector3(0, 1.45, 0), Vector3(0.3, 1.42, 0.04), Vector3(0.3, 1.58, 0.04), Vector3(0, 1.62, 0), Color(0.784, 0.271, 0.184))
	return done()

func factory() -> ArrayMesh:
	box(Vector3(0, 0, 0), Vector3(1.0, 0.3, 0.8), WALL, STONE, 0.0)
	for i in 4:
		var x := -0.5 + i * 0.25
		quad(Vector3(x, 0.3, -0.4), Vector3(x + 0.25, 0.48, -0.4), Vector3(x + 0.25, 0.48, 0.4), Vector3(x, 0.3, 0.4), RUST.lerp(STONE, 0.35))
		quad(Vector3(x + 0.25, 0.48, -0.4), Vector3(x + 0.25, 0.3, -0.4), Vector3(x + 0.25, 0.3, 0.4), Vector3(x + 0.25, 0.48, 0.4), GLASS)
		tri(Vector3(x, 0.3, 0.4), Vector3(x + 0.25, 0.48, 0.4), Vector3(x + 0.25, 0.3, 0.4), WALL)
		tri(Vector3(x, 0.3, -0.4), Vector3(x + 0.25, 0.3, -0.4), Vector3(x + 0.25, 0.48, -0.4), WALL)
	box(Vector3(0.1, 0, 0.62), Vector3(0.5, 0.2, 0.34), WHITE, STONE)
	tube(Vector3(-0.38, 0, 0.62), 0.055, 0.95, RUST, 8)
	tube(Vector3(-0.22, 0, 0.64), 0.045, 0.75, RUST.lightened(0.12), 8)
	return done()

func cooling(at: Vector3, r: float, h: float) -> void:
	lathe(at, [[r, 0.0], [r * 0.78, h * 0.4], [r * 0.66, h * 0.72], [r * 0.7, h], [r * 0.58, h * 0.985]], 14, WHITE, false)
	lathe(at + Vector3(0, h * 0.93, 0), [[r * 0.6, 0.0], [r * 0.6, 0.001]], 14, DARK)

func coal() -> ArrayMesh:
	box(Vector3(-0.2, 0, 0), Vector3(0.5, 0.42, 0.4), STONE, METAL)
	box(Vector3(-0.2, 0.42, 0.08), Vector3(0.24, 0.16, 0.2), STONE, METAL)
	tube(Vector3(-0.42, 0, 0.36), 0.045, 1.05, WHITE, 8)
	lathe(Vector3(-0.42, 0.82, 0.36), [[0.043, 0.0], [0.042, 0.07]], 8, RUST, false)
	cooling(Vector3(0.36, 0, -0.18), 0.23, 0.58)
	cooling(Vector3(0.36, 0, 0.32), 0.23, 0.58)
	lathe(Vector3(-0.1, 0, 0.42), [[0.17, 0.0], [0.0, 0.15]], 8, Color(0.16, 0.165, 0.17), false)
	return done()

func gas() -> ArrayMesh:
	box(Vector3(-0.15, 0, 0), Vector3(0.62, 0.26, 0.42), WHITE, METAL)
	box(Vector3(0.3, 0, 0), Vector3(0.22, 0.36, 0.36), METAL, STONE)
	for i in 2:
		tube(Vector3(0.3, 0.3, -0.09 + i * 0.18), 0.045, 0.5, METAL.lightened(0.2), 8)
	for i in 2:
		lathe(Vector3(-0.32 + i * 0.28, 0, 0.42), [[0.11, 0.0], [0.11, 0.14], [0.06, 0.19]], 10, WHITE)
	return done()

func nuclear() -> ArrayMesh:
	for i in 2:
		lathe(Vector3(-0.34 + i * 0.34, 0, 0.26), [[0.13, 0.0], [0.13, 0.24], [0.11, 0.31], [0.06, 0.35]], 12, WHITE)
	box(Vector3(-0.17, 0, -0.04), Vector3(0.66, 0.18, 0.2), GLASS.lerp(WHITE, 0.5), METAL)
	cooling(Vector3(0.36, 0, -0.22), 0.25, 0.72)
	cooling(Vector3(-0.22, 0, -0.42), 0.25, 0.72)
	return done()

func hydro() -> ArrayMesh:
	for i in 6:
		var a := -0.62 + i * 0.2067
		var b := a + 0.2067
		var p := Vector3(sin(a) * 0.9, 0, cos(a) * 0.9 - 0.8)
		var q := Vector3(sin(b) * 0.9, 0, cos(b) * 0.9 - 0.8)
		var up := Vector3(0, 0.34, 0)
		var out := 1.14
		var p2 := Vector3(sin(a) * 0.9 * out, 0, cos(a) * 0.9 * out - 0.8)
		var q2 := Vector3(sin(b) * 0.9 * out, 0, cos(b) * 0.9 * out - 0.8)
		quad(q2, p2, p + up, q + up, WHITE)
		var pi := Vector3(sin(a) * 0.85, 0.34, cos(a) * 0.85 - 0.8)
		var qi := Vector3(sin(b) * 0.85, 0.34, cos(b) * 0.85 - 0.8)
		quad(p + up, pi, qi, q + up, STONE)
		quad(p, q, qi, pi, STONE)
	box(Vector3(0.0, 0, 0.34), Vector3(0.34, 0.12, 0.13), WHITE, RUST)
	return done()

func oil() -> ArrayMesh:
	for p: Vector2 in [Vector2(-0.28, -0.2), Vector2(0.06, -0.24), Vector2(-0.16, 0.16)]:
		lathe(Vector3(p.x, 0, p.y), [[0.15, 0.0], [0.15, 0.17], [0.07, 0.2]], 12, WHITE)
	box(Vector3(0.3, 0, 0.18), Vector3(0.24, 0.24, 0.3), STONE, METAL)
	tube(Vector3(0.36, 0, -0.16), 0.035, 0.7, RUST, 8)
	return done()

func turbine() -> ArrayMesh:
	lathe(Vector3.ZERO, [[0.035, 0.0], [0.02, 0.8]], 6, WHITE)
	box(Vector3(0, 0.775, -0.03), Vector3(0.05, 0.05, 0.13), WHITE)
	_tag = Vector2(1, 0)
	for i in 3:
		var a := TAU * i / 3.0
		var d := Vector3(sin(a), cos(a), 0)
		var s := Vector3(d.y, -d.x, 0)
		var hub := Vector3(0, 0.8, 0.05)
		quad(hub - s * 0.012, hub + s * 0.03, hub + d * 0.46 + s * 0.006, hub + d * 0.46 - s * 0.004, WHITE)
		quad(hub + s * 0.03, hub - s * 0.012, hub + d * 0.46 - s * 0.004, hub + d * 0.46 + s * 0.006, WHITE)
	_tag = Vector2.ZERO
	return done()

func solar() -> ArrayMesh:
	for i in 3:
		var z := -0.32 + i * 0.32
		quad(Vector3(-0.46, 0.2, z - 0.11), Vector3(0.46, 0.2, z - 0.11), Vector3(0.46, 0.05, z + 0.11), Vector3(-0.46, 0.05, z + 0.11), PANEL)
		quad(Vector3(0.46, 0.2, z - 0.11), Vector3(-0.46, 0.2, z - 0.11), Vector3(-0.46, 0.0, z - 0.1), Vector3(0.46, 0.0, z - 0.1), METAL)
		quad(Vector3(-0.46, 0.205, z - 0.115), Vector3(0.46, 0.205, z - 0.115), Vector3(0.46, 0.19, z - 0.09), Vector3(-0.46, 0.19, z - 0.09), WHITE)
	return done()

func crane() -> ArrayMesh:
	for x: float in [-0.3, 0.3]:
		for z: float in [-0.12, 0.22]:
			beam(Vector3(x, 0, z), Vector3(x, 0.72, z), 0.05, RUST)
	beam(Vector3(-0.3, 0.72, 0.05), Vector3(0.3, 0.72, 0.05), 0.06, RUST)
	for x: float in [-0.12, 0.12]:
		beam(Vector3(x, 0.76, -0.45), Vector3(x, 0.76, 0.95), 0.05, GOLD)
	beam(Vector3(0, 0.76, 0.05), Vector3(0, 1.08, 0.05), 0.05, RUST)
	beam(Vector3(0, 1.08, 0.05), Vector3(0, 0.78, 0.9), 0.025, METAL)
	beam(Vector3(0, 1.08, 0.05), Vector3(0, 0.78, -0.42), 0.025, METAL)
	return done()

func quay() -> ArrayMesh:
	box(Vector3(0, 0, 0.1), Vector3(1.05, 0.1, 0.9), STONE, STONE.lightened(0.15), 0.03)
	var tones: Array[Color] = [RUST, Color(0.310, 0.498, 0.608), GOLD, GREEN, WHITE]
	for i in 11:
		box(Vector3(-0.42 + (i % 4) * 0.2, 0.1, -0.2 + (i / 4) * 0.17), Vector3(0.17, 0.08 * (1 + (i * 7) % 3), 0.12), tones[(i * 3) % 5], tones[(i * 3) % 5].lightened(0.12), 0.02)
	return done()

func hangar() -> ArrayMesh:
	var last := Vector3(-0.42, 0, 0)
	for i in 7:
		var a := PI * (i + 1) / 7.0
		var p := Vector3(-cos(a) * 0.42, sin(a) * 0.4, 0)
		quad(last + Vector3(0, 0, 0.5), last - Vector3(0, 0, 0.5), p - Vector3(0, 0, 0.5), p + Vector3(0, 0, 0.5), GREEN.lerp(METAL, 0.35))
		tri(Vector3(0, 0, 0.5), last + Vector3(0, 0, 0.5), p + Vector3(0, 0, 0.5), DARK)
		tri(Vector3(0, 0, -0.5), p - Vector3(0, 0, 0.5), last - Vector3(0, 0, 0.5), GREEN)
		last = p
	return done()

func radar() -> ArrayMesh:
	box(Vector3(0, 0, 0), Vector3(1.9, 0.03, 0.34), DARK.lightened(0.25), DARK.lightened(0.32), 0.0)
	for i in 6:
		box(Vector3(-0.8 + i * 0.32, 0.03, 0), Vector3(0.16, 0.006, 0.03), WHITE, WHITE, 0.0)
	box(Vector3(0.7, 0, 0.5), Vector3(0.24, 0.42, 0.24), GREEN, GREEN)
	box(Vector3(0.7, 0.42, 0.5), Vector3(0.34, 0.12, 0.34), GLASS, WHITE)
	lathe(Vector3(-0.5, 0, 0.55), [[0.06, 0.0], [0.05, 0.2], [0.2, 0.3], [0.22, 0.42], [0.13, 0.56]], 10, WHITE)
	return done()

func pylon() -> ArrayMesh:
	for x: float in [-0.16, 0.16]:
		for z: float in [-0.16, 0.16]:
			beam(Vector3(x, 0, z), Vector3(x * 0.15, 0.9, z * 0.15), 0.035, METAL)
	beam(Vector3(-0.42, 0.72, 0), Vector3(0.42, 0.72, 0), 0.035, METAL)
	beam(Vector3(-0.3, 0.9, 0), Vector3(0.3, 0.9, 0), 0.03, METAL)
	return done()

func conifer() -> ArrayMesh:
	lathe(Vector3(0, 0.08, 0), [[0.27, 0.0], [0.0, 0.6]], 5, Color.WHITE, false)
	lathe(Vector3(0, 0.42, 0), [[0.19, 0.0], [0.0, 0.62]], 5, Color.WHITE, false)
	return done()

func broadleaf() -> ArrayMesh:
	lathe(Vector3(0, 0.1, 0), [[0.1, 0.0], [0.33, 0.24], [0.24, 0.56], [0.0, 0.7]], 5, Color.WHITE, false)
	return done()

func truck() -> ArrayMesh:
	box(Vector3(0, 0.08, -0.12), Vector3(0.34, 0.34, 0.66), WHITE, WHITE)
	box(Vector3(0, 0.06, 0.36), Vector3(0.32, 0.26, 0.2), RUST, RUST)
	box(Vector3(0, 0.0, 0), Vector3(0.28, 0.08, 0.86), DARK, DARK, 0.0)
	return done()

func wagon() -> ArrayMesh:
	box(Vector3(0, 0.05, 0), Vector3(0.3, 0.3, 0.9), RUST.darkened(0.15), RUST.darkened(0.05))
	return done()

func engine() -> ArrayMesh:
	box(Vector3(0, 0.05, -0.05), Vector3(0.32, 0.34, 0.8), Color(0.310, 0.498, 0.608), WHITE)
	box(Vector3(0, 0.05, 0.4), Vector3(0.28, 0.2, 0.14), GOLD, GOLD)
	return done()

func _hull(half: float, long: float, deck: float, col: Color, top: Color) -> void:
	var up: Array[Vector3] = [Vector3(-half, deck, -long), Vector3(half, deck, -long), Vector3(half, deck, long * 0.55), Vector3(0, deck * 1.12, long), Vector3(-half, deck, long * 0.55)]
	var low: Array[Vector3] = [Vector3(-half * 0.8, 0, -long * 0.94), Vector3(half * 0.8, 0, -long * 0.94), Vector3(half * 0.8, 0, long * 0.5), Vector3(0, 0, long * 0.86), Vector3(-half * 0.8, 0, long * 0.5)]
	for i in 5:
		var j := (i + 1) % 5
		quad(low[j], low[i], up[i], up[j], col)
	for i in range(1, 4):
		tri(up[0], up[i], up[i + 1], top)

func freighter() -> ArrayMesh:
	_hull(0.17, 0.62, 0.13, Color(0.227, 0.318, 0.376), RUST)
	box(Vector3(0, 0.13, -0.5), Vector3(0.26, 0.24, 0.12), WHITE, WHITE)
	box(Vector3(0, 0.37, -0.52), Vector3(0.08, 0.08, 0.06), RUST, DARK)
	var tones: Array[Color] = [RUST, Color(0.310, 0.498, 0.608), GOLD, GREEN, WHITE]
	for i in 10:
		box(Vector3(-0.07 + (i % 2) * 0.14, 0.13, -0.34 + (i / 2) * 0.155), Vector3(0.125, 0.09 + 0.05 * ((i * 5) % 3), 0.14), tones[(i * 3) % 5], tones[(i * 3) % 5].lightened(0.12), 0.0)
	return done()

func tanker() -> ArrayMesh:
	_hull(0.18, 0.68, 0.12, RUST.darkened(0.3), Color(0.569, 0.341, 0.275))
	box(Vector3(0, 0.12, -0.55), Vector3(0.27, 0.22, 0.13), WHITE, WHITE)
	beam(Vector3(0, 0.15, -0.44), Vector3(0, 0.15, 0.4), 0.03, METAL)
	for i in 3:
		lathe(Vector3(0, 0.12, -0.25 + i * 0.24), [[0.09, 0.0], [0.06, 0.05]], 8, WHITE)
	return done()
