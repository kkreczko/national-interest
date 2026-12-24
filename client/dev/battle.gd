extends Node

var out := OS.get_environment("NI_SHOTS")
var ui: CanvasLayer
var want: PackedStringArray

func _ready() -> void:
	DirAccess.make_dir_recursive_absolute(out)
	want = _env("NI_ONLY", "start,steps,order,end,map").split(",", false)
	if OS.has_environment("NI_MAP"):
		add_child(load("res://map/map.tscn").instantiate())
	ui = load("res://ui/ui.tscn").instantiate()
	add_child(ui)
	Game.notice.connect(func(t: String, bad: bool) -> void: print("KOMUNIKAT ", "ZŁY " if bad else "", t))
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
	print("zrzut ", file)

func _ask(method: String, params := {}) -> Variant:
	var r: Dictionary = await Net.ask(method, params)
	if not r.ok:
		print("BŁĄD ", method, " ", r.error)
		return null
	return r.result

func _turn() -> void:
	Game.end_turn()
	await Game.turn_finished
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
		await Game.load_game(OS.get_environment("NI_SAVE"))
	else:
		await Game.new_game({"mode": _env("NI_MODE", "play"), "country": _env("NI_COUNTRY", "UKR"), "lang": I18n.lang, "turn_months": 1, "seed": int(_env("NI_SEED", "7")), "name": "Bitwa"})
	var live := await _live()
	for i in int(_env("NI_TURNS", "8")):
		if not live.is_empty():
			break
		await _provoke()
		await _turn()
		live = await _live()
	print("bitwy: ", live.size())
	if OS.has_environment("NI_KEEP"):
		await _ask("game.save", {"name": OS.get_environment("NI_KEEP")})
	if want.has("alert"):
		await _shot("alert", 1.0)
	if want.has("map"):
		await _map()
	if not live.is_empty():
		live.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.men[0] + a.men[1] > b.men[0] + b.men[1])
		await _battle(int(live[0].id))
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	get_tree().quit()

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
		print("BŁĄD widok się nie otworzył")
		return
	print("bitwa ", id, " ", v.scene.name, " strona ", v.mine, " jednostek ", v.scene.get("units", []).size())
	if want.has("start"):
		await _shot("start")
	if want.has("steps") and v.command:
		v._run(24)
		await _wait(1.0)
		await _shot("moving", 0.0)
		while v.playing:
			await _wait(0.1)
		v._run(24)
		await _wait(0.2)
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
