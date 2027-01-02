extends Node

const Watch := preload("res://dev/watch.gd")
const STEP := 90.0

var bad := 0
var _map: Node3D

func _ready() -> void:
	Watch.start()
	var wh := (OS.get_environment("NI_SIZE") if OS.has_environment("NI_SIZE") else "1920x1080").split("x")
	get_window().mode = Window.MODE_WINDOWED
	get_window().size = Vector2i(int(wh[0]), int(wh[1]))
	_map = load("res://map/map.tscn").instantiate()
	add_child(_map)
	add_child(load("res://ui/ui.tscn").instantiate())
	Game.defs_ready.connect(_run)
	Net.start_local()

func _say(what: String, fine: bool, more := "") -> void:
	bad += 0 if fine else 1
	print("ok     " if fine else "WRONG  ", what, "" if fine else "  " + more)

func _wait(s := 0.1) -> void:
	await get_tree().create_timer(s).timeout

func _point(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	get_viewport().push_input(e, true)

func _wheel(at: Vector2, way := MOUSE_BUTTON_WHEEL_DOWN) -> void:
	for on in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = at
		e.global_position = at
		e.button_index = way
		e.pressed = on
		e.factor = 1.0
		get_viewport().push_input(e, true)

func _press(at: Vector2, on: bool, which := MOUSE_BUTTON_MIDDLE) -> void:
	var e := InputEventMouseButton.new()
	e.position = at
	e.global_position = at
	e.button_index = which
	e.button_mask = MOUSE_BUTTON_MASK_MIDDLE if on else 0
	e.pressed = on
	get_viewport().push_input(e, true)

func _pull(from: Vector2, by: Vector2) -> bool:
	var was: Vector2 = _map.rig.goal
	_press(from, true)
	for k in 4:
		var e := InputEventMouseMotion.new()
		e.position = from + by * (k + 1) / 4.0
		e.global_position = e.position
		e.relative = by / 4.0
		e.button_mask = MOUSE_BUTTON_MASK_MIDDLE
		get_viewport().push_input(e, true)
	_press(from + by, false)
	var moved: bool = _map.rig.goal != was
	_map.rig.goal = was
	return moved

func _over() -> bool:
	return get_viewport().gui_get_hovered_control() != null

func _sweep(where: String) -> void:
	var room := get_viewport().get_visible_rect().size
	var through: Array = []
	var pulled: Array = []
	var covered := 0
	var y := 20.0
	while y < room.y:
		var x := 20.0
		while x < room.x:
			_point(Vector2(x, y))
			if _over():
				covered += 1
				if _pull(Vector2(x, y), Vector2(40, 24)):
					pulled.append(Vector2(x, y))
				_point(Vector2(x, y))
				var before: float = _map.rig.goal_reach
				for way in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN, MOUSE_BUTTON_WHEEL_DOWN]:
					_wheel(Vector2(x, y), way)
					if _map.rig.goal_reach != before:
						through.append(Vector2(x, y))
						_map.rig.goal_reach = before
						break
			x += STEP
		y += STEP
	_say("the map stands under %s (%d points)" % [where, covered], covered > 0 and through.is_empty(), str(through.slice(0, 5)))
	_say("a drag begun on %s leaves the map alone" % where, pulled.is_empty(), str(pulled.slice(0, 5)))

func _hud() -> Shell:
	return get_tree().root.find_children("*", "Shell", true, false)[0]

func _source() -> Control:
	for c: Node in _hud()._strip._row.get_children():
		if c.has_meta("card"):
			return c
	return null

func _carded(inside: Node) -> Control:
	var area: Rect2 = _hud()._page.get_global_rect()
	for c: Control in inside.find_children("*", "Control", true, false):
		if c.has_meta("card") and c.is_visible_in_tree() and area.grow(-60).encloses(c.get_global_rect()):
			return c
	return null

func _show(c: Control) -> bool:
	Cards.close_all()
	_point(Vector2(5, 5))
	await _wait(0.2)
	_point(c.get_global_rect().get_center())
	await _wait(0.9)
	return not Cards.stack.is_empty()

func _tips() -> bool:
	return get_viewport().get_embedded_subwindows().any(func(w: Window) -> bool: return w.visible and w.get_flag(Window.FLAG_MOUSE_PASSTHROUGH))

func _tip() -> void:
	for how: String in ["freed", "hidden", "moved"]:
		var b := Button.new()
		b.text = "A"
		b.tooltip_text = "B"
		b.size = Vector2(60, 40)
		b.position = Game.clear.get_center()
		_hud().add_child(b)
		await _wait(0.1)
		_point(b.position + Vector2(10, 10))
		await _wait(1.5)
		_say("a line of help opens", _tips())
		match how:
			"freed": b.queue_free()
			"hidden": b.hide()
			"moved": b.position.x += 300.0
		await _wait(0.5)
		_say("a line of help closes when its source is " + how, not _tips())
		if is_instance_valid(b):
			b.queue_free()
		_point(Vector2(5, 5))
		await _wait(0.2)

func _gone(how: String, c: Control, f: Callable) -> void:
	if c == null or not await _show(c):
		_say("a card opens before " + how, false)
		return
	var key := Cards.stack[0].key
	await f.call()
	await _wait(0.7)
	_say("a card closes when " + how, not Cards.stack.any(func(v: CardView) -> bool: return v.key == key), str(Cards.stack.map(func(v: CardView) -> String: return v.topic)))

func _run() -> void:
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": "Input"}))
	if not _map.ready_now:
		await _map.loaded
	await _wait(1.5)
	for u in get_tree().root.find_children("*", "", true, false):
		if u.has_method("close_modal"):
			u.close_modal()
	_hud().close()
	await _wait(0.5)
	var open: Vector2 = Game.clear.get_center()
	_point(open)
	var was: float = _map.rig.goal_reach
	var heard := Sound.played.duplicate()
	for i in 6:
		_wheel(open, MOUSE_BUTTON_WHEEL_UP)
		await _wait(0.1)
	_say("the wheel over the open map moves it", _map.rig.goal_reach < was)
	_say("a drag over the open map moves it", _pull(open, Vector2(60, 30)))
	_point(open)
	_say("the map moves without a sound", Sound.played.keys().all(func(k: String) -> bool: return Sound.played[k] == heard.get(k, 0) or Sound.table.cues[k].has("loop")), str(Sound.played))
	_sweep("the shell")
	for x: Array in [["economy", {"tab": "market"}], ["society", {"tab": "population"}], ["budget", {"tab": "taxes"}]]:
		Game.open_panel.emit(x[0], x[1])
		await _wait(2.0)
		_sweep("the page %s/%s" % [x[0], x[1].tab])
	Game.open_panel.emit("press", {})
	await _wait(1.5)
	_sweep("the paper")
	for u in get_tree().root.find_children("*", "", true, false):
		if u.has_method("close_modal"):
			u.close_modal()
	Cards.set_dock(Rect2())
	await _gone("the pointer leaves", _source(), func() -> void: _point(Game.clear.get_center()))
	await _gone("the pointer leaves the window", _source(), func() -> void: get_tree().root.propagate_notification(NOTIFICATION_WM_MOUSE_EXIT))
	await _gone("the window loses focus", _source(), func() -> void: get_tree().root.propagate_notification(NOTIFICATION_APPLICATION_FOCUS_OUT))
	get_tree().root.propagate_notification(NOTIFICATION_APPLICATION_FOCUS_IN)
	await _gone("a list drops down", _source(), func() -> void:
		var o: OptionButton = _hud()._layers.find_children("*", "OptionButton", true, false)[0]
		o.show_popup())
	for o: OptionButton in _hud()._layers.find_children("*", "OptionButton", true, false):
		o.get_popup().hide()
	await _gone("another page opens", _carded(_hud()._page.panel.body), func() -> void: Game.open_panel.emit("economy", {"tab": "finance"}))
	Game.open_panel.emit("budget", {"tab": "taxes"})
	await _wait(1.5)
	Cards.set_dock(Rect2())
	await _gone("a window opens over it", _source(), func() -> void: Game.open_panel.emit("menu", {}))
	for u in get_tree().root.find_children("*", "", true, false):
		if u.has_method("close_modal"):
			u.close_modal()
	Cards.set_dock(Rect2())
	await _gone("its panel is hidden", _source(), func() -> void: _hud()._strip.hide())
	_hud()._strip.show()
	await _gone("its panel slides away", _source(), func() -> void: _hud()._strip.position.y -= 400.0)
	_hud()._settle()
	Cards.set_dock(Rect2())
	await _tip()
	await _gone("the turn ends under the pointer", _source(), func() -> void: await Watch.turn())
	await _wait(2.0)
	for u in get_tree().root.find_children("*", "", true, false):
		if u.has_method("close_modal"):
			u.close_modal()
	Cards.set_dock(Rect2())
	var first := _source()
	await _gone("its source is freed", first, func() -> void: first.queue_free())
	Game.open_panel.emit("budget", {"tab": "taxes"})
	await _wait(1.5)
	Cards.set_dock(Rect2())
	var body: PanelBase = _hud()._page.panel
	var far := _carded(body.body)
	var roll: Node = far
	while roll != null and not roll is ScrollContainer:
		roll = roll.get_parent()
	body.add(Kit.gap(4000))
	await _wait(0.2)
	await _gone("the page scrolls its source away", far, func() -> void:
		var stood := far.global_position
		roll.scroll_vertical = 100000
		await _wait(0.1)
		_say("the page does scroll", far.global_position.distance_to(stood) > far.size.y, "%s of %s" % [far.global_position - stood, far.size]))
	roll.scroll_vertical = 0
	await _wait(0.3)
	await _gone("its page closes", _carded(body.body), func() -> void: _hud().close())
	print("wrong: ", bad)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), bad)
