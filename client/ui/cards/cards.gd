extends CanvasLayer

const GRACE := 0.16
const GRACE_PINNED := 0.4
const REST := 0.5
const DELAYS := [0.15, 0.35, 0.7, 1.2]
const EDGE := 8.0
const OUT := Vector2(-1000, -1000)

var delay := 0.35
var rest := true
var stack: Array[CardView] = []
var dock := Rect2()
var asked := 0
var _at := OUT
var _rolled := false
var _want := {}
var _since := 0.0
const STIR := 12.0
var _still := Vector2.INF
var _quiet := ""
var _warm := 0.0
var _cache := {}
var told := {}
var _root := Control.new()

func _ready() -> void:
	layer = 60
	_root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.theme = Look.theme
	add_child(_root)
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	delay = cfg.get_value("cards", "delay", 0.35)
	rest = cfg.get_value("cards", "rest", true)
	Game.refreshed.connect(_renew)
	Game.game_changed.connect(_forget)
	Game.focus_changed.connect(func(_c: int) -> void: _forget())
	Game.open_panel.connect(func(_n: String, _a: Dictionary) -> void: close_all())
	I18n.changed.connect(_forget)

func save(key: String, value: Variant) -> void:
	set(key, value)
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	cfg.set_value("cards", key, value)
	cfg.save(I18n.SETTINGS)

func attach(c: Control, topic: String, subject := "", params := {}) -> Control:
	if topic == "":
		return c
	c.set_meta("card", topic)
	if subject != "":
		c.set_meta("card_subject", subject)
	if not params.is_empty():
		c.set_meta("card_params", params)
	if c.mouse_filter == Control.MOUSE_FILTER_IGNORE:
		c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.tooltip_text = ""
	return c

func tell(c: Control, topic: String, card: Dictionary) -> Control:
	told[topic] = {"kind": "metric", "name": "", "about": "", "unit": "", "money": {}, "good": 0, "value": {}, "facts": [], "parts": [], "changes": [], "affects": [], "levers": []}.merged(card, true)
	return attach(c, topic)

func skip(c: Control) -> Control:
	c.set_meta("card_skip", true)
	return c

func about(c: Control, subject: String) -> Control:
	c.set_meta("card_subject", subject)
	return c

func rich(text: String, size := 16, color := Look.TEXT) -> RichCard:
	return RichCard.create(text, size, color)

func plain(text: String) -> String:
	return RichCard.plain(text)

func subject_of(n: Node) -> String:
	while n:
		if n.has_meta("card_subject"):
			return str(n.get_meta("card_subject"))
		n = n.get_parent()
	return "country:%d" % Game.me() if Game.has_game() else ""

func fetch(topic: String, subject: String, params := {}) -> Dictionary:
	if told.has(topic):
		return told[topic]
	var key := _key(topic, subject, params)
	while _cache.has(key):
		if _cache[key] != null:
			return _cache[key]
		await get_tree().process_frame
	_cache[key] = null
	var q := {"topic": topic, "subject": subject}
	if not params.is_empty():
		q.params = params
	asked += 1
	var r: Dictionary = await Net.ask("explain.card", q)
	var out: Dictionary = r.result if r.ok else {"error": r.error}
	if _cache.has(key):
		_cache[key] = out
	return out

func open(topic: String, subject := "", params := {}, level := 0, key := "") -> CardView:
	var data := await fetch(topic, subject, params)
	if data.has("error") or level > stack.size() or key != "" and not _stands(key):
		return null
	_cut(level)
	var v := CardView.new()
	if level == 0 and dock.has_area():
		v.moor()
	v.topic = topic
	v.subject = subject
	v.params = params
	v.key = key
	v.place = _place.bind(v, level, _anchor(key), _at)
	stack.append(v)
	_root.add_child(v)
	v.fill(data)
	return v

func close_all() -> void:
	_cut(0)
	_want = {}

func hush() -> void:
	close_all()
	_still = _at

func set_dock(r: Rect2) -> void:
	if r != dock:
		dock = r
		_cut(0)

func pin(v: CardView, how: int) -> void:
	v.pinned = how
	v.queue_redraw()

func go(topic: String) -> void:
	if topic.contains(":") and not topic.contains("/"):
		Game.open_panel.emit("entity", {"id": topic})

func _cut(level: int) -> void:
	while stack.size() > level:
		var v: CardView = stack.pop_back()
		v.queue_free()
		_warm = 0.6

func _forget() -> void:
	_cache.clear()
	close_all()

func _renew() -> void:
	_cache.clear()
	for v in stack.duplicate():
		var data := await fetch(v.topic, v.subject, v.params)
		if is_instance_valid(v) and v in stack and not data.has("error"):
			v.fill(data)

func _key(topic: String, subject: String, params: Dictionary) -> String:
	return "%s|%s|%s" % [topic, subject, JSON.stringify(params) if not params.is_empty() else ""]

func _stands(key: String) -> bool:
	var n: Object = instance_from_id(int(key.get_slice("|", 0)))
	return n is Control and n.is_visible_in_tree()

func _slipped() -> bool:
	var c := get_viewport().gui_get_hovered_control()
	return c != null and not Rect2(Vector2.ZERO, c.size).has_point(c.get_global_transform_with_canvas().affine_inverse() * _at)

func _windows(passing: bool) -> bool:
	return get_viewport().get_embedded_subwindows().any(func(w: Window) -> bool: return w.visible and w.get_flag(Window.FLAG_MOUSE_PASSTHROUGH) == passing)

func _look_again(hit: Dictionary) -> bool:
	return _rolled or hit.key != "" and stack.any(func(v: CardView) -> bool: return v.key == hit.key) or _slipped() and (not stack.is_empty() or _windows(true))

func _notification(what: int) -> void:
	if what in [NOTIFICATION_WM_MOUSE_EXIT, NOTIFICATION_APPLICATION_FOCUS_OUT]:
		_at = OUT

func _spot() -> Dictionary:
	var n: Node = get_viewport().gui_get_hovered_control() if _at != OUT else null
	var hit := {"topic": "", "subject": "", "params": {}, "key": "", "level": 0, "source": null}
	while n:
		if hit.topic == "" and n is Control:
			if n is RichCard:
				n.look(n.get_global_transform().affine_inverse() * _at)
			var topic: String = n.hot if n is RichCard else str(n.get_meta("card", ""))
			if topic != "":
				hit.topic = topic
				hit.params = n.get_meta("card_params", {})
				hit.key = "%d|%s" % [n.get_instance_id(), topic]
				hit.source = n
		if hit.subject == "" and n.has_meta("card_subject"):
			hit.subject = str(n.get_meta("card_subject"))
		if n is CardView:
			hit.level = stack.find(n) + 1
			break
		n = n.get_parent()
	if hit.subject == "" and Game.has_game():
		hit.subject = "country:%d" % Game.me()
	return hit

func _process(dt: float) -> void:
	if not Game.has_game():
		if not stack.is_empty():
			close_all()
		return
	_warm = maxf(0.0, _warm - dt)
	if _windows(false):
		_at = OUT
	var hit := _spot()
	if _at != OUT and _look_again(hit):
		_rolled = false
		Screen.nudge(_at)
		hit = _spot()
	if hit.key != _quiet:
		_quiet = ""
	_keep(hit, dt)
	if _still != Vector2.INF and _at.distance_to(_still) < STIR:
		return
	_still = Vector2.INF
	_seek(hit)

func _keep(hit: Dictionary, dt: float) -> void:
	var held := -1
	for i in range(stack.size() - 1, -1, -1):
		if stack[i].holds(_at):
			held = i
			if i == stack.size() - 1 and rest and stack[i].pinned == 0:
				stack[i].rested += dt
				if stack[i].rested >= REST:
					pin(stack[i], 1)
			break
	if not stack.is_empty() and stack[0].moored:
		held = maxi(held, 0)
	for i in stack.size():
		if stack[i].key != "" and stack[i].key == hit.key and hit.level == i or stack[i].pinned == 2:
			held = maxi(held, i)
	for i in range(stack.size()):
		var v := stack[i]
		if i <= held:
			v.away = 0.0
			v.far = INF
			continue
		if not _heading(v):
			v.away += dt
		if v.away > (GRACE_PINNED if v.pinned > 0 else GRACE):
			_cut(i)
			break

func _heading(v: CardView) -> bool:
	var r := v.get_global_rect()
	var far := _at.distance_to(_at.clamp(r.position, r.end))
	if v.far == INF:
		v.far = far
	elif far < v.far - 1.0:
		v.far = far
		v.near_since = Time.get_ticks_msec()
	elif far > v.far + 12.0:
		v.far = far
	return Time.get_ticks_msec() - v.near_since < 220

func _seek(hit: Dictionary) -> void:
	var level: int = hit.level
	var idle: bool = hit.topic == "" or hit.key == _quiet or Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT) or Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT)
	if idle or level < stack.size() and stack[level].key == hit.key or level > stack.size():
		_want = {}
		return
	var now := Time.get_ticks_msec() / 1000.0
	if _want.get("key", "") != hit.key:
		_want = hit
		_since = now
		fetch(hit.topic, hit.subject, hit.params)
	if level > 0 and stack[level - 1].pinned == 0:
		return
	if now - _since >= delay * (0.35 if _warm > 0.0 or level > 0 and delay > 0.3 else 1.0):
		Screen.nudge(_at)
		if _spot().key == hit.key:
			_show(hit)

func _show(hit: Dictionary) -> void:
	if not told.has(hit.topic) and _cache.get(_key(hit.topic, hit.subject, hit.params)) == null:
		return
	_want = {}
	var v := await open(hit.topic, hit.subject, hit.params, hit.level, hit.key)
	if v == null:
		_quiet = hit.key

func jump(topic: String, from: Control) -> void:
	var hit := _spot()
	if hit.topic != topic or hit.source != from or hit.level == 0 or hit.level > stack.size():
		return
	pin(stack[hit.level - 1], maxi(1, stack[hit.level - 1].pinned))
	await fetch(hit.topic, hit.subject, hit.params)
	if hit.level <= stack.size() and not (hit.level < stack.size() and stack[hit.level].key == hit.key):
		_show(hit)

func _anchor(key: String) -> Rect2:
	var near := Rect2(_at - Vector2(24, 13), Vector2(48, 26))
	var n: Object = instance_from_id(int(key.get_slice("|", 0))) if key != "" else null
	if n is Control and not n is RichCard and n.is_inside_tree():
		var r: Rect2 = n.get_global_rect()
		if r.size.y <= 60 and r.grow(4).has_point(_at):
			return Rect2(Vector2(near.position.x, r.position.y), Vector2(near.size.x, r.size.y))
	return near

func _place(v: CardView, level: int, a: Rect2, at: Vector2) -> Vector2:
	if v.moored:
		return dock.position
	if not v in stack:
		return v.position
	var room := _root.size - Vector2(EDGE, EDGE)
	var s := v.size
	var p := Vector2()
	if level > 0:
		var under := stack[level - 1].get_global_rect()
		for x in [maxf(minf(under.end.x - 6.0, maxf(room.x - s.x, under.end.x - 130.0)), at.x + 20.0), minf(under.position.x + 6.0, at.x - 20.0) - s.x]:
			if x >= EDGE and x + s.x <= room.x and not range(level - 1).any(func(i: int) -> bool: return stack[i].get_global_rect().grow(-20).intersects(Rect2(x, 0, s.x, room.y))):
				return Vector2(x, clampf(at.y - 48.0, EDGE, maxf(EDGE, room.y - s.y))).round()
	if level == 0:
		p.x = clampf(at.x - 46.0, EDGE, room.x - s.x)
	else:
		p.x = at.x + 20.0
		if p.x + s.x > room.x:
			p.x = maxf(at.x - 20.0 - s.x, EDGE)
	if a.end.y + 7.0 + s.y <= room.y:
		p.y = a.end.y + 7.0
	elif a.position.y - 7.0 - s.y >= EDGE:
		p.y = a.position.y - 7.0 - s.y
	else:
		p.y = maxf(EDGE, room.y - s.y)
		p.x = at.x + 22.0 if at.x + 22.0 + s.x <= room.x else maxf(EDGE, at.x - 22.0 - s.x)
	return p.round()

func _input(e: InputEvent) -> void:
	if e is InputEventMouse:
		_at = e.position
		_rolled = _rolled or e is InputEventMouseButton
	if stack.is_empty():
		if e is InputEventMouseButton and e.pressed:
			_quiet = _spot().key
		return
	var kept := 1 if stack[0].moored else 0
	if e.is_action_pressed("ui_cancel") and stack.size() > kept:
		_quiet = stack[-1].key
		_cut(stack.size() - 1)
		get_viewport().set_input_as_handled()
	elif e is InputEventMouseButton and e.pressed and e.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
		if not stack.any(func(v: CardView) -> bool: return v.holds(_at)):
			var hit := _spot()
			if kept > 0 and e.button_index == MOUSE_BUTTON_LEFT and hit.topic != "" and not hit.source is BaseButton:
				_cut(kept)
				_pick(hit)
			else:
				_quiet = hit.key
				_cut(kept)

func _pick(hit: Dictionary) -> void:
	await fetch(hit.topic, hit.subject, hit.params)
	if is_instance_valid(hit.source) and stack.size() < 2 and (stack.is_empty() or stack[0].key != hit.key):
		_show(hit)

func _unhandled_key_input(e: InputEvent) -> void:
	if not stack.is_empty() and e.pressed and not e.echo and e.keycode == KEY_T:
		for v in stack:
			pin(v, 2 if stack[-1].pinned < 2 or v != stack[-1] else 1)
		get_viewport().set_input_as_handled()
