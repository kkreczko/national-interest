extends Node

const Watch := preload("res://dev/watch.gd")
var out := OS.get_environment("NI_SHOTS")
var ui: CanvasLayer
var want: PackedStringArray

func _ready() -> void:
	Watch.start()
	DirAccess.make_dir_recursive_absolute(out)
	if OS.has_environment("NI_SIZE"):
		var wh := OS.get_environment("NI_SIZE").split("x")
		get_window().mode = Window.MODE_WINDOWED
		get_window().size = Vector2i(int(wh[0]), int(wh[1]))
	want = _env("NI_ONLY", "start,steps,order,end,map").split(",", false)
	if OS.has_environment("NI_MAP"):
		add_child(load("res://map/map.tscn").instantiate())
	ui = load("res://ui/ui.tscn").instantiate()
	add_child(ui)
	Game.notice.connect(func(t: String, bad: bool) -> void: print("MESSAGE ", "WRONG " if bad else "", t))
	Game.defs_ready.connect(_run)
	Net.start_local()

func _env(name: String, other: String) -> String:
	return OS.get_environment(name) if OS.has_environment(name) else other

func _wait(s: float) -> void:
	await get_tree().create_timer(s).timeout

func _shot(name: String, wait := 0.6) -> void:
	await _wait(wait)
	await RenderingServer.frame_post_draw
	var file := "%s%s.png" % [_env("NI_PREFIX", ""), name]
	get_viewport().get_texture().get_image().save_png(out.path_join(file))
	print("screenshot ", file)

func _ask(method: String, params := {}) -> Variant:
	var r: Dictionary = await Net.ask(method, params)
	if not r.ok:
		print("ERROR ", method, " ", r.error)
		return null
	return r.result

func _turn() -> void:
	await Watch.turn()
	await _wait(0.4)
	ui.close_modal()

func _live() -> Array:
	var q := {} if Game.mode() != "play" else {"country": Game.me()}
	var l: Variant = await _ask("military.battles", q)
	return [] if l == null else l.filter(func(x: Dictionary) -> bool: return x.active and x.men[0] > 4000.0 and x.men[1] > 4000.0)

func _provoke() -> void:
	var l: Variant = await _ask("military.fronts")
	if l == null:
		return
	for w: Dictionary in l:
		if w.side == null:
			continue
		var list: Array = w.sectors.filter(func(s: Dictionary) -> bool: return s.battle == null and s.chance != null)
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.chance > b.chance)
		for s: Dictionary in list.slice(0, 3):
			await Net.ask("action.execute", {"action": "military.sector", "params": {"sector": s.id, "posture": "attack"}, "country": Game.me()})

func _run() -> void:
	I18n.lang = _env("NI_LANG", "pl")
	I18n.changed.emit()
	if OS.has_environment("NI_SAVE"):
		await Watch.entered(await Game.load_game(OS.get_environment("NI_SAVE")))
	else:
		await Watch.entered(await Game.new_game({"mode": _env("NI_MODE", "play"), "country": _env("NI_COUNTRY", "UKR"), "lang": I18n.lang, "turn_months": 1, "seed": int(_env("NI_SEED", "7")), "name": "Battle"}))
	var live := await _live()
	for i in int(_env("NI_TURNS", "8")):
		if not live.is_empty():
			break
		await _provoke()
		await _turn()
		live = await _live()
	print("battles: ", live.size())
	if OS.has_environment("NI_KEEP"):
		await _ask("game.save", {"name": OS.get_environment("NI_KEEP")})
	if want.has("alert"):
		await _shot("alert", 1.0)
	if want.has("map"):
		await _map()
	if not live.is_empty():
		live.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.men[0] + a.men[1] > b.men[0] + b.men[1])
		if OS.has_environment("NI_GROUND"):
			await _sort(live, int(OS.get_environment("NI_GROUND")))
		await _battle(int(live[0].id))
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree())

func _sort(live: Array, kind: int) -> void:
	var count := {}
	for x: Dictionary in live:
		var d: Variant = await _ask("military.battle", {"battle": x.id})
		count[int(x.id)] = d.field.cells.count(float(kind)) if d.has("field") else -1
	live.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return count[int(a.id)] > count[int(b.id)])

func _click(at: Vector2, button := MOUSE_BUTTON_LEFT) -> void:
	_push(at, button, true)
	await get_tree().process_frame
	_push(at, button, false)
	await _wait(0.4)

func _push(at: Vector2, button: MouseButton, down: bool) -> void:
	var e := InputEventMouseButton.new()
	e.position = at
	e.global_position = at
	e.button_index = button
	e.pressed = down
	get_viewport().push_input(e, true)

func _move(at: Vector2, held := 0) -> void:
	var e := InputEventMouseMotion.new()
	e.position = at
	e.global_position = at
	e.button_mask = held
	get_viewport().push_input(e, true)
	await get_tree().process_frame

func _key(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		get_viewport().push_input(e, true)
	await _wait(0.3)

func _check(name: String, ok: bool) -> void:
	print("TRIAL ", "ok " if ok else "FAILED ", name)

func _hands(v: Control) -> void:
	var f: Control = v.field
	var own: Array = f.units.keys().filter(func(k: int) -> bool: return int(f.units[k].d.side) == v.mine and f.units[k].d.fate == "fighting")
	var spot := func(k: int) -> Vector2: return f.position + (f.units[k].p - f.focus) * f.zoom + f.size * 0.5
	await _move(spot.call(own[0]))
	await _wait(0.4)
	_check("tooltip", v._tip.visible)
	await _click(spot.call(own[0]))
	_check("selection", f.selected.size() == 1)
	var from: Vector2 = f.position + Vector2(100, 40)
	_push(from, MOUSE_BUTTON_LEFT, true)
	await _move(from + Vector2(60, 200), MOUSE_BUTTON_MASK_LEFT)
	await _move(f.position + Vector2(420, 640), MOUSE_BUTTON_MASK_LEFT)
	await _shot("box", 0.1)
	_push(f.position + Vector2(420, 640), MOUSE_BUTTON_LEFT, false)
	await _wait(0.2)
	_check("frame %d" % f.selected.size(), f.selected.size() > 1)
	var before: float = f.zoom
	_push(from, MOUSE_BUTTON_WHEEL_UP, true)
	_check("wheel", f.zoom > before)
	var was: Vector2 = f.focus
	_push(from, MOUSE_BUTTON_RIGHT, true)
	var drag := InputEventMouseMotion.new()
	drag.position = from + Vector2(-80, -30)
	drag.relative = Vector2(-80, -30)
	get_viewport().push_input(drag, true)
	_push(from + Vector2(-80, -30), MOUSE_BUTTON_RIGHT, false)
	_check("panning", f.focus != was)
	await _key(KEY_F)
	_check("whole field", f._fitted)
	await _key(KEY_2)
	await _click(f.position + f.screen(Vector2(f.wide * 0.6, 22.0)))
	await _wait(0.5)
	var held: Array = f.selected.filter(func(k: int) -> bool: return f.units[k].d.get("order") != null and absf(f.units[k].d.order.line - 22.0) < 0.5)
	_check("order for group %d" % held.size(), not held.is_empty() and not v.scene.plans[v.mine].manual)
	await _shot("group", 0.1)
	f.select([])
	for o in [["line", KEY_2], ["artillery", KEY_4], ["reserve", KEY_3], ["axis", KEY_1]]:
		await _key(o[1])
		_check("choosing order " + o[0], f.order == o[0])
		var at: Vector2 = f.position + f.screen(Vector2(f.wide * 0.6, 22.0))
		await _move(at)
		await _click(at)
		await _wait(0.5)
		var p: Dictionary = v.scene.plans[v.mine]
		print("plan ", p, " ", v._hint_text.text)
		_check("order " + o[0], p.manual and f.order == "" and (o[0] != "line" or absf(p.line - 22.0) < 0.5) and (o[0] != "axis" or absf(p.axis - f.wide * 0.6) < 0.5))
	await _key(KEY_7)
	_check("staff", not v.scene.plans[v.mine].manual and not v.scene.held)
	await _key(KEY_SPACE)
	await _wait(1.0)
	_check("playing", v.playing)
	await _key(KEY_SPACE)
	_check("pause", not v.playing)
	await _key(KEY_6)
	_check("retreat waits for confirmation", v._retreating and v.scene.plans[v.mine].intent != "retreat")
	await _key(KEY_ESCAPE)
	_check("cancelling", not v._retreating and is_instance_valid(v))
	await _key(KEY_ESCAPE)
	if is_instance_valid(v) and ui._battle == v:
		await _key(KEY_ESCAPE)
	await _wait(0.3)
	_check("closing", ui._battle == null)

func _marker() -> void:
	for m in get_tree().get_nodes_in_group("map"):
		Game.show_layer("war")
		await _wait(2.5)
		var spots: Array = m.war._spots
		_check("battle markers %d" % spots.size(), not spots.is_empty())
		await _move(spots[-1][0])
		await _wait(0.2)
		await _shot("hover")
		await _click(spots[-1][0])
		await _wait(1.0)
		_check("opening from the map", ui._battle != null and int(ui._battle.battle) == int(spots[-1][1]))
		if ui._battle:
			ui._battle.close()

func _pace(v: Control) -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	for part in ["still", "fight"]:
		if part == "fight":
			v._run(48)
		await _wait(0.3)
		var frames := Engine.get_frames_drawn()
		var t0 := Time.get_ticks_usec()
		var cpu := 0.0
		var worst := 0.0
		var n := 0
		while Time.get_ticks_usec() - t0 < 4000000:
			await get_tree().process_frame
			var c := Performance.get_monitor(Performance.TIME_PROCESS) * 1000.0
			cpu += c
			worst = maxf(worst, c)
			n += 1
		print("PACE ", part, " frames/s ", snappedf((Engine.get_frames_drawn() - frames) / 4.0, 0.1), " scripts ms ", snappedf(cpu / n, 0.01), " worst ", snappedf(worst, 0.01), " draw calls ", Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME), " nodes ", Performance.get_monitor(Performance.OBJECT_NODE_COUNT))

func _map() -> void:
	for m in get_tree().get_nodes_in_group("map"):
		if not m.ready_now:
			await m.loaded
		Game.show_layer("war")
		await _wait(1.5)
		m.focus(_env("NI_FOCUS", "country:%d" % Game.me()))
		await _wait(3.0)
		await _shot("map")
		m.rig.goal_reach *= 0.45
		await _wait(2.0)
		await _shot("map_near")

func _battle(id: int) -> void:
	Game.open_panel.emit("battle", {"battle": id})
	await _wait(1.5)
	var v: Control = ui._battle
	if v == null or v.scene.is_empty():
		print("ERROR the view did not open")
		return
	print("battle ", id, " ", v.scene.name, " side ", v.mine, " units ", v.scene.get("units", []).size())
	if want.has("start"):
		await _shot("start")
	if want.has("pace"):
		await _pace(v)
	if want.has("hands"):
		await _hands(v)
		if want.has("marker"):
			await _marker()
		return
	if want.has("steps") and v.command:
		v._run(24)
		await _wait(1.0)
		await _shot("moving", 0.0)
		while v.playing:
			await _wait(0.1)
		v._run(24)
		await _wait(1.8)
		await _shot("fire", 0.0)
		while v.playing:
			await _wait(0.1)
		await _shot("steps")
	if want.has("order") and v.scene.active:
		var own: Array = v.field.units.keys().filter(func(k: int) -> bool: return v.field.units[k].d.fate == "fighting" and (v.mine < 0 or int(v.field.units[k].d.side) == v.mine))
		if not own.is_empty():
			v.field.select([own[0]])
			var u: Dictionary = v.field.units[own[own.size() / 2]]
			v.field._mouse = (u.p - v.field.focus) * v.field.zoom + v.field.size * 0.5
			v.field._aim(own[own.size() / 2])
			await _shot("unit")
			v.field._aim(-1)
			v.field.select(own.slice(0, 7))
		if v.command:
			v._press("axis" if v.mine == int(v.scene.attacker) else "artillery")
			v.field._mouse = v.field.screen(Vector2(v.field.wide * 0.3, 24.0))
			v.field.queue_redraw()
			await _shot("order")
			v.field.magnify(1.9, v.field._mouse)
			await _shot("near")
			v._pointed(v.field.order, Vector2(v.field.wide * 0.3, 24.0))
			await _shot("sent")
			v.field.fit()
	if want.has("end") and v.command:
		var list: Array = await _live()
		for x: Dictionary in [{"id": id}] + list:
			if int(x.id) != int(v.battle):
				Game.open_panel.emit("battle", {"battle": int(x.id)})
				await _wait(1.5)
				v = ui._battle
			await v.decide()
			await _wait(0.6)
			if v._summary:
				break
		await _shot("decided")
		if v._summary:
			v._summary.look.emit()
			await _shot("after")
	v.close()
