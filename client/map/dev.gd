extends Node

const Watch := preload("res://dev/watch.gd")

const SHOTS := {
	"world": [4096, 2035, 9999, ""],
	"atlantic": [2900, 1500, 2300, ""],
	"europe": [4060, 1250, 1500, ""],
	"asia": [6100, 1700, 2100, ""],
	"blend": [4240, 1330, 1000, ""],
	"centre": [4310, 1330, 560, ""],
	"poland": [4295, 1262, 210, ""],
	"alps": [4080, 1445, 170, ""],
	"silesia": ["Katowice", 0, 70, ""],
	"warsaw": ["Warszawa", 0, 15, ""],
	"close": ["Warszawa", 0, 9, ""],
	"paris": ["Paryż", 0, 26, ""],
	"port": ["Gdańsk", 0, 13, ""],
	"war": [4520, 1370, 330, "war"],
	"population": [4240, 1330, 900, "population"],
	"tokyo": ["Tokio", 0, 30, ""],
	"himalaya": [5800, 1880, 420, ""],
	"split": [4130, 1420, 620, "split"],
	"split_near": [4090, 1530, 150, "split"],
	"split_east": [4900, 1250, 2300, "split"],
}

@onready var map: Node3D = $Map
var _out := ""

func _ready() -> void:
	var pick: Array = []
	var bench := false
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out = a.trim_prefix("--out=")
		elif a.begins_with("--shots="):
			pick = Array(a.trim_prefix("--shots=").split(","))
		elif a.begins_with("--lang="):
			I18n.lang = a.trim_prefix("--lang=")
		elif a == "--bench":
			bench = true
		elif a.begins_with("--quality="):
			map.quality = int(a.trim_prefix("--quality="))
	var t0 := Time.get_ticks_msec()
	await map.loaded
	print("loading ms ", Time.get_ticks_msec() - t0)
	map.rig.idle = false
	map.rig.controls = false
	map._veil.hide()
	for name: String in (SHOTS.keys() if pick.is_empty() else pick):
		await _shot(name, bench)
	Watch.finish(get_tree())

func _shot(name: String, bench: bool) -> void:
	var s: Array = SHOTS[name]
	_scenario(s[3])
	var at := Vector2.ZERO
	if s[0] is String:
		for c: Array in map.store.atlas.cities:
			if c[1] == s[0]:
				at = Vector2(c[4], c[5])
	else:
		at = Vector2(s[0], s[1])
	map.rig.jump(at, s[2])
	if s[3] == "split":
		await _redraw()
	for i in 50:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(_out.path_join(name + ".png"))
	var t := Time.get_ticks_usec()
	var n := 120 if bench else 20
	var times: Array[float] = []
	for i in n:
		var a := Time.get_ticks_usec()
		if bench:
			map.rig.goal += Vector2(map.rig.span * 0.004, 0)
			map.rig.focus = map.rig.goal
		await get_tree().process_frame
		times.append((Time.get_ticks_usec() - a) / 1000.0)
	times.sort()
	var mean := (Time.get_ticks_usec() - t) / 1000.0 / n
	print("%s ms %.2f p95 %.1f worst %.1f gpu %.2f draws %d triangles %d textures %d MB tiles %d" % [name, mean, times[int(n * 0.95)], times[-1], RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()), Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME), Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME), Performance.get_monitor(Performance.RENDER_TEXTURE_MEM_USED) / 1048576.0, map.ground.tiles])

func _redraw() -> void:
	var list: Array = map.store.atlas.countries.map(func(c: Array) -> Dictionary: return {"iso3": c[0], "name": {"pl": c[1], "en": c[2]}, "color": c[3]})
	var at := {}
	for i in list.size():
		at[list[i].iso3] = i
	for x: Array in [["CAT", "Katalonia", "Catalonia", "#d9a520"], ["SCT", "Szkocja", "Scotland", "#2b5fa8"], ["SUN", "Związek Radziecki", "Soviet Union", "#b0303a"]]:
		at[x[0]] = list.size()
		list.append({"iso3": x[0], "name": {"pl": x[1], "en": x[2]}, "color": x[3]})
	var to := {"ESP-CT": "CAT", "GBR-SCT": "SCT"}
	var owners: Array = []
	for r: Array in map.store.regions:
		var iso: String = to.get(r[0], r[1])
		if iso == "SVK":
			iso = "CZE"
		if iso in ["RUS", "UKR", "BLR", "KAZ", "UZB", "TKM", "KGZ", "TJK", "GEO", "ARM", "AZE", "EST", "LVA", "LTU", "MDA"]:
			iso = "SUN"
		owners.append(at[iso])
	Game.defs = {"countries": list}
	Game.owners = owners
	var t := Time.get_ticks_msec()
	await map._on_borders()
	print("nowe granice ms ", Time.get_ticks_msec() - t)

func _scenario(kind: String) -> void:
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	var n: int = map.store.owner_of.size()
	var owners: PackedInt32Array = map.store.owner_of.duplicate()
	var harm := PackedFloat32Array()
	var anger := PackedFloat32Array()
	harm.resize(n)
	anger.resize(n)
	var values := PackedFloat32Array()
	map.fronts.feed([])
	map.markers.feed([])
	if kind == "population":
		values = map.layers._local("population")
	elif kind == "war":
		var iso := {}
		for i in map.store.countries.size():
			iso[map.store.countries[i][0]] = i
		var front: Array = []
		var events: Array = []
		for i in n:
			var id: String = map.store.regions[i][0]
			if id in ["UKR-CRI", "UKR-DON", "UKR-LUH"]:
				owners[i] = iso.RUS
				harm[i] = 0.7
			elif id in ["UKR-KHA", "UKR-ZAP", "UKR-KHE", "UKR-DNI"]:
				harm[i] = 0.4
				front.append([i, 0.4])
				events.append({"region": i, "key": "war_front", "importance": 70, "title": ""})
			elif id.begins_with("BLR") or id.begins_with("ROU-B"):
				anger[i] = 0.7
				events.append({"region": i, "key": "strike_wave", "importance": 45, "title": ""})
			elif id.begins_with("POL-M") or id == "POL-SL":
				events.append({"region": i, "key": ["politics.election", "treaty_signed", "project_done"][i % 3], "importance": 40, "title": ""})
		map.fronts.feed([{"attackers": [iso.RUS], "defenders": [iso.UKR], "front": front}])
		map.markers.feed(events)
	map.layers.feed(kind if kind == "population" else "political", values, owners, harm, anger)
