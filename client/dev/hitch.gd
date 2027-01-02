extends Node

const Watch := preload("res://dev/watch.gd")
const PANELS := ["cabinet", "economy", "exchange", "budget", "law", "powers", "society", "people", "intel", "foreign", "military", "climate", "tech", "interest", "chronicle", "guide", "country", "region"]
const HANG := 100.0
const NOTCHES := 14
const DIVE := 60

var _map: Node3D
var _label := ""
var _last := 0
var _told: Array = []
var _spent := {}
var _found: Array = []
var _rows: Array = []
var _waits := {}

func _ready() -> void:
	Watch.start()
	process_priority = -1000
	if OS.has_environment("NI_SIZE"):
		var wh := OS.get_environment("NI_SIZE").split("x")
		get_window().mode = Window.MODE_WINDOWED
		get_window().size = Vector2i(int(wh[0]), int(wh[1]))
	_map = load("res://map/map.tscn").instantiate()
	add_child(_map)
	add_child(load("res://ui/ui.tscn").instantiate())
	Net.answered.connect(func(method: String, size: int, waited: int, read: int, used: int) -> void:
		_told.append([method, size, read / 1000.0, used / 1000.0])
		var w: Array = _waits.get_or_add("%s, %s" % [method, _label], [0, 0.0])
		w[0] += 1
		w[1] = maxf(w[1], waited / 1000.0))
	Game.defs_ready.connect(_run)
	Net.start_local()

func _process(_dt: float) -> void:
	var now := Time.get_ticks_usec()
	var took := (now - _last) / 1000.0
	_last = now
	if _label != "":
		var s: Dictionary = _spent.get_or_add(_label, {"longest": 0.0, "hangs": 0, "frames": 0, "sum": 0.0, "slow": 0, "why": ""})
		s.frames += 1
		s.sum += took
		if took > s.longest:
			s.longest = took
			s.why = _why()
		if took > 33.0:
			s.slow += 1
		if took > HANG:
			s.hangs += 1
			_found.append([took, _label, _why()])
	_told.clear()

func _why() -> String:
	var all := _told.duplicate()
	all.sort_custom(func(a: Array, b: Array) -> bool: return a[2] + a[3] > b[2] + b[3])
	var said: Array = all.slice(0, 4).map(func(x: Array) -> String: return "%s %d kB read %.0f used %.0f" % [x[0], x[1] / 1024, x[2], x[3]])
	return "; ".join(said) if not said.is_empty() else "no answer in this frame"

func _begin(label: String) -> void:
	_label = label
	_last = Time.get_ticks_usec()

func _stay(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout

func _page() -> PanelBase:
	for p: PanelBase in get_tree().root.find_children("*", "PanelBase", true, false):
		if not p.is_queued_for_deletion() and p.is_visible_in_tree():
			return p
	return null

func _whole(name: String) -> float:
	var from := Time.get_ticks_msec()
	while Time.get_ticks_msec() - from < 20000:
		await get_tree().process_frame
		var p := _page()
		if p != null and p.whole and p.get_script().resource_path.ends_with("/%s.gd" % name):
			return Time.get_ticks_msec() - from
	return -1.0

func _wheel(at: Vector2, way := MOUSE_BUTTON_WHEEL_DOWN) -> void:
	for on in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = at
		e.global_position = at
		e.button_index = way
		e.pressed = on
		e.factor = 1.0
		get_viewport().push_input(e, true)

func _point(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	get_viewport().push_input(e, true)

func _run() -> void:
	var iso := OS.get_environment("NI_COUNTRY") if OS.has_environment("NI_COUNTRY") else "USA"
	if OS.has_environment("NI_SAVE"):
		_begin("open a save")
		await Watch.entered(await Game.load_game(OS.get_environment("NI_SAVE")))
	else:
		_begin("start a game")
		await Watch.entered(await Game.new_game({"mode": "play", "country": iso, "lang": OS.get_environment("NI_LANG") if OS.has_environment("NI_LANG") else "pl", "turn_months": 1, "seed": 7, "name": "Hitch"}))
	if not _map.ready_now:
		await _map.loaded
	await _stay(3.0)
	for i in int(OS.get_environment("NI_TURNS")) if OS.has_environment("NI_TURNS") else 2:
		_begin("turn %d on the map" % (i + 1))
		await Watch.turn()
		await _stay(2.5)
		_shut()
	var names := OS.get_environment("NI_PANELS").split(",") if OS.has_environment("NI_PANELS") else PackedStringArray(PANELS)
	for name in names:
		if name == "":
			continue
		var probe: PanelBase = load("res://ui/panels/%s.gd" % name).new()
		var all: Array = probe.tabs()
		probe.free()
		for t: String in all if not all.is_empty() else [""]:
			await _visit(name, t)
	_shut()
	Game.open_panel.emit("economy", {"tab": "market"})
	await _stay(1.5)
	_begin("turn over a page")
	await Watch.turn()
	await _stay(2.5)
	_shut()
	for x: Array in [["economy", "overview"], ["society", "population"], ["chronicle", "events"]]:
		await _amid(x[0], x[1])
	await _hover()
	await _drag()
	_begin("the paper")
	Game.open_panel.emit("press", {})
	await _stay(1.5)
	_shut()
	for x: Array in [["settings", {"tab": "minds"}], ["inbox", {}], ["menu", {}], ["talk", {"person": "person:%d" % await _leader()}], ["action", {"action": "law.free_text"}], ["premise", {}]]:
		_begin("window " + x[0])
		if x[0] != "action" or not Game.action_def(x[1].action).is_empty():
			Game.open_panel.emit(x[0], x[1])
		await _stay(1.5)
		_shut()
	for l: String in ["approval", "flow_trade", "climate_temp", "political"]:
		_begin("layer " + l)
		Game.show_layer(l)
		await _stay(1.2)
	_begin("dive to the ground and back")
	var mid := Game.clear.get_center()
	for way in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
		for i in DIVE:
			_wheel(mid, way)
			for k in 3:
				await get_tree().process_frame
		await _stay(1.5)
	_begin("fly over the world")
	for c: String in ["USA", "JPN", "BRA", "NGA", "POL"]:
		for x: Dictionary in Game.defs.regions:
			if x.iso3 == c:
				_map.focus("region:%d" % int(x.id))
				break
		await _stay(2.0)
	await _stay(1.0)
	_label = ""
	_say()
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree())

func _amid(name: String, tab: String) -> void:
	_shut()
	_begin("%s/%s opened during a turn" % [name, tab])
	Watch.turn()
	await _stay(0.3)
	Game.open_panel.emit(name, {"tab": tab})
	_rows.append([await _whole(name), _label])
	while Game.busy:
		await get_tree().process_frame
	await _stay(2.5)
	_shut()

func _hover() -> void:
	Game.open_panel.emit("economy", {"tab": "market"})
	await _whole("economy")
	await _stay(1.0)
	_begin("hover over figures")
	var p := _page()
	var all := p.find_children("*", "Control", true, false).filter(func(c: Control) -> bool: return c.has_meta("card") and c.is_visible_in_tree() and p.get_global_rect().encloses(c.get_global_rect()))
	for rest: float in [0.05, 0.6]:
		for c: Control in all.slice(0, 30):
			if is_instance_valid(c):
				_point(c.get_global_rect().get_center())
				await _stay(rest)

func _leader() -> int:
	var r: Dictionary = await Net.ask("politics.government", {"country": Game.me()})
	return int(str(r.result.get("leader", {}).get("ref", "person:0")).get_slice(":", 1)) if r.ok and r.result.get("leader") is Dictionary else 0

func _drag() -> void:
	_begin("drag the map beside a page")
	var from := Game.clear.get_center()
	_press(from, true)
	for i in 120:
		_point(from + Vector2(sin(i * 0.1), cos(i * 0.1)) * minf(Game.clear.size.x, Game.clear.size.y) * 0.3)
		await get_tree().process_frame
	_press(from, false)
	await _stay(0.5)
	_shut()

func _press(at: Vector2, on: bool) -> void:
	var e := InputEventMouseButton.new()
	e.position = at
	e.global_position = at
	e.button_index = MOUSE_BUTTON_MIDDLE
	e.button_mask = MOUSE_BUTTON_MASK_MIDDLE if on else 0
	e.pressed = on
	get_viewport().push_input(e, true)

func _shut() -> void:
	for u in get_tree().root.find_children("*", "", true, false):
		if u.has_method("close_modal"):
			u.close_modal()

func _visit(name: String, tab: String) -> void:
	var at := "%s/%s" % [name, tab]
	_shut()
	await _stay(0.1)
	_begin("open " + at)
	Game.open_panel.emit(name, {"tab": tab})
	var whole := await _whole(name)
	await _stay(0.7)
	_rows.append([whole, at])
	var p := _page()
	if p == null or whole < 0.0:
		print("WRONG the page did not fill: ", at)
		return
	_begin("scroll " + at)
	var middle := p.get_global_rect().get_center()
	_point(middle)
	for i in NOTCHES:
		_wheel(middle)
		for k in 3:
			await get_tree().process_frame

func _say() -> void:
	_found.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0])
	for x: Array in _found:
		print("HANG %6.0f ms  %-34s %s" % x)
	var all: Array = _spent.keys()
	all.sort_custom(func(a: String, b: String) -> bool: return _spent[a].longest > _spent[b].longest)
	for k: String in all.slice(0, 60):
		var s: Dictionary = _spent[k]
		print("LONGEST %6.0f ms  %-34s %d frames, mean %.1f ms, over 33 ms: %d, over %d ms: %d, %s" % [s.longest, k, s.frames, s.sum / s.frames, s.slow, int(HANG), s.hangs, s.why])
	_rows.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0])
	for x: Array in _rows.slice(0, 15):
		print("FILLED IN %6.0f ms  %s" % x)
	var slow: Array = _waits.keys()
	slow.sort_custom(func(a: String, b: String) -> bool: return _waits[a][1] > _waits[b][1])
	for k: String in slow.slice(0, 40):
		print("WAITED %6.0f ms  %s (%d times)" % [_waits[k][1], k, _waits[k][0]])
	print("frames over %d ms: %d" % [int(HANG), _found.size()])
