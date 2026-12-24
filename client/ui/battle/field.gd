extends Control

signal pointed(order: String, spot: Vector2)
signal chosen(ids: Array)
signal hovered(id: int, at: Vector2)

const Symbols := preload("res://ui/battle/symbols.gd")
const GROUND := preload("res://ui/battle/ground.gdshader")
const LANES := 33
const MARGIN := 1.8
const WATER := 4
const WORKS := 6
const SUPPORT := ["artillery", "air_defense", "logistics"]

var scene := {}
var mine := -1
var forward := true
var north := 0.0
var wide := 40.0
var deep := 56.0
var zoom := 14.0
var focus := Vector2(28, 20)
var units := {}
var selected: Array = []
var order := ""
var live := true
var _ground := ColorRect.new()
var _paint := ShaderMaterial.new()
var _hover := -1
var _mouse := Vector2.INF
var _press := Vector2.INF
var _button := 0
var _dragging := false
var _clock := 1.0
var _length := 0.6
var _smooth := true
var _boom := 1.0
var _blasts: Array = []
var _shells: Array = []
var _planes: Array = []
var _tracks: Array = []
var _marks: Array = []
var _lanes: Array = []
var _line_a := PackedFloat32Array()
var _line_b := PackedFloat32Array()
var _river := PackedVector2Array()
var _fords: Array = []
var _works: Array = []
var _dug: Array = []
var _night := 0.0
var _night_goal := 0.0
var _fitted := true
var _spread_for := 0.0
var _spread_wait := 0.0

func _ready() -> void:
	clip_contents = true
	mouse_default_cursor_shape = Control.CURSOR_ARROW
	_paint.shader = GROUND
	_ground.material = _paint
	_ground.show_behind_parent = true
	_ground.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_ground.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(_ground)
	for c in [["paper", Look.PAPER.lerp(Look.SHEET, 0.45)], ["ink", Look.INK], ["desk", Look.DESK_DEEP]]:
		_paint.set_shader_parameter(c[0], c[1])
	mouse_exited.connect(func() -> void:
		_mouse = Vector2.INF
		_aim(-1))
	resized.connect(func() -> void:
		if _fitted:
			fit()
		else:
			_camera())

func open(x: Dictionary, side: int, onward: bool, compass: float) -> void:
	mine = side
	forward = onward
	north = compass
	var f: Dictionary = x.field
	wide = f.width
	deep = f.depth
	_terrain(f)
	_paint.set_shader_parameter("field", Vector2(deep, wide))
	_paint.set_shader_parameter("turned", 0.0 if forward else 1.0)
	_paint.set_shader_parameter("snow", f.snow)
	_paint.set_shader_parameter("mud", f.mud)
	_night_goal = 1.0 if f.night else 0.0
	_night = _night_goal
	_paint.set_shader_parameter("night", _night)
	fit()
	feed(x, 0.0, true)

func fit() -> void:
	_fitted = true
	zoom = maxf(minf(size.x / (deep + MARGIN * 2.0 + 0.6), size.y / (wide + MARGIN * 2.0 + 0.6)), 2.0)
	focus = Vector2(deep, wide) * 0.5
	_camera()
	_settle(0.0)

func _camera() -> void:
	_dug.clear()
	_paint.set_shader_parameter("area", size)
	_paint.set_shader_parameter("zoom", zoom)
	_paint.set_shader_parameter("focus", focus)
	queue_redraw()

func _terrain(f: Dictionary) -> void:
	var cols := int(f.cols)
	var rows := int(f.rows)
	var cells: Array = f.cells
	_river.clear()
	_fords.clear()
	_lanes.clear()
	for l: Array in f.get("roads", []):
		var lane := PackedVector2Array()
		for v: Array in l:
			lane.append(Vector2(v[0], v[1]))
		if lane.size() > 1:
			_lanes.append(_round(_round(lane)))
	_works.clear()
	_paint.set_shader_parameter("blank", 1.0 if cells.is_empty() else 0.0)
	if cells.is_empty():
		return
	var cover := PackedByteArray()
	var rough := PackedByteArray()
	cover.resize(cols * rows * 4)
	rough.resize(cols * rows)
	for i in cells.size():
		var k := int(cells[i])
		cover[i * 4] = 255 if k == 1 else 0
		cover[i * 4 + 1] = 255 if k == 2 else 0
		cover[i * 4 + 2] = 255 if k == 3 else 0
		cover[i * 4 + 3] = 255
		rough[i] = 255 if k == 5 else 0
	_paint.set_shader_parameter("cover", _soft(cols, rows, Image.FORMAT_RGBA8, cover))
	_paint.set_shader_parameter("rough", _soft(cols, rows, Image.FORMAT_R8, rough))
	var cw := wide / cols
	var ch := deep / rows
	var seen := {}
	for c in cols:
		for r in rows:
			if int(cells[r * cols + c]) == WATER:
				seen[c] = (r + 0.5) * ch
	if seen.size() > 1:
		var bed := PackedVector2Array()
		var known := seen.keys()
		for c in cols:
			var y := 0.0
			if seen.has(c):
				y = seen[c]
			else:
				var before: int = known[0]
				var after: int = known[-1]
				for k: int in known:
					if k < c:
						before = k
					elif k > c:
						after = k
						break
				y = lerpf(seen[before], seen[after], clampf(float(c - before) / maxf(after - before, 1), 0.0, 1.0))
				_fords.append(Vector2((c + 0.5) * cw, y))
			bed.append(Vector2((c + 0.5) * cw, y))
		bed.insert(0, Vector2(0, bed[0].y))
		bed.append(Vector2(wide, bed[-1].y))
		_river = _round(_round(bed))
	for r in rows:
		var from := -1
		for c in cols + 1:
			var on := c < cols and int(cells[r * cols + c]) == WORKS
			if on and from < 0:
				from = c
			elif not on and from >= 0:
				_works.append([from * cw + 0.15, c * cw - 0.15, (r + 0.5) * ch])
				from = -1

func _round(p: PackedVector2Array) -> PackedVector2Array:
	var out := PackedVector2Array([p[0]])
	for i in p.size() - 1:
		out.append(p[i].lerp(p[i + 1], 0.25))
		out.append(p[i].lerp(p[i + 1], 0.75))
	out.append(p[-1])
	return out

func _soft(cols: int, rows: int, format: Image.Format, bytes: PackedByteArray) -> ImageTexture:
	var step := bytes.size() / (cols * rows)
	var soft := bytes.duplicate()
	for r in rows:
		for c in cols:
			for k in step:
				var sum := 0
				for dy in [-1, 0, 1]:
					for dx in [-1, 0, 1]:
						sum += bytes[(clampi(r + dy, 0, rows - 1) * cols + clampi(c + dx, 0, cols - 1)) * step + k] * (2 - absi(dx)) * (2 - absi(dy))
				soft[(r * cols + c) * step + k] = mini(int(bytes[(r * cols + c) * step + k] * 0.42 + sum / 16.0 * 0.6), 255)
	var im := Image.create_from_data(cols, rows, false, format, soft)
	im.resize(cols * 8, rows * 8, Image.INTERPOLATE_CUBIC)
	return ImageTexture.create_from_image(im)

func tone(side: int) -> Color:
	if mine >= 0:
		return Look.BLUE if side == mine else Look.RED
	return Look.RED if side == int(scene.get("attacker", 0)) else Look.BLUE

func uv(p: Vector2) -> Vector2:
	return Vector2(p.y, p.x) if forward else Vector2(deep - p.y, wide - p.x)

func screen(p: Vector2) -> Vector2:
	return (uv(p) - focus) * zoom + size * 0.5

func spot(at: Vector2) -> Vector2:
	var q := (at - size * 0.5) / zoom + focus
	return Vector2(q.y, q.x) if forward else Vector2(wide - q.y, deep - q.x)

func feed(x: Dictionary, seconds: float, smooth := true) -> void:
	var since := int(scene.hour) if scene.has("hour") and int(scene.get("id", -1)) == int(x.id) else int(x.hour)
	scene = x
	_smooth = smooth
	var hour := int(x.hour)
	var here := {}
	_blasts.clear()
	_shells.clear()
	_planes.clear()
	_tracks.clear()
	_marks.clear()
	for d: Dictionary in x.units:
		var id := int(d.id)
		here[id] = true
		var own: bool = d.has("task")
		var to := Vector2(d.x, d.y)
		if units.has(id):
			var u: Dictionary = units[id]
			if not own and u.goal > 0.0:
				to = u.truth.lerp(to, 0.25 + 0.6 * float(d.seen))
			u.merge({"d": d, "truth": to, "seen": hour, "goal": 1.0}, true)
		else:
			units[id] = {"d": d, "truth": to, "p": uv(to), "a": uv(to), "b": uv(to), "seen": hour, "alpha": 0.0 if seconds > 0.0 else 1.0, "from": 0.0 if seconds > 0.0 else 1.0, "goal": 1.0, "ghost": false}
		units[id].ghost = false
	for id: int in units.keys():
		if here.has(id):
			continue
		var u: Dictionary = units[id]
		u.ghost = true
		u.goal = 0.55 if hour - int(u.seen) <= 24 and u.d.fate == "fighting" else 0.0
		if u.goal == 0.0 and u.alpha <= 0.0:
			units.erase(id)
	if seconds > 0.0:
		_fire(since)
	_night_goal = 1.0 if x.field.night else 0.0
	var fresh := _contact()
	_line_a = _line_now() if _line_b.size() == LANES else fresh
	_line_b = fresh
	_boom = 0.0 if seconds > 0.0 else 1.0
	_settle(seconds)

func _fire(since: int) -> void:
	var list: Array = scene.get("events", []).filter(func(e: Dictionary) -> bool: return int(e.hour) >= since)
	var span := maxf(float(scene.hour) - since, 4.0)
	var rng := RandomNumberGenerator.new()
	rng.seed = int(scene.hour) * 7919 + int(scene.id)
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return _weight(a) > _weight(b))
	for e: Dictionary in list:
		var goal := Vector2(e.goal[0], e.goal[1])
		var side := int(e.side)
		var when := clampf((float(e.hour) - since) / span * 0.6 + rng.randf_range(0.0, 0.16), 0.0, 0.6)
		var at := goal
		if e.from != null and units.has(int(e.from)):
			at = units[int(e.from)].truth
		elif e.at != null:
			at = Vector2(e.at[0], e.at[1])
		match str(e.kind):
			"fire":
				if _tracks.size() < 60 and at != goal:
					_tracks.append([at, goal, when, side])
					_blasts.append([goal + Vector2(rng.randf_range(-0.5, 0.5), rng.randf_range(-0.5, 0.5)), when + 0.1, 0.4])
			"shell":
				if _shells.size() < 40:
					var hit := goal + Vector2(rng.randf_range(-0.6, 0.6), rng.randf_range(-0.6, 0.6)) * float(e.area)
					if e.at != null or e.from != null:
						_shells.append([at, hit, when, side])
					_blasts.append([hit, minf(when + 0.3, 0.62), rng.randf_range(0.6, 1.0)])
			"air":
				if _planes.size() < 4:
					_planes.append([goal, side])
					for i in 3:
						_blasts.append([goal + Vector2(rng.randf_range(-1, 1), rng.randf_range(-0.8, 0.8)) * float(e.area), rng.randf_range(0.42, 0.6), 1.3])
			"breach":
				_marks.append([at, "breach", goal, side])
			"broken", "destroyed", "retreat":
				_marks.append([at, str(e.kind), goal, side])

func _weight(e: Dictionary) -> float:
	return {"air": 9000.0, "breach": 9000.0, "broken": 8000.0, "destroyed": 8000.0, "retreat": 8000.0}.get(e.kind, float(e.n) if e.n != null else 1.0)

func _middle() -> float:
	var sum := 0.0
	for y in _line_b:
		sum += y
	return sum / maxf(_line_b.size(), 1)

func _contact() -> PackedFloat32Array:
	var out := PackedFloat32Array()
	var a := int(scene.attacker)
	var start := float(scene.field.start)
	for i in LANES:
		var x := wide * i / (LANES - 1)
		var head := -INF
		var wall := INF
		for u: Dictionary in units.values():
			if u.d.fate != "fighting" or u.d.arm in SUPPORT or u.d.get("task") == "reserve":
				continue
			var away := absf(u.truth.x - x) * 0.55
			if int(u.d.side) == a:
				head = maxf(head, u.truth.y - away)
			else:
				wall = minf(wall, u.truth.y + away)
		if head == -INF and wall == INF:
			out.append(start)
		elif head == -INF:
			out.append(maxf(wall - 3.0, 0.5))
		elif wall == INF:
			out.append(minf(maxf(head + 2.0, start), deep - 1.0))
		else:
			out.append(clampf((head + wall) * 0.5, 0.5, deep - 1.0))
	var smooth := out.duplicate()
	for i in range(1, LANES - 1):
		smooth[i] = (out[i - 1] + out[i] * 2.0 + out[i + 1]) * 0.25
	return smooth

func _line_now() -> PackedFloat32Array:
	var t := _ease(_clock)
	var out := PackedFloat32Array()
	for i in LANES:
		out.append(lerpf(_line_a[i], _line_b[i], t))
	return out

func _ease(t: float) -> float:
	return t * t * (3.0 - 2.0 * t) if _smooth else t

func badge() -> float:
	return clampf(zoom * 1.85, 22.0, 54.0)

func _settle(seconds: float) -> void:
	_spread_for = zoom
	var list: Array = units.values().filter(func(u: Dictionary) -> bool: return u.goal > 0.0 and u.d.fate == "fighting")
	for u: Dictionary in units.values():
		u.a = u.p
		u.from = u.alpha
		u.b = uv(u.truth)
	list.sort_custom(func(p: Dictionary, q: Dictionary) -> bool: return p.b.y < q.b.y)
	var w := badge()
	var need := Vector2(w + 4.0, w * 0.66 + 11.0) / zoom
	for pass_i in 9:
		var calm := true
		for i in list.size():
			var p: Dictionary = list[i]
			for j in range(i + 1, list.size()):
				var q: Dictionary = list[j]
				var d: Vector2 = q.b - p.b
				if d.y > need.y * 2.0:
					break
				var over := need - d.abs()
				if over.x <= 0.0 or over.y <= 0.0:
					continue
				calm = false
				var push := Vector2(over.x * 0.27 * (1.0 if d.x >= 0.0 else -1.0), 0) if over.x < over.y else Vector2(0, over.y * 0.27 * (1.0 if d.y >= 0.0 else -1.0))
				p.b -= push
				q.b += push
		if calm:
			break
	for u: Dictionary in list:
		var home := uv(u.truth)
		u.b = (home + (u.b - home).limit_length(need.x * 1.7)).clamp(Vector2(0.4, 0.4), Vector2(deep - 0.4, wide - 0.4))
	_clock = 0.0
	_length = seconds
	if seconds <= 0.0:
		_clock = 1.0
		_move(1.0)
	queue_redraw()

func _move(t: float) -> void:
	for u: Dictionary in units.values():
		u.p = u.a.lerp(u.b, t)
		u.alpha = lerpf(u.from, u.goal, t)

func _process(dt: float) -> void:
	var stir := false
	if _clock < 1.0:
		_clock = minf(_clock + dt / maxf(_length, 0.01), 1.0)
		_move(_ease(_clock))
		stir = true
	if _boom < 1.0:
		_boom = minf(_boom + dt / maxf(_length * 1.15, 0.45), 1.0)
		stir = true
	if _night != _night_goal:
		_night = move_toward(_night, _night_goal, dt * 1.6)
		_paint.set_shader_parameter("night", _night)
	if _spread_wait > 0.0:
		_spread_wait -= dt
		if _spread_wait <= 0.0 and _clock >= 1.0:
			_settle(0.18)
	if live and is_visible_in_tree():
		_keys(dt)
	if stir:
		queue_redraw()

func _keys(dt: float) -> void:
	var v := Vector2.ZERO
	for k: Array in [[KEY_A, KEY_LEFT, Vector2.LEFT], [KEY_D, KEY_RIGHT, Vector2.RIGHT], [KEY_W, KEY_UP, Vector2.UP], [KEY_S, KEY_DOWN, Vector2.DOWN]]:
		if Input.is_physical_key_pressed(k[0]) or Input.is_key_pressed(k[1]):
			v += k[2]
	if v != Vector2.ZERO:
		_pan(v * 700.0 * dt / zoom)

func _pan(by: Vector2) -> void:
	_fitted = false
	focus = (focus + by).clamp(Vector2.ZERO, Vector2(deep, wide))
	_camera()

func magnify(factor: float, at := Vector2.INF) -> void:
	var pin := at if at != Vector2.INF else size * 0.5
	var held := (pin - size * 0.5) / zoom + focus
	_fitted = false
	zoom = clampf(zoom * factor, 8.0, 64.0)
	focus = (held - (pin - size * 0.5) / zoom).clamp(Vector2.ZERO, Vector2(deep, wide))
	if absf(zoom / _spread_for - 1.0) > 0.04:
		_spread_wait = 0.12
	_camera()

func arm_order(kind: String) -> void:
	order = kind
	mouse_default_cursor_shape = Control.CURSOR_CROSS if kind != "" else Control.CURSOR_ARROW
	queue_redraw()

func select(ids: Array) -> void:
	selected = ids
	chosen.emit(ids)
	queue_redraw()

func _aim(id: int) -> void:
	if id != _hover:
		_hover = id
		queue_redraw()
	hovered.emit(id, _mouse)

func at_mark(at: Vector2) -> int:
	var w := badge()
	var half := Vector2(w * 0.5 + 2.0, w * 0.33 + 5.0)
	var best := -1
	var near := INF
	for id: int in units:
		var u: Dictionary = units[id]
		if u.alpha < 0.3 or u.d.fate != "fighting":
			continue
		var d: Vector2 = ((u.p - focus) * zoom + size * 0.5 - at).abs()
		if d.x < half.x and d.y < half.y and d.length() < near:
			near = d.length()
			best = id
	return best

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		_mouse = e.position
		if _button in [MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE]:
			_pan(-e.relative / zoom)
			return
		if _button == MOUSE_BUTTON_LEFT and order == "" and e.position.distance_to(_press) > 6.0:
			_dragging = true
		if order != "" or _dragging:
			queue_redraw()
		_aim(-1 if _dragging or order != "" else at_mark(e.position))
	elif e is InputEventMouseButton:
		match e.button_index:
			MOUSE_BUTTON_WHEEL_UP:
				if e.pressed:
					magnify(1.14, e.position)
			MOUSE_BUTTON_WHEEL_DOWN:
				if e.pressed:
					magnify(0.88, e.position)
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE:
				if e.pressed:
					_button = e.button_index
					_press = e.position
				elif _button == e.button_index:
					_button = 0
					if e.button_index == MOUSE_BUTTON_LEFT:
						_release(e.position, e.shift_pressed)
					elif e.button_index == MOUSE_BUTTON_RIGHT and order != "" and e.position.distance_to(_press) < 6.0:
						pointed.emit("", Vector2.ZERO)
		accept_event()
	elif e is InputEventMagnifyGesture:
		magnify(e.factor, e.position)
	elif e is InputEventPanGesture:
		_pan(e.delta * 12.0 / zoom)

func _release(at: Vector2, more: bool) -> void:
	if order != "":
		var p := spot(at)
		if Rect2(-1.5, -1.5, wide + 3.0, deep + 3.0).has_point(p):
			pointed.emit(order, p.clamp(Vector2(0.5, 2.0), Vector2(wide - 0.5, deep - 2.0)))
		return
	var ids: Array = selected.duplicate() if more else []
	if _dragging:
		_dragging = false
		var r := Rect2(_press, Vector2.ZERO).expand(at)
		var found := {}
		for id: int in units:
			var u: Dictionary = units[id]
			if u.alpha > 0.3 and u.d.fate == "fighting" and r.has_point((u.p - focus) * zoom + size * 0.5):
				found[id] = int(u.d.side)
		var own := found.keys().filter(func(id: int) -> bool: return mine < 0 or found[id] == mine)
		for id: int in (own if not own.is_empty() else found.keys()):
			if not id in ids:
				ids.append(id)
	else:
		var id := at_mark(at)
		if id >= 0:
			if id in ids:
				ids.erase(id)
			else:
				ids.append(id)
	select(ids)

func _draw() -> void:
	if scene.is_empty():
		return
	var line := _line_now() if _line_b.size() == LANES else PackedFloat32Array()
	if not line.is_empty():
		_land(line)
	_roads()
	_water()
	_trenches()
	_goals()
	for k in 2:
		if scene.plans[k] != null:
			_plan(k, line)
	if not line.is_empty():
		_front(line)
	_names()
	_reach()
	for id: int in units:
		if units[id].d.fate in ["broken", "destroyed"]:
			_wreck(units[id])
	for own in [false, true]:
		for id: int in units:
			var u: Dictionary = units[id]
			if u.d.fate == "fighting" and u.alpha > 0.02 and (int(u.d.side) == mine) == own:
				_unit(id, u)
	_effects()
	if order != "" and _mouse != Vector2.INF:
		_ghost()
	if _dragging:
		var r := Rect2(_press, Vector2.ZERO).expand(_mouse)
		draw_rect(r, Color(Look.BRASS, 0.14))
		draw_rect(r, Look.BRASS, false, 1.4)
	_ruler()

func _land(line: PackedFloat32Array) -> void:
	var a := int(scene.attacker)
	for back in [0.0, deep]:
		var p := PackedVector2Array()
		for i in LANES:
			p.append(screen(Vector2(wide * i / (LANES - 1), line[i])))
		p.append(screen(Vector2(wide, back)))
		p.append(screen(Vector2(0, back)))
		draw_colored_polygon(p, Color(tone(a if back == 0.0 else 1 - a), 0.06))

func _front(line: PackedFloat32Array) -> void:
	var a := int(scene.attacker)
	var step := 1.0 if forward else -1.0
	var p := PackedVector2Array()
	for i in LANES:
		p.append(screen(Vector2(wide * i / (LANES - 1), line[i])))
	draw_polyline(p, Color(Look.PAPER, 0.7), 8.0, true)
	for k: Array in [[a, -step], [1 - a, step]]:
		var q := p.duplicate()
		for i in LANES:
			q[i].x += 1.8 * k[1]
		draw_polyline(q, tone(k[0]), 2.6, true)

func _roads() -> void:
	var w := clampf(zoom * 0.16, 1.6, 5.0)
	for l: PackedVector2Array in _lanes:
		var p := PackedVector2Array()
		for v in l:
			p.append(screen(v))
		draw_polyline(p, Color("6d5a45", 0.75), w + 1.6, true)
		draw_polyline(p, Color("e9ddc0", 0.9), w, true)

func _water() -> void:
	if _river.is_empty():
		return
	var p := PackedVector2Array()
	for v in _river:
		p.append(screen(v))
	var w := clampf(zoom * 0.42, 4.0, 18.0)
	draw_polyline(p, Color("41606b"), w + 2.0, true)
	draw_polyline(p, Color("8fb0b6"), w, true)
	var d := uv(Vector2(0, 1)) - uv(Vector2.ZERO)
	for v: Vector2 in _fords:
		var c := screen(v)
		var n := Vector2(-d.y, d.x)
		draw_line(c - d * w * 0.9, c + d * w * 0.9, Color("6b4a35"), w * 0.75)
		draw_line(c - d * w * 0.9, c + d * w * 0.9, Color("dccdaa"), w * 0.75 - 2.4)
		for s in [-1.0, 1.0]:
			draw_line(c + n * s * w * 0.42 - d * w, c + n * s * w * 0.42 + d * w, Color("4c3427"), 1.3, true)

func _trenches() -> void:
	if _dug.is_empty() and not _works.is_empty():
		var d := uv(Vector2(0, 1)) - uv(Vector2.ZERO)
		var h := clampf(zoom * 0.28, 3.0, 11.0)
		for t: Array in _works:
			var a := screen(Vector2(t[0], t[2]))
			var b := screen(Vector2(t[1], t[2]))
			var n := maxi(int((t[1] - t[0]) / 0.55), 2)
			var p := PackedVector2Array()
			for i in n:
				var lift := -d * (h if i % 2 == 0 else 0.0)
				p.append(a.lerp(b, float(i) / n) + lift)
				p.append(a.lerp(b, float(i + 1) / n) + lift)
			_dug.append(p)
	for p: PackedVector2Array in _dug:
		draw_polyline(p, Color(Look.PAPER, 0.55), 3.6)
		draw_polyline(p, Color("3d3227"), 1.7)

func _goals() -> void:
	var f: Dictionary = scene.field
	var marks := [[float(f.start), "ui.battle.start_line"]]
	if f.has("gain"):
		marks.append([float(f.start) + float(f.gain), "ui.battle.gain_line"])
		marks.append([float(f.breakthrough), "ui.battle.break_line"])
	for m: Array in marks:
		var a := screen(Vector2(0, m[0]))
		var b := screen(Vector2(wide, m[0]))
		var top := a if a.y < b.y else b
		draw_dashed_line(a, b, Color(Look.INK, 0.5), 1.4, 7.0)
		if zoom > 10.0:
			_vertical(Kit.t(m[1]), top + Vector2(-5, 8), 13, Color(Look.INK, 0.75), false)

func _vertical(s: String, at: Vector2, fs: int, color: Color, centred: bool, font: Font = Look.serif_italic) -> void:
	var w := font.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs).x
	draw_set_transform(at, -PI * 0.5)
	draw_string(font, Vector2(-w * 0.5 if centred else -w, 0), s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, color)
	draw_set_transform(Vector2.ZERO)

func _names() -> void:
	var a := int(scene.attacker)
	for k in 2:
		var at := screen(Vector2(wide * 0.5, -0.95 if k == a else deep + 0.95))
		var fs := int(clampf(zoom * 1.15, 14.0, 30.0))
		_vertical(Game.country_name(int(scene.lead[k])).to_upper(), at + Vector2(fs * 0.3, 0), fs, tone(k), true, Look.caps_bold)

func _plan(k: int, line: PackedFloat32Array) -> void:
	var p: Dictionary = scene.plans[k]
	var c := tone(k)
	var a := int(scene.attacker)
	var up := 1.0 if k == a else -1.0
	if p.intent == "assault":
		_axis(p.axis, p.breadth, _at_line(line, p.axis), up, c)
	elif p.intent == "defend":
		_hold(p.line, up, c, 1.0)
	else:
		for i in 3:
			var x := wide * (0.25 + 0.25 * i)
			var y := _at_line(line, x)
			Symbols.arrow(self, screen(Vector2(x, y - up * 4.0)), screen(Vector2(x, y - up * 11.0)), 16.0, Color(Look.PAPER, 0.75), c)
	if p.fire != null:
		_target(Vector2(p.fire[0], p.fire[1]), c, false, 0.85)
	if p.air and float(scene.air[k]) > 0.015:
		_target(Vector2(p.fire[0], p.fire[1]) if p.fire != null else Vector2(wide * 0.5, _middle()), c, true, 0.55)
	_road(k)

func _at_line(line: PackedFloat32Array, x: float) -> float:
	if line.is_empty():
		return float(scene.field.start)
	return line[clampi(int(x / wide * (LANES - 1) + 0.5), 0, LANES - 1)]

func _axis(x: float, breadth: float, y: float, up: float, c: Color, strong := 0.3) -> void:
	var from := Vector2(x, clampf(y - up * 8.0, 0.8, deep - 0.8))
	var to := Vector2(x, clampf(y + up * 8.5, 1.0, deep - 1.0))
	Symbols.arrow(self, screen(from), screen(to), clampf(breadth * zoom * 0.17, 20.0, 90.0), Color(c, strong), Color(c.darkened(0.2), 0.9))

func _hold(y: float, up: float, c: Color, alpha: float) -> void:
	var a := screen(Vector2(0.4, y))
	var b := screen(Vector2(wide - 0.4, y))
	draw_line(a, b, Color(Look.PAPER, 0.6 * alpha), 6.0)
	draw_line(a, b, Color(c, 0.9 * alpha), 3.0)
	var d := (uv(Vector2(0, 1)) - uv(Vector2.ZERO)) * up
	var n := maxi(int(a.distance_to(b) / 26.0), 2)
	for i in n:
		draw_arc(a.lerp(b, (i + 0.5) / n), 5.0, d.angle() - PI * 0.5, d.angle() + PI * 0.5, 8, Color(c, 0.9 * alpha), 2.2, true)

func _target(at: Vector2, c: Color, air: bool, alpha: float) -> void:
	var p := screen(at)
	if air:
		draw_arc(p, 9.0 * zoom, 0, TAU, 72, Color(c, alpha), 1.6, true)
		_plane(p + Vector2(0, -9.0 * zoom), Vector2.RIGHT, 9.0, Color(c, minf(alpha + 0.3, 1.0)))
		return
	var r := 2.6 * zoom
	draw_circle(p, r, Color(c, 0.1), true, -1.0, true)
	for i in 14:
		draw_arc(p, r, TAU * i / 14.0, TAU * (i + 0.6) / 14.0, 4, Color(c, alpha), 2.0, true)
	for i in 4:
		var d := Vector2.from_angle(PI * 0.5 * i)
		draw_line(p + d * r * 0.72, p + d * (r + 7.0), Color(c, alpha), 2.0, true)

func _road(k: int) -> void:
	var state: Variant = scene.supply[k]
	if state == null:
		return
	var a := int(scene.attacker)
	var low := wide
	var high := 0.0
	var row := 0.0
	var ends: Array = []
	for u: Dictionary in units.values():
		if int(u.d.side) == k and u.d.fate == "fighting" and u.d.arm in SUPPORT and u.goal > 0.0:
			ends.append(u.truth)
			row += u.truth.y
	var back := 0.0 if k == a else deep
	var up := 1.0 if k == a else -1.0
	row = row / ends.size() - up * 0.9 if not ends.is_empty() else back + up * 6.0
	if absf(row - back) < 0.7:
		row = back + up * 0.7
	var enter := wide * (0.2 if forward == (k == a) else 0.8)
	for e: Vector2 in ends:
		low = minf(low, e.x)
		high = maxf(high, e.x)
	low = minf(low, enter)
	high = maxf(high, enter)
	var good := clampf(state, 0.0, 1.0)
	var mark := Look.GREEN if good > 0.7 else (Look.AMBER if good > 0.4 else Look.RED)
	var gate := screen(Vector2(enter, back - up * 1.2))
	var ways := [[gate, screen(Vector2(enter, row))], [screen(Vector2(low, row)), screen(Vector2(high, row))]]
	for e: Vector2 in ends:
		ways.append([screen(Vector2(e.x, row)), screen(e)])
	for w: Array in ways:
		draw_line(w[0], w[1], Color(Look.PAPER, 0.7), 5.0)
	for w: Array in ways:
		draw_dashed_line(w[0], w[1], Color(mark, 0.95), 2.4, 9.0 if good > 0.7 else 5.0)
	var tag := Kit.t("ui.battle.supply_tag", {"n": I18n.percent(good, 0)})
	var fs := 14
	var width := Look.ui_bold.get_string_size(tag, HORIZONTAL_ALIGNMENT_LEFT, -1, fs).x
	var out := (uv(Vector2(0, 1)) - uv(Vector2.ZERO)).x * -up
	var at := gate + Vector2(out * (width * 0.5 + 6.0) - width * 0.5, 5.0)
	at.x = clampf(at.x, 8.0, size.x - width - 8.0)
	draw_rect(Rect2(at.x - 5.0, at.y - 14.0, width + 10.0, 19.0), Color(Look.PAPER, 0.95))
	draw_rect(Rect2(at.x - 5.0, at.y - 14.0, width + 10.0, 19.0), mark, false, 1.2)
	draw_string(Look.ui_bold, at, tag, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, mark)

func _reach() -> void:
	var show: Array = selected.duplicate()
	if _hover >= 0 and not _hover in show:
		show.append(_hover)
	if order == "artillery":
		for id: int in units:
			if int(units[id].d.side) == mine and units[id].d.arm == "artillery" and not id in show:
				show.append(id)
	for id: int in show:
		if not units.has(id):
			continue
		var u: Dictionary = units[id]
		if u.d.fate != "fighting":
			continue
		var c := tone(int(u.d.side))
		var p: Vector2 = (u.p - focus) * zoom + size * 0.5
		var r: float = float(u.d.range) * zoom
		if u.d.arm != "artillery" and show.size() < 4:
			draw_circle(p, r, Color(c, 0.05), true, -1.0, true)
		if show.size() < 4 or u.d.arm == "artillery":
			draw_arc(p, r, 0, TAU, 80, Color(c, 0.55), 1.4, true)
		if show.size() < 4 and u.d.has("goal") and u.d.goal != null:
			var to := screen(Vector2(u.d.goal[0], u.d.goal[1]))
			if to.distance_to(p) > badge():
				draw_dashed_line(p, to, Color(c, 0.8), 1.8, 6.0)
				draw_circle(to, 3.5, c, true, -1.0, true)

func _wreck(u: Dictionary) -> void:
	var p: Vector2 = (u.p - focus) * zoom + size * 0.5
	var r := badge() * 0.17
	var c := Color(tone(int(u.d.side)).darkened(0.25), 0.55 * u.alpha)
	draw_line(p - Vector2(r, r), p + Vector2(r, r), c, 2.4, true)
	draw_line(p + Vector2(-r, r), p + Vector2(r, -r), c, 2.4, true)

func _unit(id: int, u: Dictionary) -> void:
	var p: Vector2 = (u.p - focus) * zoom + size * 0.5
	var w := badge()
	if p.x < -w or p.y < -w or p.x > size.x + w or p.y > size.y + w:
		return
	var h := w * 0.66
	var side := int(u.d.side)
	var c := tone(side)
	var own: bool = u.d.has("task")
	var vague: bool = u.ghost or not own and float(u.d.seen) < 0.45
	var alpha: float = u.alpha
	var home := screen(u.truth)
	if _clock >= 1.0 and home.distance_to(p) > w * 0.9:
		draw_line(home, p, Color(c, 0.35 * alpha), 1.0, true)
		draw_circle(home, 1.8, Color(c, 0.5 * alpha), true, -1.0, true)
	if id in selected or id == _hover:
		var r := Rect2(p - Vector2(w, h) * 0.5, Vector2(w, h)).grow(3.5)
		draw_rect(r, Color(Look.BRASS, 0.95 if id in selected else 0.6), false, 2.6)
	Symbols.frame(self, p, w, c, "" if vague else u.d.arm, alpha, vague)
	if vague:
		var fs := int(h * 0.95)
		draw_string(Look.ui_bold, Vector2(p.x - w * 0.5, p.y + fs * 0.34), "?", HORIZONTAL_ALIGNMENT_CENTER, w, fs, Color(c.darkened(0.3), alpha))
		return
	Symbols.bar(self, Rect2(p.x - w * 0.5, p.y + h * 0.5 + 1.5, w, 4.0), u.d.strength, c.lightened(0.25), alpha)
	if own:
		Symbols.bar(self, Rect2(p.x - w * 0.5, p.y + h * 0.5 + 5.5, w, 3.4), u.d.org, Look.BRASS, alpha)
		_task(p, w, h, u, c, alpha)

func _task(p: Vector2, w: float, h: float, u: Dictionary, c: Color, alpha: float) -> void:
	var a := int(scene.attacker)
	var up := (uv(Vector2(0, 1)) - uv(Vector2.ZERO)) * (1.0 if int(u.d.side) == a else -1.0)
	var edge := p + up * (w * 0.5 + 1.0)
	var ink := Color(c.darkened(0.3), alpha)
	match str(u.d.task):
		"advance":
			draw_colored_polygon(PackedVector2Array([edge + up * 6.5, edge + Vector2(0, -4.6), edge + Vector2(0, 4.6)]), ink)
		"hold":
			draw_line(edge + up * 1.6 + Vector2(0, -h * 0.5), edge + up * 1.6 + Vector2(0, h * 0.5), ink, 1.4 + 2.6 * float(u.d.dug))
		"fallback":
			var tail := p - up * (w * 0.5 + 1.0)
			draw_colored_polygon(PackedVector2Array([tail - up * 6.5, tail + Vector2(0, -4.6), tail + Vector2(0, 4.6)]), Color(Look.AMBER, alpha))
		"reserve":
			draw_circle(p + Vector2(w * 0.5, -h * 0.5), 6.0, Color(Look.BRASS, alpha), true, -1.0, true)
			draw_string(Look.ui_bold, p + Vector2(w * 0.5 - 6.0, -h * 0.5 + 3.8), Kit.t("ui.battle.reserve_letter"), HORIZONTAL_ALIGNMENT_CENTER, 12, 11, Color(Look.INK, alpha))

func _effects() -> void:
	if _boom >= 1.0:
		return
	for s: Array in _tracks:
		var t: float = (_boom - s[2]) / 0.22
		if t < 0.0 or t > 1.0:
			continue
		var a := screen(s[0])
		var b := screen(s[1])
		draw_line(a.lerp(b, clampf(t - 0.35, 0.0, 1.0)), a.lerp(b, t), Color(tone(s[3]).lightened(0.25), 0.85), 1.8, true)
	for m: Array in _marks:
		var c := screen(m[0])
		var fade := sin(_boom * PI)
		if m[1] == "breach":
			Symbols.arrow(self, c, screen(m[2]), 20.0, Color(tone(m[3]), 0.45 * fade), Color(tone(m[3]).darkened(0.3), fade))
		else:
			draw_arc(c, 10.0 + 16.0 * _boom, 0.0, TAU, 28, Color(tone(m[3]).darkened(0.2), 1.0 - _boom), 2.2, true)
	for s: Array in _shells:
		var t: float = (_boom - s[2]) / 0.4
		if t < 0.0 or t > 1.0:
			continue
		var a := screen(s[0])
		var b := screen(s[1])
		var lift := minf(a.distance_to(b) * 0.2, 60.0)
		if t < 0.22:
			draw_circle(a, 7.0 * (1.0 - t * 4.0) + 2.0, Color(1.0, 0.83, 0.45, 0.9), true, -1.0, true)
		var p := PackedVector2Array()
		for i in 6:
			var q := clampf(t - 0.16 + 0.16 * i / 5.0, 0.0, 1.0)
			p.append(a.lerp(b, q) - Vector2(0, sin(q * PI) * lift))
		draw_polyline(p, Color(tone(s[3]).darkened(0.35), 0.75), 2.0, true)
	for b: Array in _blasts:
		var t: float = (_boom - b[1]) / 0.4
		if t < 0.0 or t > 1.0:
			continue
		var at := screen(b[0])
		var r: float = b[2] * clampf(zoom * 0.7, 7.0, 20.0)
		draw_circle(at - Vector2(0, t * r * 0.7), r * (0.35 + 0.8 * t), Color(0.22, 0.2, 0.18, 0.42 * (1.0 - t)), true, -1.0, true)
		if t < 0.35:
			draw_circle(at, r * (0.55 - t), Color(1.0, 0.74, 0.34, 0.95 - t * 2.0), true, -1.0, true)
	for f: Array in _planes:
		var up := (uv(Vector2(0, 1)) - uv(Vector2.ZERO)) * (1.0 if int(f[1]) == int(scene.attacker) else -1.0)
		for i in 2:
			_plane(screen(f[0]) + up * (_boom - 0.5) * size.x * 0.9 + Vector2(-up.x * 26.0, 24.0) * i, up, 12.0, Color(tone(f[1]).darkened(0.3), 0.9 * sin(_boom * PI)))

func _plane(at: Vector2, d: Vector2, r: float, c: Color) -> void:
	var n := Vector2(-d.y, d.x)
	draw_colored_polygon(PackedVector2Array([at + d * r, at + d * r * 0.2 + n * r * 0.16, at - d * r * 0.25 + n * r * 0.95, at - d * r * 0.45 + n * r * 0.9, at - d * r * 0.35 + n * r * 0.16, at - d * r * 0.9 + n * r * 0.4, at - d * r * 0.9 - n * r * 0.4, at - d * r * 0.35 - n * r * 0.16, at - d * r * 0.45 - n * r * 0.9, at - d * r * 0.25 - n * r * 0.95, at + d * r * 0.2 - n * r * 0.16]), c)

func _ghost() -> void:
	var p := spot(_mouse)
	if not Rect2(-1.5, -1.5, wide + 3.0, deep + 3.0).has_point(p) or mine < 0:
		return
	var c := Look.BRASS.darkened(0.25)
	var up := 1.0 if mine == int(scene.attacker) else -1.0
	var line := _line_now()
	match order:
		"axis":
			_axis(clampf(p.x, 0.5, wide - 0.5), wide * (0.3 if scene.limited else 0.42), _at_line(line, p.x), up, c, 0.5)
		"line":
			_hold(clampf(p.y, 2.0, deep - 2.0), up, c, 1.0)
		"reserve":
			var y := _at_line(line, p.x)
			Symbols.arrow(self, screen(Vector2(p.x, y - up * 13.0)), screen(Vector2(p.x, y - up * 2.0)), 22.0, Color(c, 0.6), c.darkened(0.3))
		"artillery":
			_target(p, c, false, 1.0)
		"air":
			_target(p, c, true, 1.0)

func _ruler() -> void:
	var font := Look.condensed
	var pad := 0.95 * zoom
	var ink := Color(Look.INK, 0.8)
	for i in range(0, int(deep) + 1, 10):
		var at := screen(Vector2(0, i))
		for y in [(-focus.y) * zoom + size.y * 0.5 - pad, (wide - focus.y) * zoom + size.y * 0.5 + pad]:
			draw_string(font, Vector2(at.x - 20, y + 5), str(i), HORIZONTAL_ALIGNMENT_CENTER, 40, 13, ink)
	for i in range(0, int(wide) + 1, 10):
		var at := screen(Vector2(i, 0))
		if absf(i - wide * 0.5) < 5.5 and zoom < 24.0:
			continue
		for x in [(-focus.x) * zoom + size.x * 0.5 - pad, (deep - focus.x) * zoom + size.x * 0.5 + pad]:
			draw_string(font, Vector2(x - 20, at.y + 5), str(i), HORIZONTAL_ALIGNMENT_CENTER, 40, 13, ink)
	var km := 10.0 if zoom * 10.0 < 220.0 else 5.0 if zoom * 5.0 < 220.0 else 2.0
	var long := km * zoom
	var plate := Rect2(14, size.y - 48, long + 34, 34)
	draw_rect(plate, Color(Look.PAPER, 0.88))
	draw_rect(plate, Look.INK, false, 1.0)
	for i in 4:
		var r := Rect2(plate.position + Vector2(12 + long * i / 4.0, 20), Vector2(long / 4.0, 5))
		draw_rect(r, Look.INK if i % 2 == 0 else Look.PAPER)
		draw_rect(r, Look.INK, false, 1.0)
	draw_string(font, plate.position + Vector2(8, 15), "0", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.INK)
	draw_string(font, plate.position + Vector2(long - 30, 15), "%d km" % int(km), HORIZONTAL_ALIGNMENT_RIGHT, 56, 13, Look.INK)
	var c := Vector2(size.x - 50, 66)
	draw_circle(c, 32, Color(Look.PAPER, 0.88), true, -1.0, true)
	draw_arc(c, 32, 0, TAU, 48, Look.INK, 1.2, true)
	draw_arc(c, 28, 0, TAU, 48, Color(Look.INK, 0.5), 0.8, true)
	for i in 8:
		var d := Vector2.UP.rotated(north + TAU * i / 8.0)
		var n := Vector2(-d.y, d.x)
		var r := 25.0 if i % 2 == 0 else 13.0
		draw_colored_polygon(PackedVector2Array([c, c + n * 4.5 + d * 4.5, c + d * r]), Look.RED if i == 0 else Look.INK)
		draw_colored_polygon(PackedVector2Array([c, c + d * r, c - n * 4.5 + d * 4.5]), Color("b98f86") if i == 0 else Color("a7a797"))
	var mark := c + Vector2.UP.rotated(north) * 41.0
	draw_string_outline(Look.caps_bold, mark + Vector2(-10, 6), Kit.t("ui.battle.north"), HORIZONTAL_ALIGNMENT_CENTER, 20, 17, 5, Look.PAPER)
	draw_string(Look.caps_bold, mark + Vector2(-10, 6), Kit.t("ui.battle.north"), HORIZONTAL_ALIGNMENT_CENTER, 20, 17, Look.RED)
