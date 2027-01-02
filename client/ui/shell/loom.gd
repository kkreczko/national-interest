class_name Loom
extends Control

const HEAD := 26.0
const EDGE := 6.0
const PAD := 10.0
const GAP := 40.0
const LEAN := 130.0
const PARTS := 24
const LEAST := 1.5
const NEAR := 4.0
const SPOKEN := 11.0
var nodes: Array = []
var ties: Array = []
var heads: Dictionary = {}
var wide := 236.0
var _of := {}
var _cols: Array = []
var _lit := {}
var _path := {}
var _held := ""
var _over := Control.new()

static func of(list: Array, links: Array, names := {}, across := 236.0) -> Loom:
	var l := Loom.new()
	l.nodes = list
	l.ties = links
	l.heads = names
	l.wide = across
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	l._set_up()
	l.resized.connect(l._lay)
	l.mouse_exited.connect(l._light.bind(""))
	return l

static func block(items: Array, tone: Color, hot := false) -> PanelContainer:
	var c := PanelContainer.new()
	var box := Look.box(Look.CARD, tone if hot else Color.TRANSPARENT, 0, 7)
	box.content_margin_left = 14
	box.content_margin_right = 12
	c.add_theme_stylebox_override("panel", box)
	var inner := Kit.col(-1)
	for x: Control in items:
		if x is Label and x.clip_text:
			x.clip_text = false
			x.text_overrun_behavior = TextServer.OVERRUN_NO_TRIMMING
			x.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		inner.add_child(x)
	c.add_child(inner)
	return c

func _set_up() -> void:
	var places := {}
	for n: Dictionary in nodes:
		_of[n.key] = n
		n.into = []
		n.out = []
		places.get_or_add(int(n.col), []).append(n)
	ties = ties.filter(func(t: Dictionary) -> bool: return _of.has(t.from) and _of.has(t.to))
	for i in ties.size():
		ties[i].id = i
		_of[ties[i].from].out.append(ties[i])
		_of[ties[i].to].into.append(ties[i])
	var order: Array = places.keys()
	order.sort()
	for k: int in order:
		_cols.append(places[k])
	for n: Dictionary in nodes:
		var c: Control = n.body
		c.mouse_filter = Control.MOUSE_FILTER_PASS
		c.mouse_entered.connect(_light.bind(str(n.key)))
		add_child(c)
		c.minimum_size_changed.connect(func() -> void: _lay.call_deferred())
	_over.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_over.draw.connect(_speak)
	add_child(_over)
	_lay()

func _span(list: Array, end: String) -> float:
	return list.reduce(func(n: float, t: Dictionary) -> float: return n + maxf(float(t[end]), LEAST), 0.0)

func _step() -> float:
	return _across() + maxf((size.x - _across() * _cols.size()) / maxf(_cols.size() - 1, 1.0), 30.0) if _cols.size() > 1 else 0.0

func _across() -> float:
	return minf(wide, maxf((size.x - GAP * (_cols.size() - 1)) / maxf(_cols.size(), 1.0), LEAN))

func _lay() -> void:
	var most := 0.0
	for list: Array in _cols:
		var y := 0.0
		for n: Dictionary in list:
			n.tall = maxf(maxf(n.body.get_combined_minimum_size().y, float(n.get("tall_least", 0.0))), maxf(_span(n.into, "b"), _span(n.out, "a")))
			y += n.tall + PAD
		most = maxf(most, y - PAD)
	for i in _cols.size():
		var used: float = _cols[i].reduce(func(s: float, n: Dictionary) -> float: return s + n.tall + PAD, -PAD)
		var y := HEAD + (most - used) * 0.5
		for n: Dictionary in _cols[i]:
			n.box = Rect2(roundf(i * _step()), roundf(y), _across(), n.tall)
			n.body.position = n.box.position
			n.body.size = n.box.size
			y += n.tall + PAD
	for n: Dictionary in nodes:
		_ends(n, n.into, "from", "b", "y1")
		_ends(n, n.out, "to", "a", "y0")
	if absf(custom_minimum_size.y - (HEAD + most + 4.0)) > 0.5:
		custom_minimum_size = Vector2(LEAN * _cols.size(), HEAD + most + 4.0)
	_over.size = size
	_redraw()

func _ends(n: Dictionary, list: Array, other: String, end: String, put: String) -> void:
	list.sort_custom(func(s: Dictionary, t: Dictionary) -> bool:
		var p: Rect2 = _of[s[other]].box
		var q: Rect2 = _of[t[other]].box
		return p.get_center().y < q.get_center().y if p.get_center().y != q.get_center().y else int(s.id) < int(t.id))
	var y: float = n.box.get_center().y - _span(list, end) * 0.5
	for t: Dictionary in list:
		var k := maxf(float(t[end]), LEAST)
		t[put] = y + k * 0.5
		y += k

func _walk(key: String, side: String, other: String, seen: Dictionary) -> void:
	for t: Dictionary in _of[key][side]:
		_lit[int(t.id)] = true
		if not seen.has(t[other]):
			seen[t[other]] = true
			if not _of[t[other]].get("hub", false):
				_walk(str(t[other]), side, other, seen)

func _light(key: String, tie := -1) -> void:
	var held := key if tie < 0 else "#%d" % tie
	if held == _held:
		return
	_held = held
	_lit = {}
	_path = {}
	if key != "":
		_path[key] = true
		_walk(key, "into", "from", _path)
		_walk(key, "out", "to", _path)
	elif tie >= 0:
		_lit[tie] = true
		_path = {ties[tie].from: true, ties[tie].to: true}
	for n: Dictionary in nodes:
		n.body.modulate.a = 1.0 if _path.is_empty() or _path.has(n.key) else 0.42
	_redraw()

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		for t: Dictionary in ties:
			var from: Rect2 = _of[t.from].box
			var to: Rect2 = _of[t.to].box
			var k: float = (e.position.x - from.end.x) / maxf(to.position.x - from.end.x, 1.0)
			if k > 0.0 and k < 1.0 and absf(e.position.y - _bend(t, k)) <= maxf(_thick(t, k) * 0.5, NEAR):
				_light("", int(t.id))
				return
		if not nodes.any(func(n: Dictionary) -> bool: return n.box.has_point(e.position)):
			_light("")

func _redraw() -> void:
	queue_redraw()
	_over.queue_redraw()

func _bend(t: Dictionary, k: float) -> float:
	return lerpf(float(t.y0), float(t.y1), k * k * (3.0 - 2.0 * k))

func _thick(t: Dictionary, k: float) -> float:
	return lerpf(maxf(float(t.a), LEAST), maxf(float(t.b), LEAST), k * k * (3.0 - 2.0 * k))

func _ribbon(t: Dictionary, lit: bool) -> void:
	var x0: float = _of[t.from].box.end.x
	var x1: float = _of[t.to].box.position.x
	var ink: Color = t.get("tone", Look.TEXT_DIM)
	var tone := Look.SHEET.lerp(ink, 0.78 if lit else 0.13 if not _lit.is_empty() else 0.42)
	var over := PackedVector2Array()
	var under := PackedVector2Array()
	for i in PARTS + 1:
		var k := float(i) / PARTS
		var at := Vector2(lerpf(x0, x1, k), _bend(t, k))
		var half := Vector2(0, _thick(t, k) * 0.5)
		over.append(at - half)
		under.append(at + half)
	under.reverse()
	draw_colored_polygon(over + under, tone)
	if t.a > 4.0 and t.b > 4.0:
		under.reverse()
		draw_polyline(over, Look.SHEET, 1.0, true)
		draw_polyline(under, Look.SHEET, 1.0, true)

func _say(words: String, at: Vector2, ink: Color, px: int, plate: bool) -> void:
	var font := Look.condensed_bold
	var need := font.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x
	if plate:
		_over.draw_rect(Rect2(at.x - need * 0.5 - 5.0, at.y - px * 0.5 - 4.0, need + 10.0, px + 8.0), Look.SHEET)
	Drawn.put(_over, font, Vector2(at.x - need * 0.5, at.y + px * 0.36), words, HORIZONTAL_ALIGNMENT_LEFT, -1, px, ink)

func _draw() -> void:
	if ties.any(func(t: Dictionary) -> bool: return not t.has("y0") or not t.has("y1")):
		return
	for i in _cols.size():
		var words := str(heads.get(int(_cols[i][0].col), ""))
		if words != "":
			Drawn.put(self, Look.ui, Vector2(roundf(i * _step()), 15.0), words, HORIZONTAL_ALIGNMENT_LEFT, _across() if i == _cols.size() - 1 else _step() - 8.0, Look.sized(13), Look.TEXT_DIM)
	var order := ties.duplicate()
	order.sort_custom(func(s: Dictionary, t: Dictionary) -> bool: return _lit.has(int(s.id)) < _lit.has(int(t.id)) if _lit.has(int(s.id)) != _lit.has(int(t.id)) else float(s.a) > float(t.a))
	for t: Dictionary in order:
		if _lit.has(int(t.id)) or not t.get("faint", false):
			_ribbon(t, _lit.has(int(t.id)))
	for n: Dictionary in nodes:
		var faint := 1.0 if _path.is_empty() or _path.has(n.key) else 0.35
		for side: Array in [[n.into, "b", n.box.position.x], [n.out, "a", n.box.end.x]]:
			if not side[0].is_empty():
				var k := _span(side[0], side[1])
				draw_rect(Rect2(side[2] - (EDGE if side[1] == "b" else 0.0), n.box.get_center().y - k * 0.5, EDGE, k), Look.SHEET.lerp(n.get("tone", Look.TEXT_DIM), faint))

func _speak() -> void:
	var said: Array = []
	for t: Dictionary in ties:
		var lit := _lit.has(int(t.id))
		var words := str(t.get("words", ""))
		if words == "" or not t.has("y0") or (not lit if not _lit.is_empty() else float(t.b) < SPOKEN):
			continue
		var x0: float = _of[t.from].box.end.x
		var x1: float = _of[t.to].box.position.x
		var need := Look.condensed_bold.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x
		if not lit and (need > x1 - x0 - EDGE * 2.0 or x1 - x0 > _step()):
			continue
		var at := Vector2((x0 + x1) * 0.5, _bend(t, 0.5))
		var near := func(p: Vector2) -> bool: return absf(p.y - at.y) < 19.0 and absf(p.x - at.x) < need
		for k: int in 8:
			if not said.any(near):
				break
			at.y += 19.0
		said.append(at)
		_say(words, at, Look.TEXT, 13, lit)
	if _held.begins_with("#"):
		var t: Dictionary = ties[int(_held.trim_prefix("#"))]
		_say("%s → %s: %s" % [_of[t.from].name, _of[t.to].name, t.get("full", t.get("words", ""))], Vector2(size.x * 0.5, 11.0), Look.TEXT, 14, true)

func table() -> Array:
	return [[Kit.t("shell.export.from"), Kit.t("shell.export.to"), Export.value(self), Kit.t("shell.export.shown")]] + ties.map(func(t: Dictionary) -> Array: return [str(_of[t.from].name), str(_of[t.to].name), float(t.value) * Export.per(self), str(t.get("full", t.get("words", "")))])
