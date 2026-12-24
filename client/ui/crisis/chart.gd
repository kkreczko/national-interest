extends Control

const SOURCE := "res://map/map.json"
static var _all := {}
static var _task := -1

var region := ""
var home := ""
var foe := ""
var heat := 0.5
var span := 300.0
var _center := Vector2.ZERO
var _lines: Array = []
var _cities: Array = []
var _names: Array = []
var _wave := 0.0
var _ready_made := false

static func _read() -> void:
	_all = JSON.parse_string(FileAccess.get_file_as_string(SOURCE))

func _ready() -> void:
	clip_contents = true
	resized.connect(queue_redraw)
	if _all.is_empty() and _task < 0:
		_task = WorkerThreadPool.add_task(_read)

func point(r: String, h: String, f: String, tension: float) -> void:
	heat = tension
	if r == region and h == home and f == foe:
		return
	region = r
	home = h
	foe = f
	_ready_made = false

func _process(dt: float) -> void:
	if not _ready_made and region != "":
		if _task >= 0 and WorkerThreadPool.is_task_completed(_task):
			WorkerThreadPool.wait_for_task_completion(_task)
			_task = -1
		if _task < 0 and not _all.is_empty():
			_gather()
	_wave = fmod(_wave + dt * (0.35 + 0.7 * heat), 1.0)
	queue_redraw()

func _find(list: Array, key: String, value: String) -> Dictionary:
	for x: Dictionary in list:
		if x[key] == value:
			return x
	return {}

func _gather() -> void:
	_ready_made = true
	_lines.clear()
	_cities.clear()
	_names.clear()
	var at := _find(_all.region_labels, "id", region)
	if at.is_empty():
		return
	_center = Vector2(at.x, at.y)
	span = clampf(float(at.r) * 9.0, 190.0, 640.0)
	var box := Rect2(_center - Vector2(span, span * 0.5), Vector2(span * 2.0, span))
	for part: Array in [["coast", Color(Look.SEA_DEEP, 0.95), 2.0], ["roads", Color(Look.AMBER, 0.45), 1.0], ["rails", Color(Look.INK, 0.28), 1.0], ["borders_region", Color(Look.INK, 0.32), 1.0], ["borders_country", Look.RED, 2.4]]:
		for x: Variant in _all[part[0]]:
			var raw: Array = x.pts if x is Dictionary else x
			if raw.size() < 4 or not box.has_point(Vector2(raw[0], raw[1])) and not box.has_point(Vector2(raw[-2], raw[-1])) and not box.has_point(Vector2(raw[raw.size() / 4 * 2], raw[raw.size() / 4 * 2 + 1])):
				continue
			if part[0] == "roads" and int(x.c) > 2 or part[0] == "rails" and int(x.c) > 1:
				continue
			var line := PackedVector2Array()
			for i in raw.size() / 2:
				line.append(Vector2(raw[i * 2], raw[i * 2 + 1]))
			var color: Color = part[1]
			if part[0] == "borders_country" and not (home in [x.a, x.b]):
				color = Color(Look.INK, 0.6)
			_lines.append([line, color, part[2]])
	var towns: Array = _all.cities.filter(func(c: Dictionary) -> bool: return box.grow(-span * 0.03).has_point(Vector2(c.x, c.y)))
	towns.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.pop) * (6.0 if a.capital else 1.0) > float(b.pop) * (6.0 if b.capital else 1.0))
	for c: Dictionary in towns:
		var p := Vector2(c.x, c.y)
		if _cities.size() >= 13 or _cities.any(func(q: Array) -> bool: return absf(q[0].x - p.x) < span * 0.17 and absf(q[0].y - p.y) < span * 0.055):
			continue
		_cities.append([p, c["name_" + I18n.lang] if c.has("name_" + I18n.lang) else c.name_en, bool(c.capital)])
	for c: Dictionary in _all.country_labels:
		var p := Vector2(c.x, c.y)
		if box.grow(-span * 0.08).has_point(p):
			_names.append([p, _name(c.iso3), c.iso3])
	_names.sort_custom(func(a: Array, b: Array) -> bool: return (int(a[2] == home) * 2 + int(a[2] == foe)) > (int(b[2] == home) * 2 + int(b[2] == foe)))

func _name(iso: String) -> String:
	for i in Game.defs.countries.size():
		if Game.defs.countries[i].iso3 == iso:
			return Game.country_name(i)
	return iso

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.PAPER_DIM)
	var step := 46.0
	for i in int(size.x / step) + 1:
		draw_line(Vector2(i * step, 0), Vector2(i * step, size.y), Color(Look.INK, 0.06), 1.0)
	for i in int(size.y / step) + 1:
		draw_line(Vector2(0, i * step), Vector2(size.x, i * step), Color(Look.INK, 0.06), 1.0)
	if _lines.is_empty():
		_frame()
		return
	var k := size.x / (span * 2.0)
	var move := size * 0.5 - _center * k
	for l: Array in _lines:
		var pts: PackedVector2Array = l[0]
		var out := PackedVector2Array()
		for p in pts:
			out.append(p * k + move)
		draw_polyline(out, l[1], l[2], true)
	var taken: Array = []
	for n: Array in _names:
		var p: Vector2 = n[0] * k + move
		var tone: Color = Look.RED if n[2] == foe else (Look.BLUE if n[2] == home else Look.TEXT_DIM)
		var half := Look.caps_bold.get_string_size(n[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 21).x * 0.5
		p = Vector2(clampf(p.x, half + 14.0, size.x - half - 14.0), clampf(p.y - 10.0, 34.0, size.y - 16.0))
		var free := false
		for shift: float in [0.0, 24.0, -24.0]:
			var y := p.y + shift
			if not _cities.any(func(c: Array) -> bool:
				var q: Vector2 = c[0] * k + move
				return absf(q.y - y + 4.0) < 20.0 and q.x > p.x - half - 95.0 and q.x < p.x + half + 8.0):
				p.y = y
				free = true
				break
		if not free and n[2] != home and n[2] != foe:
			continue
		var spot := Rect2(p.x - half, p.y - 18.0, half * 2.0, 24.0)
		if taken.any(func(q: Rect2) -> bool: return q.intersects(spot)):
			continue
		taken.append(spot)
		_caption(p, n[1], Look.caps_bold, 21, Color(tone, 0.85), true)
	for c: Array in _cities:
		var p: Vector2 = c[0] * k + move
		if c[2]:
			draw_rect(Rect2(p - Vector2(4, 4), Vector2(8, 8)), Look.INK)
		else:
			draw_circle(p, 3.0, Look.INK)
		var wide := Look.serif.get_string_size(c[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x
		_caption(p + Vector2(7 if p.x + wide + 14.0 < size.x else -wide - 7.0, 5), c[1], Look.serif, 14, Look.INK, false)
	var o := size * 0.5
	for i in 2:
		var f := fmod(_wave + i * 0.5, 1.0)
		draw_arc(o, 10.0 + f * 58.0, 0, TAU, 48, Color(Look.RED, (1.0 - f) * (0.35 + 0.5 * heat)), 2.5, true)
	draw_circle(o, 6.5, Look.RED)
	draw_arc(o, 11.0, 0, TAU, 32, Look.RED, 2.0, true)
	_frame()

func _caption(p: Vector2, s: String, font: Font, fs: int, color: Color, middle: bool) -> void:
	if middle:
		p.x -= font.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs).x * 0.5
	draw_string_outline(font, p, s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, 5, Color(Look.PAPER_DIM, 0.9))
	draw_string(font, p, s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, color)

func _frame() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.BRASS, false, 2.0)
	draw_rect(Rect2(Vector2(5, 5), size - Vector2(10, 10)), Color(Look.INK, 0.35), false, 1.0)
