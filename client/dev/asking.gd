extends Node

const Watch := preload("res://dev/watch.gd")
const WAIT := 60000
var _bad := 0
var _ui: Node
var _gap := 0
var _last := 0

func _ready() -> void:
	Watch.start()
	if OS.has_environment("NI_LANG"):
		I18n.lang = OS.get_environment("NI_LANG")
	if OS.has_environment("NI_SIZE"):
		var wh := OS.get_environment("NI_SIZE").split("x")
		get_window().mode = Window.MODE_WINDOWED
		get_window().size = Vector2i(int(wh[0]), int(wh[1]))
	_ui = load("res://ui/ui.tscn").instantiate()
	add_child(_ui)
	Game.defs_ready.connect(_run)
	Net.start_local()

func _process(_dt: float) -> void:
	var now := Time.get_ticks_msec()
	if _last > 0:
		_gap = maxi(_gap, now - _last)
	_last = now

func _say(what: String, fine: bool, more := "") -> void:
	print("%s %s%s" % ["ok   " if fine else "WRONG", what, "" if more == "" else ": " + more])
	if not fine:
		_bad += 1

func _shot(name: String) -> void:
	if not OS.has_environment("NI_SHOTS"):
		return
	await get_tree().create_timer(0.3).timeout
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(OS.get_environment("NI_SHOTS").path_join(name + ".png"))

func _until(f: Callable) -> int:
	var began := Time.get_ticks_msec()
	while not f.call():
		if Time.get_ticks_msec() - began > WAIT:
			return -1
		await get_tree().process_frame
	return Time.get_ticks_msec() - began

func _shown(kind: String) -> Node:
	for n in get_tree().root.find_children("*", "", true, false):
		if n.get_script() != null and n.get_script().get_global_name() == kind and n.is_visible_in_tree():
			return n
	return null

func _typed() -> String:
	var t: Talk = _shown("Talk")
	return "" if t == null else t._input.text

func _person() -> String:
	var r: Dictionary = await Net.ask("cabinet.overview", {"country": Game.me()})
	for o in r.result.get("offices", []) if r.ok else []:
		var p: Variant = o.get("person", o.get("holder"))
		if p is Dictionary and str(p.get("id", "")) != "":
			return str(p.id)
	for i in 4000:
		var x: Dictionary = await Net.ask("action.preview", {"action": "people.talk", "params": {"person": "person:%d" % i, "text": "?"}})
		if x.ok:
			return "person:%d" % i
	return ""

func _run() -> void:
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": I18n.lang, "turn_months": 1, "seed": 7, "name": "Asking"}))
	var a := Asking.talk
	var who := await _person()
	Game.open_panel.emit("talk", {"person": who})
	await _until(func() -> bool: return _shown("Talk") != null and _shown("Talk")._name != "")
	var t: Talk = _shown("Talk")
	t._input.text = "Jak idzie praca?"
	_gap = 0
	t._say()
	var first := await _until(func() -> bool: return not a.parts.is_empty() or not a.running)
	await _shot("asking_talk")
	var heard: bool = a.running and not a.parts.is_empty()
	var rest := await _until(func() -> bool: return not a.running)
	_say("the words of an answer show before it is whole", heard, "first after %d ms, whole after %d ms, longest pause of the screen %d ms" % [first, first + rest, _gap])
	await get_tree().create_timer(1.0).timeout
	_say("the answer stays on the page", _shown("Talk") != null and not _shown("Talk")._send.disabled and _shown("AskingLine") == null)
	t = _shown("Talk")
	t._input.text = "Co trzeba zmienić?"
	t._say()
	await _until(func() -> bool: return not a.parts.is_empty() or not a.running)
	a.stop()
	var halt := await _until(func() -> bool: return not a.running)
	await get_tree().create_timer(1.0).timeout
	_say("a stopped talk gives the words back", halt >= 0 and _typed() == "Co trzeba zmienić?" and _shown("AskingLine") == null, "%d ms" % halt)
	t = _shown("Talk")
	t._say()
	await get_tree().process_frame
	_ui.close_modal()
	await get_tree().create_timer(0.3).timeout
	Game.open_panel.emit("talk", {"person": who})
	await _until(func() -> bool: return _shown("AskingLine") != null or not a.running)
	_say("a page opened again goes on hearing", _shown("AskingLine") != null)
	_ui.close_modal()
	var said := [""]
	var hear := func(s: String, _b: bool) -> void: said[0] = s
	Game.notice.connect(hear)
	await _until(func() -> bool: return not a.running)
	await get_tree().create_timer(0.3).timeout
	_say("an answer to a closed page is announced", said[0].begins_with(Kit.t("asking.talk.ready", {"name": ""})), said[0])
	var l := Asking.law
	var text := "Obniżyć VAT o 1 punkt. Podnieść podatek VAT na koniec roku."
	Game.open_panel.emit("law", {"tab": "new_law", "text": text})
	first = await _until(func() -> bool: return not l.parts.is_empty() or (not l.running and not l.kept.is_empty()))
	await _shot("asking_law")
	_say("the steps of a law show", l.running and _shown("AskingLine") != null, "%s after %d ms, %d changes" % [l.step, first, l.parts.size()])
	said[0] = ""
	var date := Game.date()
	var reading := l.running
	Game.open_panel.emit("economy", {})
	await Watch.turn()
	await _until(func() -> bool: return not l.running and not l.kept.is_empty())
	await get_tree().create_timer(0.3).timeout
	_say("a turn was played while a law was read, and the law was announced", reading and Game.date() > date and not l.kept.get("shown", false), said[0])
	Game.open_panel.emit("law", {"tab": "new_law"})
	await _until(func() -> bool: return l.kept.get("shown", false))
	await get_tree().create_timer(2.0).timeout
	_say("the law waits on its page", _shown("LawVote") != null, str(l.kept.get("title", "")))
	await _shot("asking_law_ready")
	Game.open_panel.emit("settings", {"tab": "models"})
	await get_tree().create_timer(2.0).timeout
	for n: ScrollContainer in get_tree().root.find_children("*", "ScrollContainer", true, false):
		if n.is_visible_in_tree():
			n.scroll_vertical = 660
	await _shot("asking_models")
	print("wrong: %d" % _bad)
	Watch.finish(get_tree(), _bad)
