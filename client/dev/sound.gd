extends Node

var bad := 0

func _ready() -> void:
	add_child(load("res://ui/ui.tscn").instantiate())
	if OS.has_environment("NI_MAP"):
		add_child(load("res://map/map.tscn").instantiate())
	Game.defs_ready.connect(_run)
	Net.start_local()

func _say(what: String, fine: bool, more := "") -> void:
	bad += 0 if fine else 1
	print("ok     " if fine else "WRONG  ", what, "" if fine else "  " + more)

func _wait(s := 0.1) -> void:
	await get_tree().create_timer(s).timeout

func _heard(cue: String, f: Callable) -> void:
	await _wait(0.6)
	Sound._last.clear()
	var before := Sound.played.duplicate()
	await f.call()
	await _wait()
	var got := Sound.played.keys().filter(func(k: String) -> bool: return Sound.played[k] != before.get(k, 0))
	_say("%s sounds" % cue, cue in got, "heard " + str(got))

func _output(cue: String) -> float:
	var tap := AudioEffectCapture.new()
	tap.buffer_length = 2.0
	AudioServer.add_bus_effect(0, tap)
	Sound.strike(cue)
	await _wait(0.7)
	var top := 0.0
	for v in tap.get_buffer(tap.get_frames_available()):
		top = maxf(top, maxf(absf(v.x), absf(v.y)))
	AudioServer.remove_bus_effect(0, AudioServer.get_bus_effect_count(0) - 1)
	return top * (AudioServer.get_bus_volume_linear(0) if AudioServer.get_bus_volume_linear(0) < 1.0 else 1.0)

func _beds() -> void:
	for x in [[1200.0, true, 1.0, 0.0], [20.0, true, 0.55, 1.0], [20.0, false, 0.55, 0.0]]:
		Sound.over(x[0], x[1])
		var b: Dictionary = Sound.beds()
		_say("the ground at %d" % x[0], is_equal_approx(b["ambience.wind"], x[2]) and is_equal_approx(b["ambience.town"], x[3]), str(b))
	await _wait(1.0)
	_say("the wind blows", Sound._player("ambience.wind").playing)

func _names(pairs: Array, known: Array) -> Array:
	return pairs.map(func(x: Array) -> String: return x[0]).filter(func(p: String) -> bool: return not known.any(func(k: String) -> bool: return k.match(p)))

func _used(dir: String, out: Dictionary) -> void:
	for d in DirAccess.get_directories_at(dir):
		if not d.begins_with(".") and d != "dev":
			_used(dir.path_join(d), out)
	var re := RegEx.create_from_string("Sound\\.(?:play|strike)\\([^\\n\"]*\"([a-z.]+)\"")
	for f in DirAccess.get_files_at(dir):
		if f.ends_with(".gd"):
			for m in re.search_all(FileAccess.get_file_as_string(dir.path_join(f))):
				out[m.get_string(1)] = f

func _run() -> void:
	var cues: Dictionary = Sound.table.cues
	var listed := []
	for family in Sound.table.families:
		listed.append_array(Sound.table.families[family])
	_say("every cue is in one family", listed.size() == cues.size() and cues.keys().all(func(k: String) -> bool: return k in listed))
	for cue in cues:
		var gone := Sound.files(cue).filter(func(f: String) -> bool: return not ResourceLoader.exists(f))
		if not gone.is_empty() or Sound.length(cue) <= 0.0:
			_say(cue, false, "missing " + str(gone))
		for l in ["pl", "en"]:
			if not I18n._texts[l].has("cue." + cue):
				_say("text of " + cue, false, l)
	var used := {}
	_used("res://", used)
	_say("scripts call known cues (%d)" % used.size(), used.keys().all(func(k: String) -> bool: return cues.has(k)), str(used))
	for part in ["actions", "events"]:
		_say(part + " lead to known cues", Sound.table[part].all(func(x: Array) -> bool: return cues.has(x[1])))
	var acts: Array = Game.defs.actions.map(func(a: Dictionary) -> String: return a.id)
	_say("patterns of actions match", _names(Sound.table.actions, acts).is_empty(), str(_names(Sound.table.actions, acts)))
	_say("patterns of events match", _names(Sound.table.events, I18n.event_keys()).is_empty(), str(_names(Sound.table.events, I18n.event_keys())))
	_say("five buses", Sound.BUSES.all(func(b: String) -> bool: return AudioServer.get_bus_index(b) >= 0))

	var kept: float = Sound.volume.Music
	Sound.set_volume("Music", 0.5)
	_say("a slider moves its bus", is_equal_approx(AudioServer.get_bus_volume_linear(AudioServer.get_bus_index("Music")), 0.25))
	Sound.save()
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	_say("the volume is kept", is_equal_approx(cfg.get_value("sound", "music", 0.0), 0.5))
	Sound.set_volume("Music", kept)
	Sound.save()
	Sound.hush = true
	Sound.notification(NOTIFICATION_APPLICATION_FOCUS_OUT)
	await _wait(0.6)
	_say("silence without focus", AudioServer.get_bus_volume_linear(0) == 0.0)
	_say("nothing comes out without focus", await _output("state.stamp") < 0.0001)
	Sound.notification(NOTIFICATION_APPLICATION_FOCUS_IN)
	await _wait(0.6)
	_say("sound again with focus", AudioServer.get_bus_volume_linear(0) > 0.0)
	var loud: float = await _output("state.stamp")
	_say("a stamp comes out of the mixer at %.3f" % loud, loud > 0.05 and loud < 1.0)
	if OS.has_environment("NI_MAP"):
		await _beds()

	await Game.new_game({"mode": "play", "country": "POL", "lang": I18n.lang, "turn_months": 3, "seed": 7, "name": "Sound"})
	await _heard("ui.open", func() -> void: Game.open_panel.emit("economy", {}))
	await _heard("state.paper", func() -> void: Game.open_panel.emit("press", {}))
	await _heard("ui.refuse", func() -> void: Game.notice.emit("no", true))
	await _heard("map.select", func() -> void: Game.select("region:3"))
	await _heard("ui.press", func() -> void:
		var b := Kit.button("x", func() -> void: pass)
		add_child(b)
		b.pressed.emit()
		b.queue_free())
	await _heard("state.stamp", func() -> void: Sound.done("politics.decree", true))
	await _heard("turn.end", func() -> void: Game.end_turn())
	var months: int = Sound.played.get("turn.month", 0)
	await Game.turn_finished
	_say("months tick", Sound.played.get("turn.month", 0) > months or months > 0)
	_say("news is chosen by weight", Sound.choose([{"key": "politics.law_passed", "importance": 40}, {"key": "war_declared", "importance": 90}, {"key": "market.crash", "importance": 60}, {"key": "none", "importance": 99}], 2) == ["war.drums", "exchange.crash"])
	await _wait(6.0)
	Game.open_panel.emit("settings", {"tab": "audition"})
	await _wait(0.5)
	var test: Array = get_tree().root.find_children("*", "SoundAudition", true, false)
	_say("the sound test opens", test.size() == 1)
	for cue in cues:
		var n: int = Sound.played.get(cue, 0)
		test[0]._one(cue)
		await _wait(0.05)
		if not cues[cue].has("loop") and Sound.played.get(cue, 0) != n + 1:
			_say("audition of " + cue, false)
		elif cues[cue].has("loop") and not Sound._player(cue).playing:
			_say("audition of " + cue, false)
	test[0]._stop()
	print("played ", JSON.stringify(Sound.played))
	print("wrong: ", bad)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	get_tree().quit(1 if bad else 0)
