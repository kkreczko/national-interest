class_name Hosts
extends Control

signal filled(key: String)
const ACROSS := 664.0
var _pages := {}
var _queue: Array[String] = []
var _going := false

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	clip_contents = true
	position = Vector2(-4000, 0)
	size = Vector2(ACROSS, 900)

static func key(t: Dictionary) -> String:
	return JSON.stringify([t.panel, t.tab, t.get("args", {}), t.get("view", {}), t.get("own", {}), int(t.part.chart) < 0], "", true)

func page(k: String) -> PanelBase:
	return _pages.get(k)

func want(tiles: Array) -> void:
	var need := {}
	for t: Dictionary in tiles:
		need[key(t)] = t
	for k: String in _pages.keys():
		if not need.has(k):
			_pages[k].queue_free()
			_pages.erase(k)
	_queue = []
	for k: String in need:
		if not _pages.has(k):
			_pages[k] = _open(need[k])
		_queue.append(k)
	_work()

func _open(t: Dictionary) -> PanelBase:
	var p: PanelBase = load("res://ui/panels/%s.gd" % t.panel).new()
	p.args = t.get("args", {}).duplicate()
	for k: String in p.args:
		if p.args[k] is float and p.args[k] == roundf(p.args[k]):
			p.args[k] = int(p.args[k])
	p.tab = str(t.tab)
	p.bare = true
	p.set_meta("view", t.get("view", {}))
	for k: String in t.get("own", {}):
		p.set(k, type_convert(t.own[k], typeof(p.get(k))))
	p.size = Vector2(ACROSS, 900)
	return p

func again(k: String) -> void:
	if not k in _queue:
		_queue.append(k)
	_work()

func _work() -> void:
	if _going:
		return
	_going = true
	while not _queue.is_empty() and is_inside_tree():
		var k: String = _queue.pop_front()
		var p := page(k)
		if p == null:
			continue
		if p.get_parent() == null:
			add_child(p)
			p.done.connect(func() -> void: filled.emit(k))
		else:
			p.reload()
		var until := Time.get_ticks_msec() + 8000
		while is_inside_tree() and is_instance_valid(p) and not p.whole and Time.get_ticks_msec() < until:
			await get_tree().process_frame
		if is_inside_tree():
			await get_tree().process_frame
	_going = false

func _exit_tree() -> void:
	for p: PanelBase in _pages.values():
		if is_instance_valid(p) and p.get_parent() == null:
			p.free()
	_pages = {}
