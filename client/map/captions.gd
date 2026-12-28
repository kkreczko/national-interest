extends Control

var rise := 1.0
var _store: RefCounted
var _rig: Camera3D
var _cities: Array = []
var _order: Array = []
var _shown := {}
var _boxes: Array[Rect2] = []
var _wait := 0.0
var _names: Node
var _picked: Array = []
var _picked_for := -1.0
var _widths := {}
var blocked: Array[Rect2] = []
var _clear := Rect2()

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
	if (moved or _clear != Game.clear) and _wait <= 0.0:
		_clear = Game.clear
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
	if moved or alive:
		queue_redraw()

func point(p: Vector2) -> Vector2:
	var x: float = p.x + 8192.0 * roundf((_rig.focus.x - p.x) / 8192.0)
	return _rig.unproject_position(Vector3(x, _store.relief(p, rise), p.y))

func _choose() -> void:
	var span: float = _rig.span
	for s: Array in _shown.values():
		s[1] = false
	if span > 820.0:
		return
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
	for f: Array in _names.frames:
		var spot: Vector2 = f[0]
		if absf(spot.y - mid.y) > half.y:
			continue
		var em: float = f[1] * ratio
		if em > 13.0 and em < 90.0 and (f[4] == 0.0 or em * f[4] / f[1] > size.y * 0.1) and absf(wrapf(spot.x - mid.x, -4096.0, 4096.0)) < half.x:
			var c := point(f[0])
			var w: float = f[2] / f[1] * em * 0.5
			var box := Vector2(absf(cos(f[3])) * w + absf(sin(f[3])) * em * 0.4, absf(sin(f[3])) * w + em * 0.4)
			if Game.clear.has_area() and Look.land.has("most"):
				var small := minf(1.0, Look.land.most * size.y / 900.0 / em) if f[4] == 0.0 else 1.0
				box *= small
				var room := Game.clear.grow(-12.0)
				c = c.clamp(room.position + box, (room.end - box).max(room.position + box))
			soft.append(Rect2(c - box, box * 2.0))
	var count := 0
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
		var old: int = _shown[i][2] if _shown.has(i) else -1
		var best := -1
		for pass_i in 2:
			for k: int in ([old, 0, 1, 2, 3] if old >= 0 else [0, 1, 2, 3]):
				var r := _box(at, w, fs, k, c)
				if k == 2 and c[6] > 0 and Look.look == "d":
					continue
				if _free(r, _boxes) and (pass_i == 1 or _free(r, soft)):
					best = k
					break
			if best >= 0 or (c[3] < 3.0e5 and c[6] == 0):
				break
			if Look.look == "d":
				best = _least(at, w, fs, c, soft)
				break
		if best < 0 or Game.clear.has_area() and not Game.clear.encloses(_box(at, w, fs, best, c)):
			continue
		_boxes.append(_box(at, w, fs, best, c).grow(2.0))
		if _shown.has(i):
			_shown[i][1] = true
			_shown[i][2] = best
		else:
			_shown[i] = [0.0, true, best]
		count += 1
		if count > 80 * _rig.breadth():
			break

func _least(at: Vector2, w: float, fs: int, c: Array, soft: Array[Rect2]) -> int:
	var best := -1
	var low := INF
	for k: int in ([0, 1, 3] if c[6] > 0 else [0, 1, 2, 3]):
		var r := _box(at, w, fs, k, c)
		if not _free(r, _boxes):
			continue
		var over := 0.0
		for b in soft:
			over += b.intersection(r).get_area()
		if over < low:
			low = over
			best = k
	return best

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
	return Rect2(at.x - w * 0.5, at.y + d, w, h)

func _draw() -> void:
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
		draw_string_outline(font, base, text, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, 3 if Look.look == "d" else 6, Color(Look.PAPER, a * 0.82))
		draw_string(font, base, text, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, Color(Look.INK, a))
