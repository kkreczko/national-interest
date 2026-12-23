class_name Portrait
extends Control

var face_seed := 0
var female := false
var age := 45
var mood := 0.0
var tone := 0.15
const SKIN := [Color("f0d2b8"), Color("e3b994"), Color("cf9f78"), Color("a87650"), Color("7d5337"), Color("5b3b28")]
const HAIR := [Color("2a2220"), Color("4b3527"), Color("7a5434"), Color("b08a52"), Color("8b3f26"), Color("3a3a40")]
const CLOTH := [Color("2c3e50"), Color("3b3440"), Color("4a5043"), Color("5a3a38"), Color("35505a"), Color("26282c")]

static func of(p: Dictionary, side := 64) -> Portrait:
	var w := Portrait.new()
	w.face_seed = int(p.get("face", 0))
	w.female = p.get("female", false)
	w.age = int(p.get("age", 45))
	w.mood = float(p.get("opinion", 0.0)) if p.get("opinion") != null else 0.0
	w.tone = tone_of(int(p.country)) if p.get("country") != null else 0.15
	w.custom_minimum_size = Vector2(side, side * 1.2)
	w.clip_contents = true
	return w

static func tone_of(c: int) -> float:
	var d: Dictionary = Game.defs.countries[c]
	var lat := 45.0
	for r in Game.defs.regions:
		if r.iso3 == d.iso3:
			lat = absf(r.lat)
			break
	match str(d.continent):
		"Europe": return 0.12
		"Africa": return 0.42 if lat > 26 else 0.88
		"Asia": return clampf(0.62 - lat * 0.009, 0.24, 0.62)
		"South America": return 0.34
		"Oceania": return 0.15 if lat > 25 else 0.7
	return 0.2 if lat > 30 else 0.45

func _draw() -> void:
	var r := RandomNumberGenerator.new()
	r.seed = face_seed * 7919 + 13
	var s := size.x / 64.0
	var skin: Color = SKIN[clampi(roundi((tone + r.randfn(0.0, 0.09)) * (SKIN.size() - 1)), 0, SKIN.size() - 1)]
	var hair: Color = HAIR[r.randi() % HAIR.size()] if tone < 0.25 else HAIR[[0, 0, 1, 5][r.randi() % 4]]
	hair = hair.lerp(Color("c9ccd0"), clampf((age - 42) / 28.0, 0, 0.92))
	var cloth: Color = CLOTH[r.randi() % CLOTH.size()]
	draw_rect(Rect2(Vector2.ZERO, size), Look.PAPER_DIM)
	draw_rect(Rect2(0, 0, size.x, size.y), Color(Look.SEA, 0.35))
	var c := Vector2(32, 34) * s
	var w := r.randf_range(12.5, 15.5) * s * (0.94 if female else 1.0)
	var h := r.randf_range(16.5, 19.0) * s
	var long := female and r.randf() < 0.75
	if long:
		_oval(c + Vector2(0, 5) * s, Vector2(w + 5 * s, h + 7 * s), hair)
	var body := PackedVector2Array([Vector2(4, 80) * s, Vector2(8, 63) * s, Vector2(24, 56) * s, Vector2(40, 56) * s, Vector2(56, 63) * s, Vector2(60, 80) * s])
	draw_colored_polygon(body, cloth)
	draw_colored_polygon(PackedVector2Array([Vector2(25, 56) * s, Vector2(39, 56) * s, Vector2(32, 72) * s]), Look.PAPER)
	if not female or r.randf() < 0.2:
		draw_colored_polygon(PackedVector2Array([Vector2(30, 58) * s, Vector2(34, 58) * s, Vector2(35, 74) * s, Vector2(32, 78) * s, Vector2(29, 74) * s]), CLOTH[(r.randi() + 3) % CLOTH.size()].lightened(0.15))
	draw_rect(Rect2(c + Vector2(-5.5, 10) * s, Vector2(11, 13) * s), skin.darkened(0.12))
	_oval(c, Vector2(w, h), skin)
	_oval(c + Vector2(-w * 1.0, 1.5 * s), Vector2(2.4, 4) * s, skin.darkened(0.06))
	_oval(c + Vector2(w * 1.0, 1.5 * s), Vector2(2.4, 4) * s, skin.darkened(0.06))
	var eye := r.randf_range(5.0, 6.8) * s
	var ink := Look.INK
	for side in [-1, 1]:
		var e := c + Vector2(eye * side, -1.5 * s)
		_oval(e, Vector2(2.6, 1.7) * s, Color("f7f5ee"))
		draw_circle(e, 1.35 * s, ink)
		var tilt := (0.8 if mood < -0.2 else 0.0) * s
		draw_line(e + Vector2(-3 * side, -4.4 * s + 0 * s) * Vector2(s, 1), e + Vector2(3.2 * side * s, -4.8 * s + 0.6 * s) + Vector2(0, -tilt), hair.darkened(0.25), (1.1 if female else 1.7) * s, true)
		if age > 52:
			draw_arc(e + Vector2(0, 2.4 * s), 2.4 * s, 0.4, PI - 0.4, 8, skin.darkened(0.2), 0.7 * s, true)
	var nose := r.randf_range(4.0, 6.0) * s
	draw_polyline(PackedVector2Array([c + Vector2(0.6, 0) * s, c + Vector2(1.9 * s, nose), c + Vector2(-0.6 * s, nose + 0.6 * s)]), skin.darkened(0.28), 1.0 * s, true)
	var smile := clampf(mood * 2.0, -1.6, 1.6) * s
	draw_polyline(PackedVector2Array([c + Vector2(-4 * s, 9.6 * s - smile * 0.5), c + Vector2(0, 9.6 * s + smile * 0.6), c + Vector2(4 * s, 9.6 * s - smile * 0.5)]), Color("8d3f3a") if female else skin.darkened(0.42), (1.8 if female else 1.3) * s, true)
	if not female and r.randf() < 0.35:
		draw_arc(c + Vector2(0, 5) * s, 8.2 * s, 0.25, PI - 0.25, 16, Color(hair, 0.9), (3.6 if r.randf() < 0.5 else 1.6) * s, true)
	var bald := not female and age > 40 and r.randf() < 0.3
	var top := PackedVector2Array()
	for i in 17:
		var a := PI + PI * i / 16.0
		top.append(c + Vector2(cos(a) * (w + 1.0 * s), sin(a) * (h + 1.8 * s) - 0.5 * s))
	var line := (-13.5 if bald else r.randf_range(-9.5, -7.5)) * s
	var part := r.randf_range(-6, 6) * s
	top.append(c + Vector2(w * 0.92, line + 6 * s))
	top.append(c + Vector2(part, line))
	top.append(c + Vector2(-w * 0.92, line + 6 * s))
	draw_colored_polygon(top, hair)
	if r.randf() < 0.28 + (0.2 if age > 55 else 0.0):
		for side in [-1, 1]:
			draw_arc(c + Vector2(eye * side, -1.3 * s), 3.9 * s, 0, TAU, 20, ink, 0.9 * s, true)
		draw_line(c + Vector2(-eye + 3.9 * s, -1.6 * s), c + Vector2(eye - 3.9 * s, -1.6 * s), ink, 0.9 * s, true)
	draw_rect(Rect2(Vector2.ZERO, size), Look.INK, false, 1.0)

func _oval(at: Vector2, radius: Vector2, color: Color) -> void:
	var p := PackedVector2Array()
	for i in 28:
		var a := TAU * i / 28
		p.append(at + Vector2(cos(a) * radius.x, sin(a) * radius.y))
	draw_colored_polygon(p, color)
