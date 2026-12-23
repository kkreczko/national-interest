class_name NetworkGraph
extends Control

signal picked(id: String)
var nodes: Array = []
var edges: Array = []
var _pos := {}
var _hover := ""

func _init() -> void:
	custom_minimum_size = Vector2(300, 420)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	resized.connect(_layout)

func show_network(d: Dictionary) -> void:
	nodes = d.nodes
	edges = d.edges
	_layout()

func _layout() -> void:
	if nodes.is_empty() or size.x < 50:
		return
	var r := RandomNumberGenerator.new()
	r.seed = 5
	var p := {}
	for n in nodes:
		p[n.id] = Vector2(0.001 * r.randf(), 0.001 * r.randf()) if int(n.step) == 0 else Vector2.from_angle(r.randf() * TAU) * (0.3 + 0.35 * int(n.step))
	var root: String = nodes.filter(func(n: Dictionary) -> bool: return int(n.step) == 0)[0].id
	for it in 160:
		var f := {}
		for a in nodes:
			f[a.id] = -p[a.id] * 0.04
		for i in nodes.size():
			for j in i:
				var d: Vector2 = p[nodes[i].id] - p[nodes[j].id]
				var push := d / maxf(d.length_squared(), 0.002) * 0.012
				f[nodes[i].id] += push
				f[nodes[j].id] -= push
		for e in edges:
			var d: Vector2 = p[e.to] - p[e.from]
			var pull := d * (d.length() - 0.38) * 0.25
			f[e.from] += pull
			f[e.to] -= pull
		for n in nodes:
			if n.id != root:
				p[n.id] += (f[n.id] as Vector2).limit_length(0.06 * (1.0 - it / 170.0))
	var box := Rect2(p[root], Vector2.ZERO)
	for v in p.values():
		box = box.expand(v)
	_pos.clear()
	for k in p:
		_pos[k] = Vector2(70, 34) + (p[k] - box.position) / box.size.max(Vector2(0.01, 0.01)) * (size - Vector2(140, 74))
	queue_redraw()

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouse:
		var near := ""
		for k in _pos:
			if (_pos[k] as Vector2).distance_to(e.position) < 18:
				near = k
		if near != _hover:
			_hover = near
			mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if near != "" else Control.CURSOR_ARROW
			queue_redraw()
	if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _hover != "":
		picked.emit(_hover)

func _draw() -> void:
	for e in edges:
		if not _pos.has(e.from) or not _pos.has(e.to):
			continue
		var on: bool = _hover != "" and (e.from == _hover or e.to == _hover)
		var c := Look.CINNABAR if float(e.strength) < 0 else (Look.OCHRE if e.secret else Look.SEA)
		draw_line(_pos[e.from], _pos[e.to], Color(c, 1.0 if on else 0.45), 1.0 + 2.5 * absf(e.strength), true)
		if on:
			_tag((_pos[e.from] + _pos[e.to]) / 2, e.text, 13, Look.CHALK)
	for n in nodes:
		var at: Vector2 = _pos.get(n.id, Vector2.ZERO)
		var person: bool = str(n.id).begins_with("person")
		var c := Kit.opinion_color(n.get("opinion", 0.0)) if person else Look.STEEL
		var r := 7.0 + 9.0 * float(n.get("influence", 0.4))
		if person:
			draw_circle(at, r, c, true, -1, true)
		else:
			draw_rect(Rect2(at - Vector2(r, r) * 0.85, Vector2(r, r) * 1.7), c)
		if n.id == _hover or int(n.step) == 0:
			draw_arc(at, r + 4, 0, TAU, 32, Look.CHALK, 1.5, true)
		_tag(at + Vector2(0, r + 13), n.name, 13, Look.CHALK if n.id == _hover else Look.CHALK_DIM)

func _tag(at: Vector2, s: String, px: int, color: Color) -> void:
	if s.length() > 26:
		s = s.left(25) + "…"
	var w := Look.condensed.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x
	draw_string_outline(Look.condensed, at + Vector2(-w / 2, 4), s, HORIZONTAL_ALIGNMENT_LEFT, -1, px, 5, Look.DESK_DEEP)
	draw_string(Look.condensed, at + Vector2(-w / 2, 4), s, HORIZONTAL_ALIGNMENT_LEFT, -1, px, color)
