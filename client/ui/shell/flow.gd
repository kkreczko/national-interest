class_name Flow
extends Control

const LABEL := 200.0
const NODE := 8.0
const HUB := 12.0
const PITCH := 38.0
const GAP := 5.0
const TALL := 400.0
var sides: Array = [[], []]
var tall := TALL
var _scale := 1.0
var _over := Vector2i(-1, -1)

static func of(from: Array, to: Array, height := TALL) -> Flow:
	var f := Flow.new()
	f.sides = [from, to]
	f.tall = height
	f.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	f.mouse_filter = Control.MOUSE_FILTER_PASS
	f._scale = height / maxf(maxf(f._sum(0), f._sum(1)), 1e-9)
	var need := height
	for s in 2:
		var y := 0.0
		for x: Dictionary in f.sides[s]:
			var thick := float(x.value) * f._scale
			x.thick = thick
			x.y = y + maxf(thick, PITCH) * 0.5
			y += maxf(thick, PITCH) + GAP
		need = maxf(need, y - GAP)
	for s in 2:
		var used := 0.0 if f.sides[s].is_empty() else float(f.sides[s].back().y) + maxf(f.sides[s].back().thick, PITCH) * 0.5
		var hub := (need - f._sum(s) * f._scale) * 0.5
		for i in f.sides[s].size():
			var x: Dictionary = f.sides[s][i]
			x.y += (need - used) * 0.5
			x.hub = hub + float(x.thick) * 0.5
			hub += float(x.thick)
			f._label(x, s, i)
	f.custom_minimum_size = Vector2(LABEL * 2.0 + 180.0, need)
	f.resized.connect(f._lay)
	f.mouse_exited.connect(func() -> void: f._point(Vector2i(-1, -1)))
	return f

func _sum(s: int) -> float:
	return sides[s].reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)

func _label(x: Dictionary, s: int, i: int) -> void:
	var c := Kit.col(-3)
	var way := HORIZONTAL_ALIGNMENT_RIGHT if s == 0 else HORIZONTAL_ALIGNMENT_LEFT
	var n := Kit.text(str(x.words), 16, x.get("ink", Look.TEXT), Look.condensed_bold)
	var l := Kit.text(str(x.name), 13, Look.TEXT_DIM)
	l.clip_text = true
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	l.custom_minimum_size.x = LABEL - 12.0
	n.horizontal_alignment = way
	l.horizontal_alignment = way
	c.add_child(n)
	c.add_child(l)
	c.custom_minimum_size.x = LABEL - 12.0
	c.mouse_entered.connect(func() -> void: _point(Vector2i(s, i)))
	x.label = Cards.attach(c, str(x.topic)) if str(x.get("topic", "")) != "" else Cards.skip(c)
	add_child(x.label)

func _lay() -> void:
	for s in 2:
		for x: Dictionary in sides[s]:
			var c: Control = x.label
			c.size = Vector2(LABEL - 12.0, c.get_combined_minimum_size().y)
			c.position = Vector2(0.0 if s == 0 else size.x - LABEL + 12.0, roundf(float(x.y) - c.size.y * 0.5))
	queue_redraw()

func _point(at: Vector2i) -> void:
	if at != _over:
		_over = at
		queue_redraw()

func _span(s: int) -> Array:
	var mid := size.x * 0.5
	return [LABEL + NODE, mid - HUB * 0.5] if s == 0 else [mid + HUB * 0.5, size.x - LABEL - NODE]

func _bend(x: Dictionary, s: int, t: float) -> float:
	var k := t * t * (3.0 - 2.0 * t)
	return lerpf(float(x.y), float(x.hub), k) if s == 0 else lerpf(float(x.hub), float(x.y), k)

func _gui_input(e: InputEvent) -> void:
	if not e is InputEventMouseMotion:
		return
	for s in 2:
		var span := _span(s)
		if e.position.x < span[0] or e.position.x > span[1]:
			continue
		var t: float = (e.position.x - span[0]) / maxf(span[1] - span[0], 1.0)
		for i in sides[s].size():
			var x: Dictionary = sides[s][i]
			if absf(e.position.y - _bend(x, s, t)) <= maxf(float(x.thick) * 0.5, 3.0):
				_point(Vector2i(s, i))
				return
	_point(Vector2i(-1, -1))

func _draw() -> void:
	const PARTS := 28
	for s in 2:
		var span := _span(s)
		for i in sides[s].size():
			var x: Dictionary = sides[s][i]
			var ink: Color = x.get("tone", Look.TEXT)
			var lit := _over == Vector2i(s, i)
			var half := maxf(float(x.thick), 1.0) * 0.5
			var shape := PackedVector2Array()
			for k in PARTS + 1:
				var t := float(k) / PARTS
				shape.append(Vector2(lerpf(span[0], span[1], t), _bend(x, s, t) - half))
			for k in PARTS + 1:
				var t := 1.0 - float(k) / PARTS
				shape.append(Vector2(lerpf(span[0], span[1], t), _bend(x, s, t) + half))
			var fill := Look.SHEET.lerp(ink, 0.62 if lit else 0.34)
			draw_colored_polygon(shape, fill)
			draw_polyline(shape.slice(0, PARTS + 1), Look.SHEET, 1.5, true)
			draw_polyline(shape.slice(PARTS + 1), Look.SHEET, 1.5, true)
			draw_rect(Rect2(LABEL if s == 0 else size.x - LABEL - NODE, float(x.y) - half, NODE, half * 2.0), ink)
	var total := maxf(_sum(0), _sum(1)) * _scale
	draw_rect(Rect2((size.x - HUB) * 0.5, (size.y - total) * 0.5, HUB, total), Look.TEXT)
