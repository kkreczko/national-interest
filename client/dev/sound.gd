extends Node

const Watch := preload("res://dev/watch.gd")
const TUNE := "res://assets/sound/state/toll.ogg"

var bad := 0

func _ready() -> void:
	Watch.start()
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

func _level(seconds: float) -> float:
	var tap := AudioEffectCapture.new()
	tap.buffer_length = seconds + 1.0
	var bus := AudioServer.get_bus_index("Music")
	AudioServer.add_bus_effect(bus, tap)
	await _wait(seconds)
	var sum := 0.0
	var all := tap.get_buffer(tap.get_frames_available())
	for v in all:
		sum += v.x * v.x + v.y * v.y
	AudioServer.remove_bus_effect(bus, AudioServer.get_bus_effect_count(bus) - 1)
	return 10.0 * log(sum / maxf(all.size(), 1) + 1e-9) / log(10.0)

func _facts(more := {}) -> Dictionary:
	return {"country": 1, "date": 24330, "turn": 3, "watching": false, "stability": 0.6, "wars": [], "crisis": false, "events": [], "homes": [0, 1, 2]}.merged(more, true)

func _war(more := {}) -> Dictionary:
	return {"attackers": [2], "defenders": [1], "since": 24300, "until": null, "score": 0.0, "front": [[1, 0.2]]}.merged(more, true)

func _moods() -> void:
	var at := func(key: String, ago := 1) -> Dictionary: return {"key": key, "date": 24330 - ago, "importance": 60}
	var cases := [
		["calm", _facts(), "calm", -1], ["low stability", _facts({"stability": 0.35}), "unease", -1], ["collapse", _facts({"stability": 0.12}), "crisis", -1],
		["a war at home", _facts({"wars": [_war()]}), "war", -1], ["a far war of others", _facts({"wars": [_war({"attackers": [2, 1], "defenders": [0], "front": [[0, 0.1]]})]}), "unease", -1],
		["an old far war of our own", _facts({"wars": [_war({"attackers": [1], "defenders": [2], "since": 24000, "front": [[2, 0.5]]})]}), "unease", -1],
		["the crisis staff over a war", _facts({"wars": [_war()], "crisis": true}), "crisis", -1], ["a crash", _facts({"events": [at.call("market.crash")]}), "crisis", -1], ["an old crash", _facts({"events": [at.call("market.crash", 9)]}), "calm", -1],
		["a leader dies in a war", _facts({"wars": [_war()], "events": [at.call("politics.leader_died")]}), "mourning", -1], ["a lost war", _facts({"wars": [_war({"until": 24329, "score": 60.0})]}), "mourning", -1],
		["a won war", _facts({"wars": [_war({"until": 24329, "score": -60.0})]}), "relief", -1], ["after a crisis", _facts(), "relief", 24333], ["long after a crisis", _facts(), "calm", 24329], ["a wave of protests", _facts({"events": [at.call("protest_wave")]}), "unease", -1]]
	for x in cases:
		var got := MusicDirector.judge(x[1], "calm", x[3])
		_say("music: %s is %s" % [x[0], x[2]], got.mood == x[2], str(got))
		for l in ["pl", "en"]:
			_say("a reason for %s" % got.why, I18n._texts[l].has("music.why." + got.why)) if not I18n._texts[l].has("music.why." + got.why) else null
	_say("unease holds near the edge", MusicDirector.judge(_facts({"stability": 0.45}), "unease", -1).mood == "unease" and MusicDirector.judge(_facts({"stability": 0.45}), "calm", -1).mood == "calm")
	var known := I18n.event_keys()
	for list in [MusicDirector.GRIEF, MusicDirector.SHOCK, MusicDirector.WORRY, MusicDirector.GLAD]:
		var lost := _names(list.map(func(k: String) -> Array: return [k]), known)
		_say("the director knows its events", lost.is_empty(), str(lost))

func _tunes() -> void:
	var m := Sound.music
	_say("a piece for every mood", MusicDirector.MOODS.all(func(k: String) -> bool: return m.clips.any(func(c: Dictionary) -> bool: return c.mood == k)))
	_say("titles in both languages", m.pieces.all(func(p: Dictionary) -> bool: return I18n._texts.pl.has("music.title." + p.file) and I18n._texts.en["music.title." + p.file] == p.title))
	_say("the menu plays", m.mood == "menu" and m.playing().get("mood", "") == "menu")
	var before: float = await _level(3.0)
	_say("the menu music is heard at %.1f dB" % before, before > -45.0 and before < -15.0)
	_say("urgent moods come sooner", m.ready_for("calm", "war", 10.0) and not m.ready_for("war", "calm", 10.0) and not m.ready_for("calm", "war", 2.0))
	m._player.stop()
	m.set_process(false)
	await _joins()
	m._start("menu")
	await _wait(1.0)
	m._start("war")
	var low := 0.0
	var seen := []
	for i in 14:
		low = minf(low, await _level(1.0))
		seen.append(m.playing().get("mood", ""))
	_say("a crossfade reaches the war", seen[-1] == "war", str(seen))
	_say("no hole in the crossfade (%.1f dB at the quietest)" % low, low > -45.0)
	m.set_process(true)
	m.preview("relief")
	await _wait(0.5)
	_say("a preview plays", m.playing().get("mood", "") == "relief")
	m.stop_preview()
	var folder := MusicDirector.FOLDER.path_join("calm")
	for name in ["b.ogg", "a.ogg"]:
		var f := FileAccess.open(folder.path_join(name), FileAccess.WRITE)
		f.store_buffer(FileAccess.get_file_as_bytes(TUNE))
		f.close()
	m._gather()
	var mine: Array = m.clips.filter(func(c: Dictionary) -> bool: return c.mood == "calm")
	_say("the player's own files replace the piece in the order of names", mine.map(func(c: Dictionary) -> String: return c.title) == ["a", "b"], str(mine))
	if mine.size() == 2:
		m.preview("calm")
		await _wait(mine[0].stream.get_length() + 1.0)
		_say("the next file follows", m.playing().get("title", "") == "b", str(m.playing()))
		m.stop_preview()
	DirAccess.remove_absolute(folder.path_join("b.ogg"))
	m._gather()
	m.preview("calm")
	await _wait(8.5)
	var again: float = await _level(1.0)
	_say("a single file goes round (%.1f dB)" % again, again > -60.0)
	m.stop_preview()
	for name in ["a.ogg"]:
		DirAccess.remove_absolute(folder.path_join(name))
	m._gather()
	_say("the game's piece is back", m.clips.any(func(c: Dictionary) -> bool: return c.mood == "calm" and not c.own))

func _joins() -> void:
	for p in Sound.music.pieces:
		var player := AudioStreamPlayer.new()
		player.stream = load("res://assets/music/%s/%s.ogg" % [p.mood, p.file])
		player.bus = "Music"
		add_child(player)
		var tap := AudioEffectCapture.new()
		tap.buffer_length = 5.0
		var bus := AudioServer.get_bus_index("Music")
		player.play(float(p.seconds) - 1.5)
		AudioServer.add_bus_effect(bus, tap)
		await _wait(3.0)
		AudioServer.remove_bus_effect(bus, AudioServer.get_bus_effect_count(bus) - 1)
		var all := tap.get_buffer(tap.get_frames_available())
		var step := 0.0
		var gap := 0
		var longest := 0
		var steps := []
		for i in range(9600, all.size()):
			step = absf(all[i].x - all[i - 1].x)
			steps.append(step)
			gap = gap + 1 if absf(all[i].x) < 0.00001 else 0
			longest = maxi(longest, gap)
		steps.sort()
		_say("%s goes round, back at %.1f s, largest step %.4f, usual %.4f, longest silence %d samples" % [p.file, player.get_playback_position(), steps[-1], steps[int(steps.size() * 0.99)], longest], player.playing and player.get_playback_position() < 3.0 and steps[-1] < 4.0 * steps[int(steps.size() * 0.99)] and longest < 200)
		player.queue_free()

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
	var known := func(k: String) -> bool: return cues.keys().any(func(c: String) -> bool: return c.begins_with(k)) if k.ends_with(".") else cues.has(k)
	_say("scripts call known cues (%d)" % used.size(), used.keys().all(known), str(used.keys().filter(func(k: String) -> bool: return not known.call(k))))
	var kinds: Array = I18n._texts.en.keys().filter(func(k: String) -> bool: return k.begins_with("call.class.") and k.count(".") == 2).map(func(k: String) -> String: return Sound.matter(k.get_slice(".", 2)))
	_say("every kind of matter has its cue (%d)" % kinds.size(), kinds.size() > 10 and kinds.all(func(k: String) -> bool: return cues.has(k)), str(kinds.filter(func(k: String) -> bool: return not cues.has(k))))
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

	_moods()
	await _tunes()
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": I18n.lang, "turn_months": 3, "seed": 7, "name": "Sound"}))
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
	if Game.busy:
		await Watch.within(Game.turn_finished, Watch.TURN, "the turn did not end")
	else:
		await Watch.halt("the turn did not start")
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
	print("       mood ", Sound.music.mood, " because ", Sound.music.why)
	_say("the mood follows the game", Sound.music.mood != "menu" and Sound.music.mood != "")
	print("played ", JSON.stringify(Sound.played))
	print("wrong: ", bad)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), bad)
