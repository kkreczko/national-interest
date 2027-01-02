extends RefCounted

const LEAST := 0.004
const MOST := 15.0
const THIN := 1.2
const OURS := 2.6
const SMALL := 0.02
const FINE := 160.0
const MARGIN := 80.0

var _store: RefCounted
var _captions: Control
var _lines: Array = []
var _top := 1.0

func _init(store: RefCounted, captions: Control) -> void:
	_store = store
	_captions = captions

func take(edges: Array) -> void:
	_lines = []
	_top = edges.reduce(func(n: float, e: Array) -> float: return maxf(n, float(e[1]) + float(e[2]) + float(e[3])), 1e-9)
	var known: Array = _store.tables.net.edges
	var least: float = SMALL * edges.reduce(func(n: float, e: Array) -> float: return maxf(n, float(e[2]) + float(e[3])), 0.0)
	for e: Array in edges:
		var ours := maxf(float(e[2]), float(e[3])) > least
		if float(e[1]) < _top * LEAST and not ours:
			continue
		var i := int(e[0])
		var line := PackedVector2Array()
		if i < known.size() and known[i].size() > 10 and int(known[i][0]) == i:
			var from := int(known[i][8])
			for k in range(from, from + int(known[i][9])):
				line.append(Vector2(_store.tracks[k * 2], _store.tracks[k * 2 + 1]))
		elif int(e[4]) < _store.regions.size() and int(e[5]) < _store.regions.size():
			line = PackedVector2Array([_store.town(int(e[4])), _store.town(int(e[5]))])
		if line.size() < 2:
			continue
		for k in range(1, line.size()):
			line[k].x = line[k - 1].x + wrapf(line[k].x - line[k - 1].x, -4096.0, 4096.0)
		_lines.append([line, float(e[1]), float(e[2]) if ours else 0.0, float(e[3]) if ours else 0.0])
	_lines.sort_custom(func(a: Array, b: Array) -> bool: return a[2] + a[3] < b[2] + b[3] if a[2] + a[3] != b[2] + b[3] else a[1] < b[1])

func draw(on: Control, span: float, fade: float) -> void:
	var step := span / FINE
	var room := Rect2(Vector2.ZERO, on.size).grow(MARGIN)
	for l: Array in _lines:
		var world: PackedVector2Array = l[0]
		var line := PackedVector2Array()
		var last := world[0]
		var seen := false
		for k in world.size():
			if k > 0 and k < world.size() - 1 and world[k].distance_to(last) < step:
				continue
			last = world[k]
			var p: Vector2 = _captions.point(last)
			if not line.is_empty() and line[-1].distance_to(p) > on.size.x * 0.7:
				if seen:
					_stroke(on, line, l, fade)
				line = PackedVector2Array()
			seen = seen or room.has_point(p)
			line.append(p)
		if seen and line.size() > 1:
			_stroke(on, line, l, fade)

func _wide(v: float) -> float:
	return maxf(MOST * sqrt(v / _top), THIN)

func _stroke(on: Control, line: PackedVector2Array, l: Array, fade: float) -> void:
	if line.size() < 2:
		return
	if l[1] > 0.0:
		on.draw_polyline(line, Color(Book.ink("economy"), 0.5 * fade), _wide(l[1] + l[2] + l[3]), true)
	if l[2] + l[3] > 0.0:
		on.draw_polyline(line, Color(Look.GREEN if l[2] >= l[3] else Look.fill(Look.RED), 0.95 * fade), maxf(_wide(l[2] + l[3]), OURS), true)
