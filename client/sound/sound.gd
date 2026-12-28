extends Node

signal finished(cue: String)
const BUSES := ["Master", "Music", "Effects", "Interface", "Ambience"]
const DEFAULTS := {"Master": 1.0, "Music": 0.8, "Effects": 0.9, "Interface": 0.8, "Ambience": 0.7}
const FRESH := 0.12
const LOUD_NEWS := 35.0
const AUTO_NEWS := 60.0
const NEWS_GAP := 20.0
const DUCK := 0.55
const DUCK_RANK := 9

var table := {}
var volume := {}
var hush := true
var played := {}
var trial := {}
var _players := {}
var _asked := []
var _last := {}
var _moved := -10.0
var _away := false
var _presence := 1.0
var _height := 0.0
var _land := false
var _date := -1
var _event := -1
var _news := -100.0
var _entry := 0
var _quiet_until := 0.0
var _duck := 1.0
var music: MusicDirector

func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	table = JSON.parse_string(FileAccess.get_file_as_string("res://sound/cues.json"))
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	for bus in BUSES:
		if AudioServer.get_bus_index(bus) < 0:
			AudioServer.add_bus()
			AudioServer.set_bus_name(AudioServer.bus_count - 1, bus)
			AudioServer.set_bus_send(AudioServer.bus_count - 1, "Master")
		volume[bus] = clampf(float(cfg.get_value("sound", bus.to_lower(), DEFAULTS[bus])), 0.0, 1.0)
	hush = cfg.get_value("sound", "hush", true)
	_apply()
	if OS.has_environment("NI_SHOTS"):
		AudioServer.set_bus_mute(0, true)
	get_tree().node_added.connect(_wire)
	music = MusicDirector.new()
	add_child(music)
	Game.selected.connect(func(e: String) -> void:
		if e != "":
			play("map.select"))
	Game.layer_changed.connect(func(_l: String, _a: Dictionary) -> void: play("map.layer"))
	Game.open_panel.connect(func(n: String, _a: Dictionary) -> void: play(table.panels.get(n, "ui.open")))
	Game.notice.connect(func(s: String, bad: bool) -> void:
		if s != "":
			play("ui.refuse" if bad else "ui.confirm"))
	Game.turn_progress.connect(func(done: int, total: int) -> void:
		if done < total and not Game.status.get("auto", false):
			play("turn.month"))
	Game.game_changed.connect(func() -> void:
		_entry += 1
		_date = -1)
	Game.refreshed.connect(_listen)
	Net.lost.connect(func(_r: String) -> void: play("ui.error"))
	Net.pushed.connect(func(kind: String, _d: Variant) -> void:
		if kind == "error":
			play("ui.error"))

func matter(kind: String) -> String:
	return "matter." + ("coalition" if kind == "opposition" else kind)

func play(cue: String) -> void:
	if not table.cues.has(cue):
		return
	if _asked.is_empty():
		_flush.call_deferred()
	_asked.append(cue)

func _flush() -> void:
	var best := ""
	for cue in _asked:
		if best == "" or table.cues[cue].rank > table.cues[best].rank:
			best = cue
	_asked.clear()
	var now := Time.get_ticks_msec() / 1000.0
	if now - float(_last.get(best, -100.0)) >= table.cues[best].gap:
		strike(best)

func strike(cue: String) -> float:
	var p := _player(cue)
	if p == null:
		return 0.0
	_last[cue] = Time.get_ticks_msec() / 1000.0
	played[cue] = int(played.get(cue, 0)) + 1
	p.play()
	if table.cues[cue].bus == "Effects" and table.cues[cue].rank >= DUCK_RANK:
		_quiet_until = maxf(_quiet_until, _last[cue] + minf(length(cue), 4.0))
	return length(cue)

func done(action: String, fine: bool) -> void:
	play(_match(table.actions, action, "ui.confirm") if fine else "ui.refuse")

func mark(b: BaseButton, cue: String) -> BaseButton:
	b.set_meta("cue", cue)
	return b

func stop() -> void:
	for cue in _players:
		if _players[cue] != null and not table.cues[cue].has("loop"):
			_players[cue].stop()

func files(cue: String) -> Array:
	var base := "res://assets/sound/" + cue.replace(".", "/")
	var n := int(table.cues[cue].files)
	return [base + ".ogg"] if n == 1 else range(1, n + 1).map(func(i: int) -> String: return "%s_%d.ogg" % [base, i])

func length(cue: String) -> float:
	var out := 0.0
	var p := _player(cue)
	if p != null:
		for i in p.stream.streams_count:
			out = maxf(out, p.stream.get_stream(i).get_length())
	return out

func _player(cue: String) -> AudioStreamPlayer:
	if _players.has(cue):
		return _players[cue]
	var x: Dictionary = table.cues[cue]
	var pool := AudioStreamRandomizer.new()
	pool.playback_mode = AudioStreamRandomizer.PLAYBACK_RANDOM_NO_REPEATS
	pool.random_pitch = x.pitch
	for f in files(cue):
		var s: AudioStream = load(f) if ResourceLoader.exists(f) else null
		if s is AudioStreamOggVorbis:
			s.loop = x.has("loop")
			pool.add_stream(-1, s)
	_players[cue] = null
	if pool.streams_count > 0:
		var p := AudioStreamPlayer.new()
		p.stream = pool
		p.bus = x.bus
		p.max_polyphony = 1 if x.has("loop") else 3
		p.finished.connect(func() -> void: finished.emit(cue))
		add_child(p)
		_players[cue] = p
	return _players[cue]

func set_volume(bus: String, v: float) -> void:
	volume[bus] = clampf(v, 0.0, 1.0)
	_apply()

func save() -> void:
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	for bus in BUSES:
		cfg.set_value("sound", bus.to_lower(), volume[bus])
	cfg.set_value("sound", "hush", hush)
	cfg.save(I18n.SETTINGS)

func _apply() -> void:
	for bus in BUSES:
		var v: float = volume[bus]
		AudioServer.set_bus_volume_linear(AudioServer.get_bus_index(bus), v * v * (_presence if bus == "Master" else _duck if bus == "Music" else 1.0))

func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT:
		_away = true
	elif what == NOTIFICATION_APPLICATION_FOCUS_IN:
		_away = false

func _exit_tree() -> void:
	for p in _players.values():
		if p != null:
			p.stop()
			p.stream = null

func _input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		_moved = Time.get_ticks_msec() / 1000.0

func _wire(n: Node) -> void:
	if n.has_meta("heard"):
		return
	if n is BaseButton:
		n.set_meta("heard", true)
		n.pressed.connect(_pressed.bind(n))
		n.mouse_entered.connect(_hovered.bind(n))
		if n is OptionButton:
			n.item_selected.connect(func(_i: int) -> void: play("ui.toggle"))
	elif n is ItemList:
		n.set_meta("heard", true)
		n.item_selected.connect(func(_i: int) -> void: play("ui.press"))

func _pressed(b: BaseButton) -> void:
	if b.has_meta("cue"):
		play(b.get_meta("cue"))
	elif b.toggle_mode:
		play("ui.tab" if b.button_group else "ui.toggle")
	else:
		play("ui.press")

func _hovered(b: BaseButton) -> void:
	if not b.disabled and Time.get_ticks_msec() / 1000.0 - _moved < FRESH:
		play("ui.hover")

func over(span: float, land: bool) -> void:
	_height = span
	_land = land

func beds() -> Dictionary:
	if not trial.is_empty():
		return {"ambience.wind": 1.0 if trial.has("ambience.wind") else 0.0, "ambience.town": 1.0 if trial.has("ambience.town") else 0.0}
	var shown := get_tree().get_nodes_in_group("map").any(func(m: Node) -> bool: return m is Node3D and m.can_process())
	if not shown or _height <= 0.0:
		return {"ambience.wind": 0.0, "ambience.town": 0.0}
	var near := 1.0 - smoothstep(40.0, 220.0, _height)
	return {"ambience.wind": lerpf(1.0, 0.55, near), "ambience.town": near if _land else 0.0}

func _process(dt: float) -> void:
	var goal := 0.0 if _away and hush else 1.0
	if _presence != goal:
		_presence = move_toward(_presence, goal, dt * 3.0)
		_apply()
	var low := DUCK if Time.get_ticks_msec() / 1000.0 < _quiet_until else 1.0
	if _duck != low:
		_duck = move_toward(_duck, low, dt * (3.0 if low < _duck else 0.7))
		_apply()
	var want := beds()
	for cue in want:
		if want[cue] <= 0.0 and _players.get(cue) == null:
			continue
		var p := _player(cue)
		if p == null:
			continue
		if not p.playing and want[cue] > 0.0:
			p.volume_linear = 0.0
			p.play()
		p.volume_linear = move_toward(p.volume_linear, want[cue], dt * 0.5)
		if p.volume_linear <= 0.0 and want[cue] <= 0.0:
			p.stop()

func _match(pairs: Array, key: String, other := "") -> String:
	for x in pairs:
		if key.match(x[0]):
			return x[1]
	return other

func _listen() -> void:
	if not Game.has_game() or Game.defs.is_empty():
		return
	var now := Game.date()
	var before := _date
	var entry := _entry
	_date = now
	var auto: bool = Game.status.get("auto", false)
	var mine := Game.mode() == "play" or Game.focus >= 0
	if not mine:
		return
	var r: Dictionary = await Net.ask("world.events", {"since": before if before >= 0 else now, "country": Game.me(), "min": AUTO_NEWS if auto else LOUD_NEWS})
	if not r.ok or entry != _entry:
		return
	var fresh: Array = r.result.filter(func(e: Dictionary) -> bool: return int(e.id) > _event)
	for e in r.result:
		_event = maxi(_event, int(e.id))
	if before >= 0 and now > before:
		_tell(choose(fresh, 1 if auto else 2), auto)

func choose(events: Array, most: int) -> Array:
	events.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.importance > b.importance)
	var out := []
	for e in events:
		var cue := _match(table.events, str(e.key))
		if cue != "" and not out.has(cue) and out.size() < most:
			out.append(cue)
	return out

func _tell(cues: Array, auto: bool) -> void:
	var now := Time.get_ticks_msec() / 1000.0
	if auto and now - _news < NEWS_GAP:
		return
	for cue in cues:
		_news = now
		await get_tree().create_timer(0.9).timeout
		play(cue)
		await get_tree().create_timer(minf(length(cue), 2.5)).timeout
