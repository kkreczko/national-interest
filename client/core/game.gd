extends Node

signal defs_ready
signal game_changed
signal refreshed
signal turn_progress(done: int, total: int)
signal answers_awaited(open: int)
signal turn_finished(stopped_by: int)
signal selected(entity: String)
signal open_panel(name: String, args: Dictionary)
signal pinned(spec: Dictionary)
signal layer_changed(layer: String, args: Dictionary)
signal notice(text: String, bad: bool)
signal focus_changed(country: int)
signal borders_changed
signal guide_switched

var defs := {}
var status := {}
var player := 0
var covered := 0.0
var clear := Rect2()
var veil := Rect2()
var busy := false
var awaited := 0
var selection := ""
var layer := "political"
var layer_args := {}
var brush: Object = null
var focus := -1
var owners: Array = []
var _borders := -1
var attended := false
var _played := 0.0
var _homes: Array = []

func _ready() -> void:
	Net.pushed.connect(_on_push)
	Net.connected.connect(_load_defs)

func _process(dt: float) -> void:
	if has_game() and (attended or get_window().has_focus()):
		_played += minf(dt, 1.0)

func played() -> float:
	var out := snappedf(_played, 0.1)
	_played = 0.0
	return out

func _load_defs() -> void:
	var r: Dictionary = await Net.ask("static.defs")
	if r.ok:
		defs = r.result
		_homes = defs.regions.map(func(x: Dictionary) -> String: return x.iso3)
		I18n.add(defs.texts)
		defs_ready.emit()

func era(year: int) -> void:
	if defs.is_empty() or int(defs.start) == year and owners.is_empty():
		return
	var r: Dictionary = await Net.ask("static.era", {"start": year})
	if r.ok:
		defs.start = r.result.start
		defs.countries = r.result.countries
		for i in _homes.size():
			defs.regions[i].iso3 = _homes[i]
		owners = []
		_borders = -1
		borders_changed.emit()

func _lands(force := false) -> void:
	var stamp := int(status.get("date", {}).get("borders", 0))
	if defs.is_empty() or stamp == _borders and not force:
		return
	var r: Dictionary = await Net.ask("world.lands")
	if not r.ok:
		return
	_borders = int(r.result.stamp)
	owners = r.result.owner
	defs.countries = r.result.countries
	for i in defs.regions.size():
		defs.regions[i].iso3 = defs.countries[int(owners[i])].iso3
	borders_changed.emit()

func alive(c: int) -> bool:
	return c >= 0 and c < defs.countries.size() and bool(defs.countries[c].get("alive", true))

func has_game() -> bool:
	return not status.is_empty()

func mode() -> String:
	return status.get("meta", {}).get("mode", "play")

func country() -> int:
	for p in status.get("meta", {}).get("players", []):
		if int(p.id) == player and p.country != null:
			return int(p.country)
	return -1

func me() -> int:
	var c := country()
	return c if c >= 0 and focus < 0 else maxi(focus, 0)

func set_focus(c: int) -> void:
	focus = c
	focus_changed.emit(c)

func sees(c: int) -> bool:
	return mode() != "play" or c == country()

func can_act() -> bool:
	return mode() != "observer"

func date() -> int:
	var d: Dictionary = status.get("date", {})
	return int(d.get("year", 2027)) * 12 + int(d.get("month", 1)) - 1

func country_name(i: int) -> String:
	return I18n.pick(defs.countries[i].name)

func region_name(i: int) -> String:
	return I18n.pick(defs.regions[i].name)

func action_def(id: String) -> Dictionary:
	for a in defs.get("actions", []):
		if a.id == id:
			return a
	return {}

func action_text(id: String, desc := false) -> String:
	return I18n.t("action." + id + (".desc" if desc else ""))

func new_game(params: Dictionary) -> Dictionary:
	return await _entered(await Net.ask("game.new", params))

func load_game(file: String) -> Dictionary:
	return await _entered(await Net.ask("game.load", {"file": file}))

func rewind(file: String) -> Dictionary:
	return await _entered(await Net.ask("game.rewind", {"file": file}))

func open_lesson(id: String) -> Dictionary:
	var r: Dictionary = await _entered(await Net.ask("lesson.open", {"id": id, "lang": I18n.lang}))
	if r.ok:
		open_panel.emit("lesson", {})
	return r

func free_lesson() -> Dictionary:
	return await _entered(await Net.ask("lesson.free"))

func _entered(r: Dictionary) -> Dictionary:
	if r.ok:
		_played = 0.0
		status = r.result
		busy = false
		focus = -1
		await era(int(status.meta.get("start", defs.get("start", 0))))
		await _lands(true)
		if str(status.meta.get("lang", I18n.lang)) != I18n.lang:
			await Net.ask("game.settings", {"lang": I18n.lang})
		select("")
		game_changed.emit()
		refreshed.emit()
	else:
		notice.emit(r.error, true)
	return r

func end_turn() -> void:
	if busy:
		return
	var r: Dictionary = await Net.ask("game.end_turn", {"played": played()})
	if r.ok:
		busy = r.result.started
		if busy:
			Sound.play("turn.end")
	else:
		notice.emit(r.error, true)

func set_auto(on: bool, delay_ms := -1) -> void:
	var p := {"on": on}
	if delay_ms >= 0:
		p.delay_ms = delay_ms
	var r: Dictionary = await Net.ask("game.auto", p)
	if not r.ok:
		notice.emit(r.error, true)
	await refresh()

func act(action: String, params: Dictionary, as_country := -1) -> Dictionary:
	var q := {"action": action, "params": params, "country": as_country if as_country >= 0 else me()}
	var r: Dictionary = await Net.ask("action.execute", q)
	Sound.done(action, r.ok)
	notice.emit(r.result.text if r.ok else r.error, not r.ok)
	if r.ok:
		Draft.record(r.result.get("step"))
		if action == "politics.address" and not Asking.speech.running:
			Asking.speech.kept = {}
		await refresh()
	return r

func refresh() -> void:
	var r: Dictionary = await Net.ask("game.status")
	if r.ok:
		status = r.result
		await _lands()
		refreshed.emit()

func select(entity: String) -> void:
	if entity != selection:
		selection = entity
		selected.emit(entity)

func show_layer(name: String, args := {}) -> void:
	layer = name
	layer_args = args
	layer_changed.emit(name, args)

func _on_push(kind: String, data: Variant) -> void:
	match kind:
		"turn":
			turn_progress.emit(int(data.done), int(data.total))
		"minds_wait":
			awaited = int(data.open)
			answers_awaited.emit(awaited)
		"turn_end":
			busy = false
			awaited = 0
			if data.get("auto", false) and _played >= 60.0:
				Net.ask("record.time", {"played": played()})
			await refresh()
			turn_finished.emit(int(data.stopped_by) if data.stopped_by != null else -1)
		"scenario":
			for x in data:
				var said: String = I18n.pick(x.note) if x.get("note") is Dictionary else ""
				notice.emit(said if said != "" else Kit.t("scenario.happened"), false)
		"minds":
			if data.budget:
				notice.emit(Kit.t("minds.budget"), true)
		"error":
			notice.emit(I18n.error(str(data)), true)
