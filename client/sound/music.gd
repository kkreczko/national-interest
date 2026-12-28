class_name MusicDirector
extends Node

signal changed
const MOODS := ["menu", "calm", "unease", "crisis", "war", "mourning", "relief"]
const FOLDER := "user://music"
const KINDS := ["ogg", "mp3", "wav"]
const HOLD := 45.0
const URGENT := 8.0
const LOOK := 1.5
const PREVIEW := 30.0
const WEIGHT := {"menu": 0, "calm": 1, "unease": 2, "relief": 2, "crisis": 3, "war": 3, "mourning": 4}
const GRIEF := ["politics.leader_died", "politics.ruler_died", "politics.monarch_died", "people.leader_murdered", "military.annexed", "nuke_strike"]
const SHOCK := ["market.crash", "bank_crisis", "default", "inflation_crisis", "hyperinflation", "politics.coup", "politics.coup_failed", "politics.revolution", "military.nuclear_alert", "plague.overload", "hunger.famine", "politics.government_fall"]
const WORRY := ["protest_wave", "riots*", "strike_wave", "uprising*", "conflict.began", "conflict.terror", "ultimatum", "currency_fall", "housing_crash", "plague.known", "plague.alarm", "crypto_crash"]
const GLAD := ["peace", "conflict.accord", "conflict.settled", "plague.over", "stabilisation"]
const LOW := 0.42
const LOW_OUT := 0.48
const DEEP := 0.22
const DEEP_OUT := 0.28

var mood := ""
var why := ""
var clip := -1
var pieces: Array = []
var clips: Array = []
var _player := AudioStreamPlayer.new()
var _held := 0.0
var _want := ""
var _want_why := ""
var _asking := false
var _stale := true
var _pause := 0.0
var _preview := 0.0
var _preview_mood := ""
var _relief := -1
var _found := ""

func _ready() -> void:
	pieces = JSON.parse_string(FileAccess.get_file_as_string("res://sound/pieces.json"))
	for m in MOODS:
		DirAccess.make_dir_recursive_absolute(FOLDER.path_join(m))
	_player.bus = "Music"
	add_child(_player)
	Game.refreshed.connect(func() -> void: _stale = true)
	Game.game_changed.connect(func() -> void:
		_stale = true
		_relief = -1
		_held = HOLD)
	_gather()
	_wish("menu", "menu")

func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_IN and _found != "" and _listing() != _found:
		_gather()

func own(m: String) -> Array:
	var out := []
	for f in DirAccess.get_files_at(FOLDER.path_join(m)):
		if f.get_extension().to_lower() in KINDS:
			out.append(FOLDER.path_join(m).path_join(f))
	out.sort()
	return out

func _listing() -> String:
	return str(MOODS.map(own))

func _open(path: String) -> AudioStream:
	match path.get_extension().to_lower():
		"ogg": return AudioStreamOggVorbis.load_from_file(path)
		"mp3": return AudioStreamMP3.load_from_file(path)
		"wav": return AudioStreamWAV.load_from_file(path)
	return null

func _gather() -> void:
	_found = _listing()
	clips = []
	for m in MOODS:
		var mine := []
		for path in own(m):
			var s := _open(path)
			if s != null and s.get_length() > 1.0:
				mine.append({"mood": m, "title": path.get_file().get_basename(), "stream": s, "own": true})
		if mine.is_empty():
			for p in pieces.filter(func(x: Dictionary) -> bool: return x.mood == m):
				var at := "res://assets/music/%s/%s.ogg" % [m, p.file]
				if ResourceLoader.exists(at):
					var s: AudioStreamOggVorbis = load(at)
					s.bpm = p.tempo
					s.beat_count = int(p.beats)
					s.bar_beats = int(p.meter)
					mine.append({"mood": m, "title": "", "file": p.file, "stream": s, "own": false})
		for i in mine.size():
			mine[i].next = clips.size() + (i + 1) % mine.size()
			mine[i].alone = mine.size() == 1
			if mine[i].stream is AudioStreamWAV:
				mine[i].stream.loop_mode = AudioStreamWAV.LOOP_FORWARD if mine[i].alone else AudioStreamWAV.LOOP_DISABLED
				mine[i].stream.loop_end = int(mine[i].stream.get_length() * mine[i].stream.mix_rate)
			else:
				mine[i].stream.loop = mine[i].alone
		clips.append_array(mine)
	var all := AudioStreamInteractive.new()
	all.clip_count = clips.size()
	for i in clips.size():
		all.set_clip_name(i, "%d" % i)
		all.set_clip_stream(i, clips[i].stream)
		if not clips[i].alone:
			all.set_clip_auto_advance(i, AudioStreamInteractive.AUTO_ADVANCE_ENABLED)
			all.set_clip_auto_advance_next_clip(i, clips[i].next)
	for i in clips.size():
		var measured: bool = not clips[i].own
		all.add_transition(i, AudioStreamInteractive.CLIP_ANY, AudioStreamInteractive.TRANSITION_FROM_TIME_NEXT_BAR if measured else AudioStreamInteractive.TRANSITION_FROM_TIME_IMMEDIATE, AudioStreamInteractive.TRANSITION_TO_TIME_START, AudioStreamInteractive.FADE_CROSS, 8.0)
	_player.stop()
	_player.stream = all
	clip = -1
	if mood != "":
		_start(mood)

func _start(m: String) -> void:
	var to := clips.find_custom(func(c: Dictionary) -> bool: return c.mood == m)
	if to < 0:
		return
	clip = to
	if _player.playing:
		_player.get_stream_playback().switch_to_clip(to)
	else:
		_player.stream.initial_clip = to
		_player.play()

func playing() -> Dictionary:
	if not _player.playing:
		return {}
	var i: int = _player.get_stream_playback().get_current_clip_index()
	return clips[i] if i >= 0 and i < clips.size() else {}

func line(reason := true) -> String:
	if clip < 0 or clip >= clips.size():
		return Kit.t("sound.now.nothing")
	var c: Dictionary = clips[clip]
	return Kit.t("music.line", {"mood": Kit.t("music.mood." + c.mood), "title": c.title if c.own else Kit.t("music.title." + c.file), "why": Kit.t("music.why." + why) if reason else ""}).strip_edges()

func _exit_tree() -> void:
	_player.stop()
	_player.stream = null
	clips.clear()

func preview(m: String) -> void:
	_preview_mood = m
	_preview = PREVIEW
	_player.stop()
	_start(m)
	changed.emit()

func stop_preview() -> void:
	if _preview_mood != "":
		_preview_mood = ""
		_preview = 0.0
		_start(mood)
		changed.emit()

func previewing() -> String:
	return _preview_mood

func _wish(m: String, reason: String) -> void:
	_want = m
	_want_why = reason

func _process(dt: float) -> void:
	if _preview > 0.0:
		_preview -= dt
		if _preview <= 0.0:
			stop_preview()
		return
	_held += dt
	_pause -= dt
	if _stale and _pause <= 0.0 and not _asking:
		_stale = false
		_pause = LOOK
		_ask()
	if _want == mood:
		why = _want_why
	elif _want != "" and ready_for(mood, _want, _held):
		mood = _want
		why = _want_why
		_held = 0.0
		_start(mood)
		changed.emit()

func ready_for(from: String, to: String, held: float) -> bool:
	if from in ["", "menu"] or to == "menu":
		return true
	return held >= (URGENT if WEIGHT[to] > WEIGHT[from] else HOLD)

func _ask() -> void:
	if not Game.has_game():
		_wish("menu", "menu")
		return
	_asking = true
	var facts := await _facts()
	_asking = false
	if facts.is_empty():
		return
	var out := judge(facts, mood, _relief)
	_relief = out.relief
	_wish(out.mood, out.why)

func _facts() -> Dictionary:
	var c := Game.me()
	var now := Game.date()
	var turn := 3
	for p in Game.status.meta.get("players", []):
		if int(p.id) == Game.player:
			turn = int(p.turn_months)
	var out := {"country": c, "date": now, "turn": maxi(turn, 1), "watching": Game.mode() != "play" and Game.focus < 0, "stability": 0.6, "wars": [], "crisis": false, "events": [], "homes": Game.owners}
	var q := {"since": now - maxi(turn, 3), "min": 35}
	if out.watching:
		q.min = 85
	else:
		q.country = c
	var events: Dictionary = await Net.ask("world.events", q)
	if not events.ok or not Game.has_game():
		return {}
	out.events = events.result
	if out.watching:
		return out
	var state: Dictionary = await Net.ask("world.country", {"country": c})
	var wars: Dictionary = await Net.ask("nations.wars", {"country": c})
	if not state.ok or not Game.has_game():
		return {}
	if state.result.politics.get("stability") != null:
		out.stability = float(state.result.politics.stability)
	if wars.ok:
		out.wars = wars.result.filter(func(w: Dictionary) -> bool: return _side(w, c) >= 0)
	if Game.mode() == "play":
		var room: Dictionary = await Net.ask("crisis.current", {"country": c})
		out.crisis = room.ok and room.result.get("open") != null
	return out

static func _side(w: Dictionary, c: int) -> int:
	for x in w.attackers:
		if int(x) == c:
			return 0
	for x in w.defenders:
		if int(x) == c:
			return 1
	return -1

static func _any(events: Array, keys: Array) -> String:
	for e in events:
		for k in keys:
			if str(e.key).match(k):
				return str(e.key)
	return ""

static func judge(f: Dictionary, now: String, relief: int) -> Dictionary:
	var fresh: Array = f.events.filter(func(e: Dictionary) -> bool: return int(f.date) - int(e.date) <= int(f.turn))
	var out := {"mood": "calm", "why": "calm", "relief": relief}
	if f.watching:
		if _any(fresh, ["nuke_strike", "war_declared"]) != "":
			out.mood = "unease"
			out.why = "world"
		return out
	var near := false
	var far := false
	var lost := false
	var ended := false
	for w in f.wars:
		var side := _side(w, int(f.country))
		var ahead := float(w.score) * (1.0 if side == 0 else -1.0)
		if w.until != null:
			if int(f.date) - int(w.until) <= int(f.turn):
				lost = lost or ahead <= -25.0
				ended = true
			continue
		var home: bool = w.front.any(func(x: Array) -> bool: return int(x[0]) < f.homes.size() and int(f.homes[int(x[0])]) == int(f.country))
		var leads: bool = int((w.attackers if side == 0 else w.defenders)[0]) == int(f.country)
		if home or leads and int(f.date) - int(w.since) <= 36:
			near = true
		else:
			far = true
	var grief := _any(fresh, GRIEF)
	var shock := _any(fresh, SHOCK)
	var shaky: float = f.stability
	if grief != "" or lost:
		out.mood = "mourning"
		out.why = "defeat" if grief == "" else "death" if grief.contains("died") or grief.contains("murdered") else "disaster"
	elif f.crisis:
		out.mood = "crisis"
		out.why = "staff"
	elif near:
		out.mood = "war"
		out.why = "war"
	elif shock != "" or shaky < (DEEP_OUT if now == "crisis" else DEEP):
		out.mood = "crisis"
		out.why = "shock" if shock != "" else "collapse"
	if out.mood != "calm":
		out.relief = int(f.date) + 2 * int(f.turn)
		return out
	var good := ended or _any(fresh, GLAD) != ""
	if (relief >= int(f.date) or good) and shaky >= DEEP_OUT:
		out.mood = "relief"
		out.why = "peace" if ended else "over"
		out.relief = maxi(relief, int(f.date))
	elif far:
		out.mood = "unease"
		out.why = "far_war"
	elif shaky < (LOW_OUT if now == "unease" else LOW):
		out.mood = "unease"
		out.why = "shaky"
	elif _any(fresh, WORRY) != "":
		out.mood = "unease"
		out.why = "worry"
	return out
