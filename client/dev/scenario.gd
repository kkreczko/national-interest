extends Node

const Watch := preload("res://dev/watch.gd")
var bad := 0

func _ready() -> void:
	Watch.start()
	add_child(load("res://ui/ui.tscn").instantiate())
	Game.defs_ready.connect(_run)
	Net.start_local()

func _say(what: String, fine: bool, more := "") -> void:
	bad += 0 if fine else 1
	print("ok     " if fine else "WRONG  ", what, "" if fine else "  " + more)

func _sheets() -> Array:
	return get_tree().root.find_children("*", "ScenarioSheet", true, false).filter(func(x: Node) -> bool: return not x.is_queued_for_deletion())

func _run() -> void:
	var dir := ProjectSettings.globalize_path("res://").path_join("../target/trial")
	DirAccess.make_dir_recursive_absolute(dir)
	var list: Dictionary = await Net.ask("scenario.list")
	_say("the list has the library", list.ok and "intermarium" in str(list.result), str(list).left(200))
	await ScenarioList.edit(Draft.blank(2027), "")
	_say("an empty scenario opens an editor game", not Game.status.is_empty(), "")
	await Draft.ready()
	Draft.now.name = {"pl": "Próba", "en": "Trial"}
	Draft.recording = true
	var r: Dictionary = await Game.act("god.feeling", {"target": {"states": ["USA"]}, "mood": "fear", "strength": 0.5})
	print("       god.feeling ", str(r).left(160))
	r = await Game.act("nations.pledge", {"country": Draft.state("UKR"), "what": "no_troops"})
	print("       pledge ", str(r).left(160))
	_say("recording keeps what was done", Draft.now.steps.size() == 2, JSON.stringify(Draft.now.steps))
	print("       ", JSON.stringify(Draft.now.steps))
	Game.end_turn()
	await Game.turn_finished
	var before: int = Draft.now.steps.size()
	r = await Game.act("god.relations", {"target": {"states": ["RUS"]}, "with": "POL", "score": -80})
	_say("what is done later goes to the timeline", Draft.now.steps.size() == before and Draft.now.timeline.size() == 1, str(r).left(200) + JSON.stringify(Draft.now.timeline))
	Draft.recording = false
	var saved: Dictionary = await Net.ask("scenario.save", {"scenario": Draft.now, "replace": ""})
	_say("the draft is saved", saved.ok, str(saved).left(300))
	var checked: Dictionary = await Net.ask("scenario.check", {"scenario": Draft.now, "lang": I18n.lang})
	_say("the recorded scenario passes the checker", checked.ok and checked.result.ok, str(checked).left(600))
	var shared: Dictionary = await Net.ask("scenario.share", {"scenario": Draft.now})
	_say("a code is made", shared.ok, str(shared).left(200))
	await ScenarioShare._receive(str(shared.result.code))
	await get_tree().create_timer(0.5).timeout
	_say("a pasted code opens the card", _sheets().size() == 1, str(_sheets().size()))
	get_tree().call_group("ui", "close_modal")
	var path := dir.path_join("trial.json")
	var f := FileAccess.open(path, FileAccess.WRITE)
	f.store_string(str(shared.result.text))
	f.close()
	get_window().files_dropped.emit(PackedStringArray([path]))
	await get_tree().create_timer(1.0).timeout
	_say("a file dropped on the window opens the card", _sheets().size() >= 1, str(_sheets().size()))
	f = FileAccess.open(path, FileAccess.WRITE)
	f.store_string(str(shared.result.text).replace("\"format\": 1", "\"format\": 9"))
	f.close()
	var said := [""]
	var listen := func(t: String, _wrong: bool) -> void: said[0] = t
	Game.notice.connect(listen)
	await ScenarioShare.take(path)
	_say("a file of a newer format is refused", "9" in said[0] or "newer" in said[0] or "nowsz" in said[0], said[0])
	print("       ", said[0])
	var gone: Dictionary = await Net.ask("scenario.remove", {"id": saved.result.id}) if saved.ok else {"ok": false}
	_say("the saved scenario can be removed", gone.ok, str(gone).left(200))
	print("wrong: ", bad)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), bad)
