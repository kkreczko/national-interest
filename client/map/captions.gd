extends Control

var rise := 1.0
var _store: RefCounted
var _rig: Camera3D
var _cities: Array = []
var _order: Array = []
var _shown := {}
var _boxes: Array[Rect2] = []
var _wait := 0.0
var _due := false
var _names: Node
var _picked: Array = []
var _picked_for := -1.0
var _widths := {}
var blocked: Array[Rect2] = []
var _clear := Rect2()
var _pins: Array[Rect2] = []
var _strays: Array = []
var states_at: Array = []
var _lands: Array = []
var named: Array[Rect2] = []
var muted := PackedVector2Array()
var mutes := 0
var handed := false
var round := 0
const STRAY := 26
const LEAST := 10.0
const STRAY_FROM := 900.0
const RUNS := 8
const SMALL := 2.0e5
const SMALL_FROM := 190.0
const Names := preload("res://map/names.gd")
const MUTED := 48
const CITIES := 820.0
const SIDES := [0, 1, 3, 2, 4, 5, 6, 7]

func setup(store: RefCounted, rig: Camera3D, names: Node) -> void:
	_store = store
	_rig = rig
	_names = names
	_cities = store.atlas.cities
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	_order = range(_cities.size())
	_order.sort_custom(func(a: int, b: int) -> bool: return _rank(a) > _rank(b))

func _rank(i: int) -> float:
	return float(_cities[i][3]) * (6.0 if _cities[i][6] > 0 else 1.0)

func reset() -> void:
	_shown.clear()
	_widths.clear()
	_wait = 0.0

func step(dt: float, moved: bool) -> void:
	_wait -= dt
	var turned := _clear != Game.clear or _pins != blocked
	_due = _due or moved or turned
	if _due and _wait <= 0.0:
		_due = false
		_clear = Game.clear
		_pins = blocked
		_wait = 0.09
		_choose()
	var alive := false
	for i: int in _shown.keys():
		var s: Array = _shown[i]
		var before: float = s[0]
		s[0] = move_toward(s[0], 1.0 if s[1] else 0.0, dt * 5.0)
		alive = alive or before != s[0]
		if s[0] <= 0.0 and not s[1]:
			_shown.erase(i)
	if moved or alive or turned:
		queue_redraw()

func point(p: Vector2) -> Vector2:
	var x: float = p.x + 8192.0 * roundf((_rig.focus.x - p.x) / 8192.0)
	return _rig.unproject_position(Vector3(x, _store.relief(p, rise), p.y))

func _choose() -> void:
	round += 1
	var span: float = _rig.span
	for s: Array in _shown.values():
		s[1] = false
	var least := 4.0e6 if span > 520.0 else 1.4e6 if span > 330.0 else 5.0e5 if span > 190.0 else 1.6e5 if span > 90.0 else 0.0
	if least != _picked_for:
		_picked_for = least
		_picked = _order.filter(func(i: int) -> bool: return _cities[i][3] >= least or _cities[i][6] > 0)
	var view := Rect2(Vector2(-60, -20), size + Vector2(120, 40))
	var half := Vector2(span * size.x / maxf(size.y, 1.0) * 0.75 + 4.0, span * 0.95 + 4.0)
	_boxes = blocked.duplicate()
	var soft: Array[Rect2] = []
	var ratio: float = size.y / maxf(get_window().size.y, 1.0) / _rig.pixel
	var mid: Vector2 = _rig.focus
	var seen := {}
	states_at = []
	_lands = []
	for f: Array in _names.frames:
		var spot: Vector2 = f[0]
		if absf(spot.y - mid.y) > half.y:
			continue
		var em: float = f[1] * ratio
		if f[4] > 0.0 and span > float(Looks.LAND.regions):
			continue
		if em > 9.0 and (em < 900.0 or Game.clear.has_area()) and absf(wrapf(spot.x - mid.x, -4096.0, 4096.0)) < half.x:
			var c := point(f[0])
			var w: float = f[2] / f[1] * em * 0.5
			var half_long: float = w if f[4] == 0.0 else float(f[5]) / f[1] * em
			var shrunk := 1.0
			var box := Vector2(absf(cos(f[3])) * w + absf(sin(f[3])) * em * 0.4, absf(sin(f[3])) * w + em * 0.4)
			if Game.clear.has_area():
				var small := minf(1.0, Looks.LAND.most * (1.0 if f[4] == 0.0 else 0.62) / em)
				box *= small
				shrunk = small
				var room := Game.clear.grow(-12.0)
				var into := c.clamp(room.position + box, (room.end - box).max(room.position + box))
				if f[4] == 0.0:
					var way: Variant = _slide(f, ratio)
					if way == null:
						continue
					seen[f[5]] = true
					into = c + way
				c = into
			if f[4] == 0.0 or f[6] < 0:
				soft.append(Rect2(c - box, box * 2.0))
			if f[4] == 0.0:
				states_at.append([c, f[3], half_long * shrunk, em * shrunk * 0.5])
			else:
				_lands.append([c, f[3], half_long * shrunk, em * shrunk * 0.5, spot, f[6]])
	_strays = []
	if span <= CITIES:
		_gather(seen, soft, ratio)
	if span > CITIES:
		_mute()
		return
	for i: int in _picked:
		var c: Array = _cities[i]
		if absf(c[5] - mid.y) > half.y or absf(wrapf(c[4] - mid.x, -4096.0, 4096.0)) > half.x:
			continue
		if c[3] < least and span >= 620.0:
			continue
		var p := Vector2(c[4], c[5])
		var at := point(p)
		if not view.has_point(at):
			continue
		var fs := _size(c)
		var w := _wide(i, c, fs)
		_place(i, c, at, w, fs, soft, ratio)
	_mute()

func _mute() -> void:
	muted = PackedVector2Array()
	for x: Array in _lands:
		if x[5] >= 0 and _shown.has(x[5]) and _shown[x[5]][1]:
			muted.append(x[4])
			continue
		for s: Array in states_at:
			if x[0].distance_to(s[0]) < x[2] + s[2] + x[3] + s[3] and Names.over(x[0], x[1], x[2], x[3], s) > 0.0:
				muted.append(x[4])
				break
	named.clear()
	for s: Array in states_at:
		var reach := Vector2(absf(cos(s[1])) * s[2] + absf(sin(s[1])) * s[3], absf(sin(s[1])) * s[2] + absf(cos(s[1])) * s[3])
		named.append(Rect2(s[0] - reach, reach * 2.0))
	mutes = mini(muted.size(), MUTED)
	muted.resize(MUTED)

func _whose(at: Vector2, home: Vector2, ratio: float) -> int:
	var land: int = _store.pick(_rig.focus + (at - home) / ratio)
	return _store.owner_of[land] if land >= 0 else -1

func hand(over: bool) -> void:
	handed = over
	queue_redraw()

func states() -> Array:
	var out: Array = []
	var ratio: float = size.y / maxf(get_window().size.y, 1.0) / _rig.pixel
	var room := Rect2(Vector2.ZERO, size)
	var seen := {}
	if Game.clear.has_area():
		for f: Array in _names.frames:
			if f[4] > 0.0:
				continue
			var spot: Vector2 = f[0]
			var at := point(spot)
			if not room.has_point(at):
				continue
			var eye: Vector3 = _rig.global_position
			var x: float = spot.x + 8192.0 * roundf((_rig.focus.x - spot.x) / 8192.0)
			var near := eye.distance_to(Vector3(_rig.focus.x, 0.0, _rig.focus.y)) / eye.distance_to(Vector3(x, 0.0, spot.y))
			var em: float = minf(f[1] * ratio * near, Looks.LAND.most)
			var way: Variant = _slide(f, ratio) if em >= LEAST else null
			if way == null:
				continue
			seen[f[5]] = true
			out.append([f[5], _store.country_name(f[5]), at + way, f[3], int(em)])
	for x: Array in _strays:
		if not seen.has(x[3]):
			out.append([x[3], x[0], point(x[1]), 0.0, STRAY])
	return out

func _wing(r: Rect2) -> bool:
	var z := Screen.zone()
	return r.end.x < z.position.x or r.position.x > z.end.x

func _slide(f: Array, ratio: float) -> Variant:
	var spot: Vector2 = f[0]
	var x: float = spot.x + 8192.0 * roundf((_rig.focus.x - spot.x) / 8192.0)
	var eye: Vector3 = _rig.global_position
	var near := eye.distance_to(Vector3(_rig.focus.x, 0.0, _rig.focus.y)) / eye.distance_to(Vector3(x, 0.0, spot.y))
	var scale := minf(ratio * near, Looks.LAND.most / f[7])
	var half: Vector2 = f[6] * scale
	var edge := 14.0 * size.y / maxf(get_window().size.y, 1.0)
	var low: Vector2 = Game.clear.position + half + Vector2(edge, edge)
	var high: Vector2 = Game.clear.end - half - Vector2(edge, edge)
	var on: Vector2 = _rig.unproject_position(Vector3(x, 0.0, spot.y))
	if _wing(Rect2(on - half, half * 2.0).grow(edge)):
		return Vector2.ZERO
	var off := on.clamp(low, high.max(low)) - on
	if low.x > high.x or maxf(absf(off.x) / half.x, absf(off.y) / maxf(half.y, half.x * 0.4)) > 0.9:
		return null
	return off

func _gather(seen: Dictionary, soft: Array[Rect2], ratio: float) -> void:
	var room := Game.clear.grow(-20.0)
	if room.size.x < 80.0 or room.size.y < 80.0 or _rig.span > STRAY_FROM:
		return
	var home := point(_rig.focus)
	var best := {}
	for y in range(int(room.position.y + 14.0), int(room.end.y - 10.0), 26):
		var held := -2
		var from := room.position.x
		for x in range(int(room.position.x), int(room.end.x) + 22, 22):
			var who := -1
			if x <= room.end.x and not Game.veil.grow(8.0).has_point(Vector2(x, y)):
				who = _whose(Vector2(x, y - 12.0), home, ratio)
				if who >= 0 and who != _whose(Vector2(x, y + 12.0), home, ratio):
					who = -1
			if who == held:
				continue
			var long := x - 22.0 - from
			if held >= 0 and not seen.has(held) and long > 40.0:
				best.get_or_add(held, []).append([long, Vector2(from + long * 0.5, y)])
			held = who
			from = x
	var dots: Array[Vector2] = []
	for i: int in _picked:
		var c: Array = _cities[i]
		if c[6] > 0:
			var dot := point(Vector2(c[4], c[5]))
			if room.has_point(dot):
				dots.append(dot)
	for who: int in best:
		var name: String = _store.country_name(who)
		var w := Look.ui_medium.get_string_size(name, HORIZONTAL_ALIGNMENT_LEFT, -1, STRAY).x
		var runs: Array = best[who].filter(func(r: Array) -> bool: return r[0] >= w + 24.0)
		if runs.is_empty():
			continue
		runs.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0])
		var at: Vector2 = runs[0][1]
		var least := INF
		for r: Array in runs.slice(0, RUNS):
			var spare: float = (r[0] - w) * 0.5 - 10.0
			for k: float in [0.0, -0.6, 0.6]:
				var here: Vector2 = r[1] + Vector2(spare * k, 0.0)
				var bad := _wet(here, w, who, home, ratio) + absf(k)
				var over := Rect2(here - Vector2(w * 0.5 + 12.0, 30.0), Vector2(w + 24.0, 60.0))
				bad += 12.0 * dots.filter(func(d: Vector2) -> bool: return over.has_point(d)).size()
				if bad < least:
					least = bad
					at = here
		var spot: Vector2 = _rig.focus + (at - home) / ratio
		for k in 3:
			spot += (at - point(spot)) / ratio
		_strays.append([name, spot, w, who])
		soft.append(Rect2(at - Vector2(w * 0.5, STRAY * 0.45), Vector2(w, STRAY * 0.9)))
		states_at.append([at, 0.0, w * 0.5, STRAY * 0.5])

func _wet(at: Vector2, w: float, who: int, home: Vector2, ratio: float) -> float:
	var bad := 0.0
	for y: float in [-14.0, 0.0, 14.0]:
		for n in 7:
			var p: Vector2 = _rig.focus + (at + Vector2(w * (n / 6.0 - 0.5) * 1.12, y) - home) / ratio
			var land: int = _store.pick(p)
			if (_store.owner_of[land] if land >= 0 else -1) != who:
				bad += 3.0
			elif _store.km(p) <= 0.0:
				bad += 2.0
	return bad

func _place(i: int, c: Array, at: Vector2, w: float, fs: int, soft: Array[Rect2], ratio: float) -> void:
	if c[3] < SMALL and _rig.span > SMALL_FROM:
		return
	var dot := Rect2(at - Vector2(7, 7), Vector2(14, 14))
	var home: int = _store.pick(Vector2(c[4], c[5]))
	var held: int = _store.owner_of[home] if home >= 0 else -1
	var old: int = _shown[i][2] if _shown.has(i) else -1
	var best := -1
	var least := 0.9 if c[6] > 0 else 0.45
	for k: int in SIDES:
		var r := _box(at, w, fs, k, c)
		if not _free(r.grow(1.0), _boxes) or Game.clear.has_area() and not Game.clear.encloses(r.grow(4.0)) and not _wing(r.grow(4.0)) or Game.veil.intersects(r):
			continue
		var bad := 0.0 if k == old else 0.05 + 0.02 * k
		for b in soft:
			bad += 2.0 * b.intersection(r).get_area() / r.get_area()
		for n in 7:
			var off := Vector2(r.position.x + r.size.x * n / 6.0, r.get_center().y) - at
			var land: int = _store.pick(Vector2(c[4], c[5]) + off / ratio)
			if (_store.owner_of[land] if land >= 0 else -1) != held:
				bad += 0.055
		if bad < least:
			least = bad
			best = k
	if best < 0:
		return
	_boxes.append(_box(at, w, fs, best, c).grow(3.0))
	_boxes.append(dot)
	if _shown.has(i):
		_shown[i][1] = true
		_shown[i][2] = best
	else:
		_shown[i] = [0.0, true, best]

func _wide(i: int, c: Array, fs: int) -> float:
	var key := i * 64 + fs
	if not _widths.has(key):
		_widths[key] = _face(c).get_string_size(c[1 if I18n.lang == "pl" else 2], HORIZONTAL_ALIGNMENT_LEFT, -1, fs).x
	return _widths[key]

func _free(r: Rect2, list: Array[Rect2]) -> bool:
	for b in list:
		if b.intersects(r):
			return false
	return true

func _size(c: Array) -> int:
	var s := 13.0 + clampf((log(maxf(c[3], 1.0e4)) / log(10.0) - 5.0) * 2.6, 0.0, 5.5) + (1.0 if c[6] > 0 else 0.0)
	return int(s + clampf(1.0 - _rig.span / 120.0, 0.0, 1.0) * 3.0)

func _face(c: Array) -> Font:
	return Look.ui_bold if c[6] > 0 or c[3] > 2.0e6 else Look.ui_medium

func _lift(c: Array) -> float:
	return clampf(c[7] / _rig.pixel * 0.55, 4.0, 60.0) if _rig.span < 60.0 else 4.0

func _box(at: Vector2, w: float, fs: int, k: int, c: Array) -> Rect2:
	var h := fs * 0.95
	var d := _lift(c) + 3.0
	match k:
		0:
			return Rect2(at.x + d, at.y - h * 0.5, w, h)
		1:
			return Rect2(at.x - d - w, at.y - h * 0.5, w, h)
		2:
			return Rect2(at.x - w * 0.5, at.y - d - h, w, h)
		4:
			return Rect2(at.x + d * 0.6, at.y + d * 0.6, w, h)
		5:
			return Rect2(at.x + d * 0.6, at.y - d * 0.6 - h, w, h)
		6:
			return Rect2(at.x - d * 0.6 - w, at.y + d * 0.6, w, h)
		7:
			return Rect2(at.x - d * 0.6 - w, at.y - d * 0.6 - h, w, h)
	return Rect2(at.x - w * 0.5, at.y + d, w, h)

func _draw() -> void:
	for x: Array in [] if handed else _strays:
		draw_string(Look.ui_medium, (point(x[1]) + Vector2(-x[2] * 0.5, STRAY * 0.33)).round(), x[0], HORIZONTAL_ALIGNMENT_LEFT, -1, STRAY, Color(Look.INK, 0.94))
	var near: bool = _rig.span < 60.0
	for i: int in _shown:
		var s: Array = _shown[i]
		var c: Array = _cities[i]
		var at := point(Vector2(c[4], c[5]))
		var a: float = s[0]
		var fs := _size(c)
		var font := _face(c)
		var text: String = c[1 if I18n.lang == "pl" else 2]
		var w := _wide(i, c, fs)
		var r := _box(at, w, fs, s[2], c)
		if not near:
			var d := 3.0 + (1.0 if c[3] > 1.0e6 else 0.0)
			draw_circle(at, d + 1.6, Color(Look.PAPER, a * 0.9), true, -1.0, true)
			draw_circle(at, d, Color(Look.INK, a), true, -1.0, true)
			if c[6] > 0:
				draw_circle(at, d + 3.2, Color(Look.INK, a), false, 1.3, true)
				draw_circle(at, d * 0.45, Color(Look.PAPER, a), true, -1.0, true)
		var base := Vector2(r.position.x, r.position.y + fs * 0.82).round()
		draw_string_outline(font, base, text, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, 5, Color(Look.PAPER, a * 0.95))
		draw_string(font, base, text, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, Color(Look.INK, a))
