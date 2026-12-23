extends Node

var _map: Node3D
var _last := 0

func _ready() -> void:
	add_child(load("res://ui/ui.tscn").instantiate())
	_map = load("res://map/map.tscn").instantiate()
	add_child(_map)
	Game.defs_ready.connect(_run)
	Net.start_local()

func _run() -> void:
	await Game.new_game({"mode": "play", "country": "POL", "lang": "pl", "turn_months": 1, "seed": 7, "name": "Tempo"})
	if not _map.ready_now:
		await _map.loaded
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	await get_tree().create_timer(2.0).timeout
	var views := {"świat": 3600.0, "kontynent": 1300.0, "kraj": 260.0, "region": 90.0, "miasto": 22.0}
	for level in [] if OS.has_environment("NI_QUICK") else [2, 1, 0]:
		_map.quality = level
		_map._apply_quality()
		await get_tree().create_timer(2.5).timeout
		for v in views:
			_map.rig.jump(Vector2(4270, 1010), views[v])
			await get_tree().create_timer(0.8).timeout
			print("jakość %d %-10s %s" % [level, v, await _measure(1.6)])
	_map.quality = 2
	_map._apply_quality()
	_map.rig.jump(Vector2(4270, 1010), 1300.0)
	Game.end_turn()
	print("liczenie tury   ", await _measure(3.0))
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	get_tree().quit()

func _measure(seconds: float) -> String:
	var times: Array[float] = []
	var start := Time.get_ticks_usec()
	_last = start
	while Time.get_ticks_usec() - start < seconds * 1e6:
		_map.rig.goal.x += 0.0008 * _map.rig.reach
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		times.append((now - _last) / 1000.0)
		_last = now
	times.sort()
	var n := times.size()
	return "%4.0f kl./s, 99%% klatek poniżej %.1f ms, najdłuższa %.1f ms" % [n / seconds, times[int(n * 0.99)], times[n - 1]]
