class_name Flow
extends Control

const LABEL := 214.0
const NODE := 8.0
const HUB := 12.0
const PITCH := 38.0
const GAP := 5.0
const TALL := 400.0
const PARTS := 28
var sides: Array = [[], []]
var tall := TALL
var _scale := 1.0
var _open := {}
var _shown: Array = [[], []]
var _lit := ""

static func of(from: Array, to: Array, height := TALL) -> Flow:
	var f := Flow.new()
	f.sides = [from, to]
	f.tall = height
	f.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	f.mouse_filter = Control.MOUSE_FILTER_PASS
	f._scale = height / maxf(maxf(f._sum(from), f._sum(to)), 1e-9)
	f._arrange()
	f.resized.connect(f._lay)
	return f

func _sum(list: Array) -> float:
	return list.reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)

func _list(s: int) -> Array:
	var out: Array = []
	for x: Dictionary in sides[s]:
		if not _open.has(str(x.name)):
			out.append(x)
			continue
		for i in x.parts.size():
			var part: Dictionary = x.parts[i].duplicate()
			part.of = str(x.name)
			part.first = i == 0
			part.tone = x.tone
			out.append(part)
	return out

func _arrange() -> void:
	Kit.clear(self)
	_shown = [_list(0), _list(1)]
	var need := tall
	var used := [0.0, 0.0]
	for s in 2:
		var y := 0.0
		for x: Dictionary in _shown[s]:
			x.thick = float(x.value) * _scale
			x.y = y + maxf(x.thick, PITCH) * 0.5
			y += maxf(x.thick, PITCH) + GAP
		used[s] = maxf(y - GAP, 0.0)
		need = maxf(need, used[s])
	for s in 2:
		var hub := (need - _sum(_shown[s]) * _scale) * 0.5
		for i in _shown[s].size():
			var x: Dictionary = _shown[s][i]
			x.y += (need - used[s]) * 0.5
			x.hub = hub + float(x.thick) * 0.5
			hub += float(x.thick)
			x.key = "%d %d" % [s, i]
			x.stream = _touch(Stream.of(self, x, s), x)
			x.label = _touch(_label(x, s), x)
			add_child(x.stream)
			add_child(x.label)
	custom_minimum_size = Vector2(LABEL * 2.0 + 140.0, need)
	_lay()

func _touch(c: Control, x: Dictionary) -> Control:
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.mouse_entered.connect(func() -> void: _light(str(x.key)))
	c.mouse_exited.connect(func() -> void: _light(""))
	if x.has("parts") or x.has("of"):
		c.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		c.gui_input.connect(func(e: InputEvent) -> void:
			if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
				_turn(str(x.get("of", x.name))))
	if x.has("card"):
		return Cards.tell(c, str(x.topic), x.card)
	return Cards.attach(c, str(x.topic)) if str(x.get("topic", "")) != "" else Cards.skip(c)

func _turn(name: String) -> void:
	if _open.has(name):
		_open.erase(name)
	else:
		_open[name] = true
	Cards.hush()
	_arrange.call_deferred()

func _label(x: Dictionary, s: int) -> Control:
	var c := Kit.col(-3)
	var way := HORIZONTAL_ALIGNMENT_RIGHT if s == 0 else HORIZONTAL_ALIGNMENT_LEFT
	var room := LABEL - 12.0
	var n := Kit.text(str(x.words), 16, x.get("ink", Look.TEXT), Look.condensed_bold)
	n.horizontal_alignment = way
	var head: Control = n
	if absf(float(x.get("change", 0.0))) >= 0.005:
		var by := Cards.skip(Kit.text(Kit.signed(x.change) + "%", 12, Look.TEXT_DIM))
		by.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		head = Kit.row([by, n] if s == 0 else [n, by], 7)
		head.alignment = BoxContainer.ALIGNMENT_END if s == 0 else BoxContainer.ALIGNMENT_BEGIN
	c.add_child(head)
	var l := Kit.text(str(x.name), 13, Look.TEXT_DIM)
	var line: Control = l
	if x.has("parts") or x.get("first", false):
		room -= 18.0
		var mark := Sign.of("down" if x.has("parts") else "up", 11, Look.TEXT)
		mark.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		line = Kit.row([mark, l] if s == 0 else [l, mark], 6)
		line.alignment = BoxContainer.ALIGNMENT_END if s == 0 else BoxContainer.ALIGNMENT_BEGIN
	l.clip_text = true
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	l.custom_minimum_size.x = room if line == l else minf(ceilf(Look.ui.get_string_size(l.text, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.sized(13)).x) + 2.0, room)
	l.horizontal_alignment = way
	c.add_child(line)
	return c

func _lay() -> void:
	for s in 2:
		for x: Dictionary in _shown[s]:
			var c: Control = x.label
			c.size = Vector2(LABEL - 12.0, c.get_combined_minimum_size().y)
			c.position = Vector2(0.0 if s == 0 else size.x - LABEL + 12.0, roundf(float(x.y) - c.size.y * 0.5))
			var top := minf(x.y, x.hub) - float(x.thick) * 0.5 - 2.0
			var span := _span(s)
			var left: float = span[0] - (NODE if s == 0 else 0.0)
			x.stream.position = Vector2(left, top)
			x.stream.size = Vector2(span[1] - span[0] + NODE, absf(float(x.y) - float(x.hub)) + float(x.thick) + 4.0)
			x.stream.queue_redraw()
	queue_redraw()

func _light(key: String) -> void:
	_lit = key
	for s in 2:
		for x: Dictionary in _shown[s]:
			x.stream.queue_redraw()

func _span(s: int) -> Array:
	var mid := size.x * 0.5
	return [LABEL + NODE, mid - HUB * 0.5] if s == 0 else [mid + HUB * 0.5, size.x - LABEL - NODE]

func _draw() -> void:
	var total := maxf(_sum(_shown[0]), _sum(_shown[1])) * _scale
	draw_rect(Rect2((size.x - HUB) * 0.5, (size.y - total) * 0.5, HUB, total), Look.TEXT)

class Stream extends Control:
	var flow: Flow
	var x: Dictionary
	var side := 0

	static func of(owner_flow: Flow, stream: Dictionary, which: int) -> Stream:
		var r := Stream.new()
		r.flow = owner_flow
		r.x = stream
		r.side = which
		return r

	func _bend(t: float) -> float:
		var k := t * t * (3.0 - 2.0 * t)
		return (lerpf(x.y, x.hub, k) if side == 0 else lerpf(x.hub, x.y, k)) - position.y

	func _has_point(p: Vector2) -> bool:
		var from := NODE if side == 0 else 0.0
		return p.x >= 0.0 and p.x <= size.x and absf(p.y - _bend(clampf((p.x - from) / maxf(size.x - NODE, 1.0), 0.0, 1.0))) <= maxf(float(x.thick) * 0.5, 3.0)

	func _draw() -> void:
		var half := maxf(float(x.thick), 1.0) * 0.5
		var from := NODE if side == 0 else 0.0
		var over := PackedVector2Array()
		var under := PackedVector2Array()
		for k in PARTS + 1:
			var t := float(k) / PARTS
			var at := Vector2(from + (size.x - NODE) * t, _bend(t))
			over.append(at - Vector2(0, half))
			under.append(at + Vector2(0, half))
		var ink: Color = x.get("tone", Look.TEXT)
		var back := under.duplicate()
		back.reverse()
		draw_colored_polygon(over + back, Look.SHEET.lerp(ink, 0.62 if flow._lit == str(x.key) else 0.34))
		if x.thick > 3.0:
			draw_polyline(over, Look.SHEET, 1.5, true)
			draw_polyline(under, Look.SHEET, 1.5, true)
		draw_rect(Rect2(0.0 if side == 0 else size.x - NODE, float(x.y) - position.y - half, NODE, half * 2.0), ink)

func table() -> Array:
	var out: Array = [["", "", Export.value(self), Kit.t("shell.export.shown")]]
	for s in 2:
		for x: Dictionary in _list(s):
			out.append([Kit.t("shell.export.from" if s == 0 else "shell.export.to"), str(x.name), float(x.value) * Export.per(self), str(x.get("words", ""))])
	return out
