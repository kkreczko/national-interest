extends Node

const Watch := preload("res://dev/watch.gd")
var _bad := 0
var _ui: Node

func _ready() -> void:
	Watch.start()
	if OS.has_environment("NI_SIZE"):
		var wh := OS.get_environment("NI_SIZE").split("x")
		get_window().mode = Window.MODE_WINDOWED
		get_window().size = Vector2i(int(wh[0]), int(wh[1]))
	_ui = load("res://ui/ui.tscn").instantiate()
	add_child(_ui)
	Game.defs_ready.connect(_run)
	Net.start_local()

func _say(what: String, fine: bool, more := "") -> void:
	print("%s %s%s" % ["ok   " if fine else "WRONG", what, "" if more == "" else ": " + more])
	if not fine:
		_bad += 1

func _time() -> float:
	var r: Dictionary = await Watch.entered(await Net.ask("record.game"))
	for s in r.result.sections:
		for x in s.rows:
			if x.id == "time":
				return float(x.value) * 3600.0
	return -1.0

func _near(what: String, seen: float, clock: float) -> void:
	_say(what, seen > 0.0 and seen >= clock * 0.8 - 1.0 and seen <= clock + 1.5, "%.1f s in the record, %.1f s by the clock" % [seen, clock])

func _run() -> void:
	if OS.has_environment("NI_LANG"):
		I18n.lang = OS.get_environment("NI_LANG")
		I18n.changed.emit()
	var each := float(OS.get_environment("NI_SECONDS")) if OS.has_environment("NI_SECONDS") else 35.0
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": I18n.lang, "turn_months": 1, "seed": 7, "name": "Record"}))
	var began := Time.get_ticks_msec()
	print("the window has focus: ", get_window().has_focus())
	_say("a new game has no time yet", await _time() < 1.0)
	await get_tree().create_timer(each).timeout
	var first := (Time.get_ticks_msec() - began) / 1000.0
	await Watch.turn()
	_near("time after one turn", await _time(), first)
	await Watch.entered(await Net.ask("game.save", {"name": "record", "played": Game.played()}))
	var kept := await _time()
	await get_tree().create_timer(each).timeout
	var second := (Time.get_ticks_msec() - began) / 1000.0
	await Watch.turn()
	var whole := await _time()
	_near("time after two turns", whole, second)
	print("the window has focus: ", get_window().has_focus())
	Game.open_panel.emit("chronicle", {"tab": "record"})
	await get_tree().create_timer(4.0).timeout
	_ui.close_modal()
	await get_tree().create_timer(0.6).timeout
	var want := RecordView.value("hours", whole / 3600.0)
	var shown := get_tree().root.find_children("*", "Label", true, false).any(func(l: Label) -> bool: return l.text == want and l.is_visible_in_tree())
	_say("the page of the game shows the time", shown, want)
	if OS.has_environment("NI_SHOTS") and DisplayServer.get_name() != "headless":
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(OS.get_environment("NI_SHOTS").path_join("time.png"))
	await Watch.entered(await Game.load_game("record"))
	var back := await _time()
	_say("a save carries its own time", absf(back - kept) < 1.0 and back < whole, "%.1f s then, %.1f s now" % [kept, back])
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), _bad)
