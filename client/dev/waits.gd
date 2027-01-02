extends "res://dev/hitch.gd"

const SAID := "Jak pan ocenia nasze finanse?"
const LAW := "Obniżyć VAT o 1 punkt"
const ANSWER := "odpowiem wprost"
const PATIENCE := 150

var _bad := 0
var _heard: Array = []
var _open := {}

func _run() -> void:
	Game.notice.connect(func(words: String, bad: bool) -> void:
		_heard.append(words)
		print("MESSAGE ", "WRONG " if bad else "", words))
	Net.answered.connect(func(method: String, _size: int, waited: int, _read: int, _used: int) -> void:
		if method in ["talk.send", "law.translate", "why.ask", "speech.read", "scenario.draft"]:
			_open.erase(method)
			print("ANSWERED %s after %.1f s, %s" % [method, waited / 1000000.0, _label]))
	_begin("start a game")
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": "pl", "turn_months": 1, "seed": 7, "name": "Waits"}))
	if not _map.ready_now:
		await _map.loaded
	await _stay(3.0)
	_shut()
	await _talk()
	await _law()
	await _asked("cabinet", "ask", "AskBox", "why.ask", "_ask")
	await _asked("cabinet", "speech", "SpeechBox", "speech.read", "_read")
	await _asked("premise", "", "PremiseForm", "scenario.draft", "_ask")
	_label = ""
	_say()
	print("wrong: %d" % _bad)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), _bad)

func _shot(name: String) -> void:
	if OS.has_environment("NI_SHOTS"):
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(OS.get_environment("NI_SHOTS").path_join(name + ".png"))

func _check(right: bool, what: String) -> void:
	print("right  " if right else "WRONG  ", what)
	_bad += 0 if right else 1

func _words() -> String:
	var out := PackedStringArray()
	for c in get_tree().root.find_children("*", "", true, false):
		if c is CanvasItem and c.is_visible_in_tree() and not c.is_queued_for_deletion() and (c is Label or c is TextEdit):
			out.append(c.text)
	return "\n".join(out)

func _sees(words: String) -> bool:
	return _words().contains(words)

func _ticks() -> bool:
	var seen := {}
	for i in 5:
		var l: AskingLine = _find("AskingLine")
		if l != null:
			seen[l._words.text] = true
		await _stay(0.5)
	return seen.size() > 1

func _find(kind: String) -> Node:
	for c in get_tree().root.find_children("*", "", true, false):
		if c.get_script() != null and c.get_script().get_global_name() == kind and c.is_visible_in_tree() and not c.is_queued_for_deletion():
			return c
	return null

func _esc() -> void:
	for on in [true, false]:
		var e := InputEventKey.new()
		e.keycode = KEY_ESCAPE
		e.physical_keycode = KEY_ESCAPE
		e.pressed = on
		get_viewport().push_input(e, true)
	await _stay(0.3)

func _elsewhere(of: String) -> void:
	for x: Array in [["economy", "market"], ["foreign", "relations"]]:
		_begin("%s waits, open %s" % [of, x[1]])
		Game.open_panel.emit(x[0], {"tab": x[1]})
		var took := await _whole(x[0])
		_check(took >= 0.0 and took < 1500.0, "%s opens while %s waits: %d ms" % [x[1], of, int(took)])
	_begin(of + " waits, hover and drag")
	await _hover()
	await _drag()
	_begin(of + " waits, a turn")
	await Watch.turn()
	await _stay(2.0)

func _answer(method: String) -> void:
	var until := Time.get_ticks_msec() + PATIENCE * 1000
	while _open.has(method) and Time.get_ticks_msec() < until:
		await get_tree().process_frame
	_check(not _open.has(method), "the answer came: " + method)
	await _stay(2.0)

func _speak(person: String, lay := false) -> void:
	Game.open_panel.emit("talk", {"person": person})
	await _stay(1.5)
	var t: Talk = _find("Talk")
	t._input.text = SAID
	if lay and not t._things.is_empty():
		t._lay(str(t._things[0].id), true)
	_open["talk.send"] = true
	t._say()
	await _stay(0.5)

func _talk() -> void:
	var person := "person:%d" % await _minister()
	_begin("talk waits, its window open")
	await _speak(person)
	_check(await _ticks(), "the talk shows how long it waits")
	await _stay(1.5)
	await _shot("wait_talk")
	var t: Talk = _find("Talk")
	for i in 20:
		_wheel(t.get_global_rect().get_center(), MOUSE_BUTTON_WHEEL_DOWN if i < 10 else MOUSE_BUTTON_WHEEL_UP)
		await get_tree().process_frame
	await _esc()
	_check(_find("Talk") == null, "the window of a waiting talk closes")
	await _elsewhere("talk")
	_shut()
	_check(_open.has("talk.send"), "the talk still waits here")
	_begin("talk waits, opened again")
	Game.open_panel.emit("talk", {"person": person})
	await _stay(1.5)
	_check(_sees(SAID) and _find("AskingLine") != null, "a talk opened again shows what was said and that it waits")
	_check((_find("Talk") as Talk)._send.disabled, "a talk opened again cannot be sent twice")
	_shut()
	_heard.clear()
	_begin("talk answered elsewhere")
	await _answer("talk.send")
	_check(not _heard.is_empty(), "an answer nobody watched is announced")
	Game.open_panel.emit("talk", {"person": person})
	await _stay(1.5)
	_check(_sees(ANSWER), "the answer stands in the talk")
	_shut()
	_begin("talk answered during a turn")
	await _speak(person, true)
	var things: int = (_find("Talk") as Talk)._things.size()
	_shut()
	while _open.has("talk.send"):
		await Watch.turn()
		await get_tree().process_frame
	await _stay(2.0)
	var r: Dictionary = await Net.ask("people.conversation", {"person": person, "country": Game.me()})
	var kept: Array = r.result.lines.filter(func(l: Dictionary) -> bool: return not l.player and str(l.text).contains(ANSWER)) if r.ok else []
	_check(kept.size() >= 2, "an answer that came during a turn is kept: %d" % kept.size())
	_check(things == 0 or r.result.lines.any(func(l: Dictionary) -> bool: return not l.get("laid", []).is_empty()), "what was laid on the table came with it, of %d things" % things)
	_shut()

func _minister() -> int:
	var r: Dictionary = await Net.ask("politics.government", {"country": Game.me()})
	for m: Dictionary in r.result.get("ministers", r.result.get("offices", [])):
		for k in ["person", "holder"]:
			if m.get(k) is Dictionary and str(m[k].get("ref", "")).begins_with("person:"):
				return int(str(m[k].ref).get_slice(":", 1))
	return await _leader()

func _law() -> void:
	_begin("law waits, its page open")
	Game.open_panel.emit("law", {"tab": "new_law"})
	await _whole("law")
	_write()
	await _stay(0.5)
	_check(await _ticks(), "the law shows how long it waits")
	await _stay(1.5)
	await _shot("wait_law")
	await _elsewhere("law")
	_check(_open.has("law.translate"), "the law still waits here")
	_begin("law waits, its page opened again")
	Game.open_panel.emit("law", {"tab": "new_law"})
	await _whole("law")
	await _stay(0.5)
	_check(_sees(LAW) and _find("AskingLine") != null, "the page of a law opened again shows its words and that it waits")
	Game.open_panel.emit("economy", {"tab": "market"})
	_heard.clear()
	_begin("law answered elsewhere")
	await _answer("law.translate")
	_check(not _heard.is_empty(), "a reading nobody watched is announced")
	Game.open_panel.emit("law", {"tab": "new_law"})
	await _whole("law")
	await _stay(1.5)
	_check(_read(), "the reading stands on the page")
	_begin("law read over a turn, page open")
	_write()
	await _stay(0.5)
	await Watch.turn()
	await _stay(1.0)
	Game.open_panel.emit("law", {"tab": "new_law"})
	await _answer("law.translate")
	_check(_read(), "a turn over the page does not lose the reading")

func _asked(name: String, tab: String, kind: String, method: String, go: String) -> void:
	_begin(method + " waits")
	var here := func() -> void:
		Game.open_panel.emit(name, {"tab": tab})
		await _stay(2.0)
	await here.call()
	var form: Variant = _find(kind)
	if kind == "PremiseForm":
		form._write.text = LAW
		form._write.text_changed.emit()
	else:
		form.get("_input").text = Kit.t("ask.example.prices")
	_open[method] = true
	form.callv(go, [[]] if kind == "PremiseForm" else [])
	await _stay(0.5)
	_check(await _ticks(), method + " shows how long it waits")
	_shut()
	Game.open_panel.emit("economy", {"tab": "market"})
	await _stay(1.5)
	await here.call()
	_check(_find("AskingLine") != null, method + " opened again still shows the wait")
	_shut()
	Game.open_panel.emit("economy", {"tab": "market"})
	_heard.clear()
	await _answer(method)
	_check(not _heard.is_empty(), method + " answered elsewhere is announced")
	await here.call()
	_check(_find("AskingLine") == null and _find(kind) != null, method + " opened after the answer no longer waits")
	await _shot("answer_" + method.replace(".", "_"))
	_shut()

func _write() -> void:
	var p := _page()
	var text: TextEdit = p.find_children("*", "TextEdit", true, false)[0]
	text.text = LAW
	_open["law.translate"] = true
	p._interpret(LAW, p.body.get_children().filter(func(c: Node) -> bool: return c is VBoxContainer and not c.is_queued_for_deletion()).back())

func _read() -> bool:
	return _sees(Kit.t("ui.law.nothing")) or _find("LawVote") != null
