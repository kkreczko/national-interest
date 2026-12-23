extends Node
## Stan partii po stronie klienta i wspólne sygnały. Mapa i panele rozmawiają tylko przez ten węzeł.

signal defs_ready
signal game_changed                       ## nowa lub wczytana partia
signal refreshed                          ## nowy miesiąc albo wykonana akcja: panele odświeżają dane
signal turn_progress(done: int, total: int)
signal turn_finished(stopped_by: int)     ## id zdarzenia, które przerwało turę, albo -1
signal selected(entity: String)           ## "country:12", "region:40", "person:7", "firm:…", "" = nic
signal open_panel(name: String, args: Dictionary)
signal layer_changed(layer: String, args: Dictionary)
signal notice(text: String, bad: bool)

var defs := {}
var status := {}
var player := 0
var busy := false
var selection := ""
var layer := "political"
var layer_args := {}

func _ready() -> void:
	Net.pushed.connect(_on_push)
	Net.connected.connect(_load_defs)

func _load_defs() -> void:
	var r: Dictionary = await Net.ask("static.defs")
	if r.ok:
		defs = r.result
		defs_ready.emit()

func has_game() -> bool:
	return not status.is_empty()

func mode() -> String:
	return status.get("meta", {}).get("mode", "play")

## Indeks państwa gracza albo -1.
func country() -> int:
	for p in status.get("meta", {}).get("players", []):
		if int(p.id) == player and p.country != null:
			return int(p.country)
	return -1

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
	var key := "action." + id + (".desc" if desc else "")
	return defs.texts[I18n.lang].get(key, key)

func new_game(params: Dictionary) -> Dictionary:
	return _entered(await Net.ask("game.new", params))

func load_game(file: String) -> Dictionary:
	return _entered(await Net.ask("game.load", {"file": file}))

func _entered(r: Dictionary) -> Dictionary:
	if r.ok:
		status = r.result
		busy = false
		select("")
		game_changed.emit()
		refreshed.emit()
	else:
		notice.emit(r.error, true)
	return r

func end_turn() -> void:
	if busy:
		return
	var r: Dictionary = await Net.ask("game.end_turn")
	if r.ok:
		busy = r.result.started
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

## Wykonuje akcję i ogłasza wynik. Zwraca pełną odpowiedź.
func act(action: String, params: Dictionary, as_country := -1) -> Dictionary:
	var q := {"action": action, "params": params}
	if as_country >= 0:
		q.country = as_country
	var r: Dictionary = await Net.ask("action.execute", q)
	notice.emit(r.result.text if r.ok else r.error, not r.ok)
	if r.ok:
		await refresh()
	return r

func refresh() -> void:
	var r: Dictionary = await Net.ask("game.status")
	if r.ok:
		status = r.result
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
		"turn_end":
			busy = false
			await refresh()
			turn_finished.emit(int(data.stopped_by) if data.stopped_by != null else -1)
		"error":
			notice.emit(str(data), true)
