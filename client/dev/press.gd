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

func _paper() -> Newspaper:
	var all := get_tree().root.find_children("*", "Newspaper", true, false)
	return all.back() if not all.is_empty() else null

func _bodies() -> int:
	var p := _paper()
	if p == null or not p.is_visible_in_tree():
		return 0
	var room := p.get_global_rect()
	return p.find_children("*", "RichCard", true, false).filter(func(c: RichCard) -> bool: return c.is_visible_in_tree() and not c.words.is_empty() and c.size.x > 1.0 and room.intersects(c.get_global_rect())).size()

func _tell() -> void:
	var p := _paper()
	if p == null:
		print("there is no paper on the screen")
		return
	print("paper ", p.get_global_rect(), " visible ", p.is_visible_in_tree(), " scroll ", p._page.scroll_vertical, " page ", p._page.get_global_rect(), " head ", p._head.get_child_count(), " body ", p._body.get_global_rect(), " of ", p._body.get_child_count())
	for c in p._body.get_children():
		print("  ", c.get_class(), " ", c.get_rect(), " ", c.visible)

func _shot(name: String) -> void:
	if not OS.has_environment("NI_SHOTS"):
		return
	await get_tree().create_timer(0.5).timeout
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(OS.get_environment("NI_SHOTS").path_join(name + ".png"))

func _issue(date: int) -> void:
	var pushes := [0]
	var hear := func(kind: String, _d: Variant) -> void:
		if kind == "press":
			pushes[0] += 1
	Net.pushed.connect(hear)
	Game.open_panel.emit("press", {"date": date})
	var began := Time.get_ticks_msec()
	var first := -1
	var blank := 0
	var longest := 0
	var run := 0
	var left := 1
	var until := began + int(1000.0 * (float(OS.get_environment("NI_SECONDS")) if OS.has_environment("NI_SECONDS") else 30.0))
	var checked := began
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		var n := _bodies()
		if first < 0:
			if n > 0:
				first = Time.get_ticks_msec() - began
		elif n == 0:
			blank += 1
			run += 1
			longest = maxi(longest, run)
		else:
			run = 0
		if Time.get_ticks_msec() - checked > 500:
			checked = Time.get_ticks_msec()
			var r: Dictionary = await Net.ask("press.issue", {"date": date, "country": Game.me()})
			left = int(r.result.writing) if r.ok else -1
			if left == 0 and run == 0 and first >= 0:
				break
	for i in 10:
		await get_tree().process_frame
	var r: Dictionary = await Net.ask("press.issue", {"date": date, "country": Game.me()})
	_say("the issue of %s" % I18n.date(date), first >= 0 and blank == 0 and _bodies() > 0 and left == 0, "first shown after %d ms, %d blank frames, longest run %d, %d pushes, %d articles, %d by the model, %d sheets left, note %s" % [first, blank, longest, pushes[0], r.result.articles.size(), r.result.articles.filter(func(a: Dictionary) -> bool: return a.get("written_by") != null).size(), left, r.result.get("note")])
	if _bodies() == 0:
		_tell()
	Net.pushed.disconnect(hear)
	await _shot("press_%d" % date)
	_ui.close_modal()
	await get_tree().process_frame

func _through() -> void:
	var over := [false]
	Game.turn_finished.connect(func(_s: int) -> void: over[0] = true, CONNECT_ONE_SHOT)
	Game.end_turn()
	await get_tree().create_timer(1.0).timeout
	var began := Time.get_ticks_msec()
	var date := Game.date() - 1
	Game.open_panel.emit("press", {"date": date})
	var first := -1
	var blank := 0
	var ended := 0
	while ended == 0 or Time.get_ticks_msec() - ended < 5000:
		await get_tree().process_frame
		if over[0] and ended == 0:
			ended = Time.get_ticks_msec()
		if _bodies() > 0:
			first = Time.get_ticks_msec() - began if first < 0 else first
		elif first >= 0:
			blank += 1
	_say("the issue of %s opened while a turn runs" % I18n.date(date), first >= 0 and blank == 0, "first shown after %d ms, the turn ended after %d ms, %d blank frames" % [first, ended - began, blank])
	if _bodies() == 0:
		_tell()
	_ui.close_modal()
	await get_tree().process_frame

func _run() -> void:
	if OS.has_environment("NI_LANG"):
		I18n.lang = OS.get_environment("NI_LANG")
		I18n.changed.emit()
	await Watch.entered(await Game.new_game({"mode": "play", "country": OS.get_environment("NI_COUNTRY") if OS.has_environment("NI_COUNTRY") else "POL", "lang": I18n.lang, "turn_months": 1, "seed": int(OS.get_environment("NI_SEED")) if OS.has_environment("NI_SEED") else 7, "name": "Press"}))
	var turns := int(OS.get_environment("NI_TURNS")) if OS.has_environment("NI_TURNS") else 2
	Game.open_panel.emit("press", {})
	for i in 30:
		await get_tree().process_frame
	_say("before the first turn the page says when the first issue comes", _paper() != null and _paper().find_children("*", "Label", true, false).any(func(l: Label) -> bool: return l.text == Kit.t("press.first") and l.is_visible_in_tree()))
	await _shot("press_first")
	for i in turns:
		await Watch.turn()
		await get_tree().create_timer(3.0).timeout
		_ui.close_modal()
		await get_tree().process_frame
		await _issue(Game.date() - 1)
	await Watch.deeds()
	await _through()
	print("wrong: %d" % _bad)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), _bad)
