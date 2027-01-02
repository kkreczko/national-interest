class_name Toasts
extends VBoxContainer

const WIDTHS := [464.0, 372.0, 300.0, 212.0]
const MARGIN := 10.0
const TOP := 84.0
const MOST := 4
const SOLID := "solid"
const WINDOW := "solid_window"
const STAGE := "solid_stage"

var level := Callable()

func _ready() -> void:
	z_index = 50
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_theme_constant_override("separation", 6)

func say(s: String, bad := false, spare := false) -> void:
	for p in get_children():
		if p.get_meta("words", "") == s and not p.is_queued_for_deletion():
			_last(p, bad)
			return
	var l := Kit.para(s, 18, Look.WARNED if bad else Look.IVORY)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.plate("alarm" if bad else "dark", 22, 12))
	p.add_child(l)
	p.mouse_filter = Control.MOUSE_FILTER_IGNORE
	p.set_meta("words", s)
	add_child(p)
	while get_child_count() > MOST:
		get_child(0).free()
	_last(p, bad)
	p.set_meta("spare", spare)
	place()

func _last(p: Control, bad: bool) -> void:
	if p.has_meta("tween"):
		p.get_meta("tween").kill()
	p.modulate.a = 1.0
	var t := p.create_tween()
	p.set_meta("tween", t)
	t.tween_interval(5.0 if bad else 3.5)
	t.tween_property(p, "modulate:a", 0.0, 0.5)
	t.tween_callback(p.queue_free)

func _process(_dt: float) -> void:
	if get_child_count() > 0 and not place():
		for p in get_children():
			if p.get_meta("spare", false):
				p.free()

func place() -> bool:
	var on: String = level.call() if level.is_valid() else SOLID
	var solid := _solid(on)
	var zone := Screen.zone() if on != STAGE else Rect2(Vector2.ZERO, Screen.view())
	for w: float in WIDTHS:
		custom_minimum_size.x = w
		reset_size()
		var box := Vector2(w, get_combined_minimum_size().y)
		var at := spot(box, solid, zone, on != SOLID)
		if at.x >= 0.0:
			position = at
			size = box
			return true
	custom_minimum_size.x = WIDTHS[0]
	reset_size()
	position = Vector2(zone.get_center().x - size.x * 0.5, TOP if on == STAGE else zone.end.y - size.y - 12.0)
	return false

func _solid(on: String) -> Array:
	var out := []
	for c: Control in get_tree().get_nodes_in_group(on):
		if c.is_visible_in_tree() and c.size.x > 1.0 and c.size.y > 1.0:
			out.append(c.get_global_rect())
	return out

static func spot(box: Vector2, solid: Array, zone: Rect2, above: bool) -> Vector2:
	var xs := [zone.get_center().x - box.x * 0.5, zone.position.x + MARGIN, zone.end.x - box.x - MARGIN - 4.0]
	var ys := [TOP]
	for r: Rect2 in solid:
		xs.append_array([r.position.x - box.x - MARGIN, r.end.x + MARGIN])
		ys.append(r.end.y + MARGIN)
	for i in range(3, xs.size()):
		for j in range(i + 1, xs.size()):
			if xs[j] > xs[i]:
				xs.append((xs[i] + xs[j]) * 0.5)
		if xs.size() > 60:
			break
	if above:
		ys.append(6.0)
	var best := Vector2(-1, -1)
	var cost := INF
	for x: float in xs:
		for y: float in ys:
			var r := Rect2(Vector2(x, y), box)
			if x < zone.position.x + 2.0 or x + box.x > zone.end.x - 2.0 or y + box.y > zone.end.y - 8.0:
				continue
			if solid.any(func(o: Rect2) -> bool: return o.grow(4.0).intersects(r)):
				continue
			var far := absf(x + box.x * 0.5 - zone.get_center().x) + 1.6 * absf(y - TOP)
			if far < cost:
				cost = far
				best = r.position
	return best
