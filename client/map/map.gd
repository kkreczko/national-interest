extends Node3D

signal hovered(region: int)
signal loaded
signal legend_changed

const SETTINGS := "user://settings.cfg"
const Store := preload("res://map/store.gd")
const Shade := preload("res://map/shade.gd")
const Ground := preload("res://map/ground.gd")
const Layers := preload("res://map/layers.gd")
const Names := preload("res://map/names.gd")
const Captions := preload("res://map/captions.gd")
const Markers := preload("res://map/markers.gd")
const Scenery := preload("res://map/scenery.gd")
const Ribbons := preload("res://map/ribbons.gd")
const Traffic := preload("res://map/traffic.gd")
const Fronts := preload("res://map/fronts.gd")
const WarLayer := preload("res://map/war_layer.gd")
const Streams := preload("res://map/streams.gd")
const Rig := preload("res://map/rig.gd")
const LEVELS := [
	{"scale": 0.75, "msaa": Viewport.MSAA_DISABLED, "detail": 0, "smallest": 64.0, "trees": 0, "density": 0.5, "smoke": false, "shadow": 0},
	{"scale": 1.0, "msaa": Viewport.MSAA_DISABLED, "detail": 1, "smallest": 32.0, "trees": 100, "density": 1.0, "smoke": true, "shadow": 0},
	{"scale": 1.0, "msaa": Viewport.MSAA_2X, "detail": 2, "smallest": 16.0, "trees": 180, "density": 1.0, "smoke": true, "shadow": 2048},
	{"scale": 1.0, "msaa": Viewport.MSAA_4X, "detail": 2, "smallest": 8.0, "trees": 220, "density": 1.0, "smoke": true, "shadow": 4096},
]

var store: Store
var shade: Shade
var rig: Rig
var ground: Ground
var layers: Layers
var names: Names
var captions: Captions
var markers: Markers
var _heard := -1
var scenery: Scenery
var ribbons: Ribbons
var traffic: Traffic
var fronts: Fronts
var war: WarLayer
var streams: Streams
var quality := 2
var ready_now := false
var hover := -1
var drawn := 1.0
var _sun := DirectionalLight3D.new()
var _veil := ColorRect.new()
var _free := Rect2()
var _seen_at := Vector2.ZERO
var _overlay := CanvasLayer.new()
var _press := Vector2.INF
var _button := 0
var _dragged := false
var _half := false
var _loading := false
var _drawing := 0
var _window := Vector4.ZERO

func _init() -> void:
	add_to_group("map")

func _ready() -> void:
	quality = _stored_quality()
	_half = quality == 0
	rig = Rig.new()
	add_child(rig)
	_light()
	_overlay.layer = -1
	add_child(_overlay)
	_veil.color = Look.DESK_DEEP
	_veil.set_anchors_preset(Control.PRESET_FULL_RECT)
	_veil.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_overlay.add_child(_veil)
	store = Store.new()
	var task := store.begin(_half)
	while not WorkerThreadPool.is_group_task_completed(task):
		await get_tree().process_frame
	WorkerThreadPool.wait_for_group_task_completion(task)
	store.settle()
	for n: String in Store.LAND:
		store.upload(n)
		await get_tree().process_frame
	await _build()

func _light() -> void:
	_sun.rotation = Vector3(deg_to_rad(-50), deg_to_rad(-142), 0)
	_sun.light_color = Color.WHITE
	_sun.light_energy = 0.92
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	_sun.shadow_blur = 1.2
	_sun.shadow_bias = 0.03
	_sun.shadow_normal_bias = 0.6
	add_child(_sun)
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Look.DESK_DEEP
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color.WHITE
	env.ambient_light_energy = 0.42
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	var world := WorldEnvironment.new()
	world.environment = env
	add_child(world)

func _textures() -> void:
	for n: String in ["index_world", "index_europe", "field_world", "field_europe", "glow_world", "glow_europe", "biome_world", "biome_europe", "height_world", "height_europe"]:
		shade.put(n, store.textures[n])
	shade.put("noise_tex", store.textures.noise)
	shade.put("glyphs", store.textures.glyphs)
	shade.put("rect", Vector4(store.rect.position.x, store.rect.position.y, store.rect.end.x, store.rect.end.y))

func _build() -> void:
	shade = Shade.new()
	ground = Ground.new()
	ground.setup(shade.make("ground"))
	add_child(ground)
	await get_tree().process_frame
	ribbons = Ribbons.new()
	ribbons.setup(store, shade.make("ribbon", 1))
	add_child(ribbons)
	await get_tree().process_frame
	names = Names.new()
	names.setup(store, shade.make("name", 3))
	add_child(names)
	names.build()
	await get_tree().process_frame
	scenery = Scenery.new()
	add_child(scenery)
	scenery.setup(store, shade)
	traffic = Traffic.new()
	add_child(traffic)
	traffic.setup(store, shade)
	await get_tree().process_frame
	fronts = Fronts.new()
	fronts.setup(store, shade.make("arrow", 5))
	add_child(fronts)
	captions = Captions.new()
	captions.setup(store, rig, names)
	markers = Markers.new()
	markers.setup(store, rig, captions)
	war = WarLayer.new()
	war.setup(store, rig, captions)
	streams = Streams.new()
	streams.setup(store, rig, captions)
	_overlay.add_child(war)
	_overlay.add_child(captions)
	_overlay.add_child(streams)
	_overlay.add_child(markers)
	_overlay.move_child(_veil, -1)
	layers = Layers.new()
	layers.setup(store, shade, ground.material)
	layers.updated.connect(_on_layers)
	_textures()
	_apply_quality()
	I18n.changed.connect(_on_language)
	Screen.changed.connect(_on_screen)
	Game.selected.connect(_on_selected)
	Game.layer_changed.connect(_on_layer)
	Game.refreshed.connect(_on_refreshed)
	Game.game_changed.connect(_on_game)
	Game.borders_changed.connect(_on_borders)
	rig.idle = not Game.has_game()
	rig.jump(rig.focus, 2650.0 if rig.idle else 1100.0)
	ready_now = true
	await _on_borders()
	await layers.refresh()
	if Game.has_game():
		_on_game()
		_on_refreshed()
	_on_selected(Game.selection)
	loaded.emit()
	var t := create_tween()
	t.tween_property(_veil, "color:a", 0.0, 0.7)
	t.tween_callback(_veil.hide)

func _process(dt: float) -> void:
	if not ready_now:
		return
	_recentre()
	rig.step(minf(dt, 0.1))
	layers.step(dt)
	var moved := rig.changed
	_look_through()
	if moved:
		_track()
	if _beneath():
		_leave()
	captions.step(dt, moved)
	if captions.round != _heard:
		_heard = captions.round
		shade.put("mutes", captions.mutes)
		shade.put("muted", captions.muted)
	markers.step(dt, moved)
	war.step(dt, moved)
	streams.step(dt, moved)

func _recentre() -> void:
	if not Game.has_game() or not Game.clear.has_area():
		_free = Rect2()
		return
	if _free == Game.clear:
		return
	var from := _free.get_center().x
	if _free.has_area() and _seen_at == Screen.view():
		rig.slide(from, Game.clear.get_center().x)
	_free = Game.clear
	_seen_at = Screen.view()

func _look_through() -> void:
	var k := get_viewport().get_final_transform().get_scale()
	var now := Vector4(Game.clear.position.x * k.x, Game.clear.position.y * k.y, Game.clear.end.x * k.x, Game.clear.end.y * k.y)
	if now != _window:
		_window = now
		shade.put("window", now)
		var z := Screen.zone()
		shade.put("wings", Vector2(z.position.x, z.end.x) * k.x)
		shade.put("map_most", Looks.LAND.most * k.y)
		shade.put("map_least", Captions.LEAST)

func _track() -> void:
	var span := rig.span
	drawn = smoothstep(620.0, 1450.0, span)
	var rise := lerpf(1.0, 0.35, drawn)
	shade.put("eye", rig.global_position)
	shade.put("focus", rig.focus)
	shade.put("drawn", drawn)
	shade.put("rise", rise)
	shade.put("span", span)
	shade.put("pixel", rig.pixel)
	var broad := rig.breadth()
	shade.put("broad", broad)
	ground.track(rig, rig.focus, span * 1.9 * broad + 60.0, rise)
	ribbons.track(rig.focus, span * broad)
	scenery.track(rig.focus, span, broad)
	traffic.track(span)
	captions.rise = rise
	var level: Dictionary = LEVELS[quality]
	var shadows: bool = level.shadow > 0 and span < 95.0
	_sun.shadow_enabled = shadows
	if shadows:
		_sun.directional_shadow_max_distance = rig.reach * 2.1 + 6.0

func screen_region(at: Vector2) -> int:
	var h := 0.0
	var g := rig.ground_at(at)
	for i in 4:
		h = store.relief(g, captions.rise)
		g = rig.ground_at(at, h)
	return store.pick(g)

func _beneath() -> bool:
	var over := get_viewport().gui_get_hovered_control()
	return over != null and over.mouse_filter != Control.MOUSE_FILTER_IGNORE

func _leave() -> void:
	_hover(-1)
	war.leave()
	streams.leave()

func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_MOUSE_EXIT and ready_now:
		_leave()

func _rolls(event: InputEvent) -> bool:
	return event is InputEventGesture or event is InputEventScreenDrag or event is InputEventMouseButton and event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN, MOUSE_BUTTON_WHEEL_LEFT, MOUSE_BUTTON_WHEEL_RIGHT]

func _hover(region: int) -> void:
	if region == hover:
		return
	hover = region
	ground.material.set_shader_parameter("hovered", region)
	hovered.emit(region)

func _unhandled_input(event: InputEvent) -> void:
	if not ready_now or rig.idle:
		return
	if _rolls(event):
		Screen.nudge(event.position)
		if _beneath():
			return
	if event is InputEventMouseMotion:
		if event.button_mask == 0:
			_button = 0
		if _button != 0:
			if Game.brush != null and _button == MOUSE_BUTTON_LEFT:
				_paint(event.position, false, event.shift_pressed)
				return
			if not _dragged and event.position.distance_to(_press) > 5.0:
				_dragged = true
			if _dragged and _button != MOUSE_BUTTON_LEFT:
				rig.drag(event.position - event.relative, event.position)
			return
		var region := screen_region(event.position)
		streams.hover(store.owner_of[region] if region >= 0 else -1, event.position)
		_hover(-1 if war.hover(event.position) else region)
	elif event is InputEventMouseButton:
		_mouse(event)
	elif event is InputEventMagnifyGesture:
		rig.zoom(1.0 / maxf(event.factor, 0.01), event.position)
	elif event is InputEventPanGesture:
		if event.ctrl_pressed:
			rig.zoom(exp(event.delta.y * 0.08), event.position)
		else:
			rig.goal += event.delta * rig.span * 0.025
	elif event is InputEventScreenDrag:
		rig.goal -= event.relative * rig.pixel

func _mouse(event: InputEventMouseButton) -> void:
	match event.button_index:
		MOUSE_BUTTON_WHEEL_UP:
			if event.pressed:
				rig.zoom(pow(0.84, maxf(event.factor, 0.2) if event.factor > 0.0 else 1.0), event.position)
		MOUSE_BUTTON_WHEEL_DOWN:
			if event.pressed:
				rig.zoom(pow(1.19, maxf(event.factor, 0.2) if event.factor > 0.0 else 1.0), event.position)
		MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE:
			if event.pressed:
				_press = event.position
				_button = event.button_index
				_dragged = false
				if Game.brush != null and event.button_index == MOUSE_BUTTON_LEFT:
					_paint(event.position, true, event.shift_pressed)
					return
				if event.double_click and event.button_index == MOUSE_BUTTON_LEFT:
					rig.fly(rig.ground_at(event.position), minf(rig.goal_reach, maxf(rig.goal_reach * 0.6, 60.0)))
					_dragged = true
			elif _button == event.button_index:
				_button = 0
				if not _dragged and (Game.brush == null or event.button_index != MOUSE_BUTTON_LEFT):
					_click(event)

func _paint(at: Vector2, begin: bool, state: bool) -> void:
	var region := screen_region(at)
	if begin or region != hover:
		_hover(region)
		Game.brush.paint(region, begin, state)

func mark(hit: Array, goal: Array) -> void:
	if ready_now:
		layers.mark(hit, goal)

func _click(event: InputEventMouseButton) -> void:
	var fight := war.hit(event.position)
	if fight >= 0 and event.button_index == MOUSE_BUTTON_LEFT:
		Game.open_panel.emit("battle", {"battle": fight})
		return
	var region := screen_region(event.position)
	if event.button_index == MOUSE_BUTTON_LEFT:
		if region < 0:
			Game.select("")
		elif event.shift_pressed or Game.selection == "region:%d" % region:
			Game.select("country:%d" % store.owner_of[region])
		else:
			Game.select("region:%d" % region)
	elif event.button_index == MOUSE_BUTTON_RIGHT and region >= 0:
		var c := store.owner_of[region]
		if c != Game.country():
			Game.open_panel.emit("country", {"country": c})

func _visit(at: Vector2, d: float) -> void:
	var tall := 2.0 * d * tan(deg_to_rad(rig.FOV * 0.5))
	var view := Screen.view()
	if Game.has_game() and Game.clear.has_area():
		rig.fly(at - Vector2((Game.clear.get_center().x - view.x * 0.5) / maxf(view.y, 1.0) * tall, 0), d)
		return
	var aside := (Game.covered + Screen.zone().end.x - view.x) * 0.5 if Game.covered > 0.0 else 0.0
	rig.fly(at - Vector2(aside / maxf(view.y, 1.0) * tall, 0), d)

func focus(entity: String) -> void:
	if not ready_now:
		return
	var parts := entity.split(":")
	var i := int(parts[1]) if parts.size() > 1 else -1
	match parts[0]:
		"region":
			var l: Array = store.atlas.region_labels[i]
			_visit(Vector2(l[0], l[1]), clampf(l[2] * 9.0, 26.0, 900.0))
		"country":
			var l: Array = store.country_label(i)
			_visit(Vector2(l[0], l[1]), clampf(l[3] * 2.4, 45.0, 2300.0))
		"city":
			var c: Array = store.atlas.cities[i]
			_visit(Vector2(c[4], c[5]), 24.0)

func legend() -> Dictionary:
	return layers.legend() if ready_now else {}

func set_quality(level: int) -> void:
	quality = clampi(level, 0, LEVELS.size() - 1)
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("map", "quality", quality)
	cfg.save(SETTINGS)
	if ready_now:
		_apply_quality()

func _stored_quality() -> int:
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	if cfg.has_section_key("map", "quality"):
		return clampi(int(cfg.get_value("map", "quality")), 0, LEVELS.size() - 1)
	match RenderingServer.get_video_adapter_type():
		RenderingDevice.DEVICE_TYPE_CPU:
			return 0
		RenderingDevice.DEVICE_TYPE_INTEGRATED_GPU:
			return 1
	return 2

func _apply_quality() -> void:
	var l: Dictionary = LEVELS[quality]
	var view := get_viewport()
	sharpen()
	view.msaa_3d = l.msaa
	if l.shadow > 0:
		RenderingServer.directional_shadow_atlas_set_size(l.shadow, true)
	ground.smallest = l.smallest
	ground.material.set_shader_parameter("detail", l.detail)
	scenery.density = l.density
	scenery.smoke_on = l.smoke
	scenery.wood(l.trees)
	rig.changed = true
	_track()
	if (quality == 0) != _half and not _loading:
		_reload()

func sharpen() -> void:
	get_viewport().scaling_3d_scale = LEVELS[quality].scale * Screen.render

func _reload() -> void:
	_loading = true
	_half = quality == 0
	var task := store.begin_heavy(_half)
	while not WorkerThreadPool.is_group_task_completed(task):
		await get_tree().process_frame
	WorkerThreadPool.wait_for_group_task_completion(task)
	for n: String in Store.HEAVY:
		store.upload(n)
		shade.put(n, store.textures[n])
		await get_tree().process_frame
	_loading = false
	if (quality == 0) != _half:
		_reload()

func _on_screen() -> void:
	rig.changed = true
	_track()
	captions.reset()

func _on_language() -> void:
	names.build()
	captions.reset()
	layers.refresh()
	rig.changed = true
	_track()
	captions.step(0.0, true)

func _on_selected(entity: String) -> void:
	var parts := entity.split(":")
	var i := int(parts[1]) if parts.size() > 1 else -1
	ground.material.set_shader_parameter("chosen", i if parts[0] == "region" else -1)
	ground.material.set_shader_parameter("realm", i if parts[0] == "country" else -1)
	if Game.layer.begins_with("flow_") and Game.mode() != "play" and parts[0] == "country":
		layers.refresh()

func _on_layer(name: String, args: Dictionary) -> void:
	ribbons.highlight(name, args if name != "flow_good" else {})
	layers.refresh()
	fronts.visible = name != "war"
	markers.visible = name != "war" and not name.begins_with("flow_")
	if name.begins_with("flow_") and rig.goal_reach < Streams.WIDE:
		rig.fly(rig.goal, Streams.WIDE)
	war.refresh()

func _on_layers() -> void:
	var burning: Array = []
	for i in layers.damage.size():
		if layers.damage[i] > 0.12:
			burning.append([store.town(i), layers.damage[i]])
	burning.sort_custom(func(a: Array, b: Array) -> bool: return a[1] > b[1])
	scenery.burn(burning.slice(0, 80))
	streams.show_flows(layers.flows)
	captions.hand(not layers.flows.is_empty())
	shade.put("states", 0.0 if captions.handed else 1.0)
	legend_changed.emit()

func _on_game() -> void:
	rig.idle = not Game.has_game()
	var c := Game.country()
	if not rig.idle and c >= 0:
		focus("country:%d" % c)

func _on_borders() -> void:
	if not Game.defs.has("countries") or not store.reassign(Game.defs.countries, Game.owners if not Game.owners.is_empty() else Array(store.first_of)):
		return
	names.build()
	layers.refresh()
	captions.reset()
	rig.changed = true
	_drawing += 1
	var turn := _drawing
	for n: String in ["glow_world", "glow_europe"]:
		var made: Array = []
		var task := WorkerThreadPool.add_task(func() -> void: made.append(store.aura(n)), true)
		while not WorkerThreadPool.is_task_completed(task):
			await get_tree().process_frame
		WorkerThreadPool.wait_for_task_completion(task)
		if turn != _drawing:
			return
		store.textures[n] = ImageTexture.create_from_image(made[0])
		shade.put(n, store.textures[n])

func _on_refreshed() -> void:
	layers.refresh()
	fronts.refresh()
	war.refresh()
	markers.refresh()
	_network()

func _network() -> void:
	var r: Dictionary = await Net.ask("economy.network", {"world": true, "brief": true})
	if r.ok and r.result is Dictionary:
		feed_network(r.result)

func feed_network(data: Dictionary) -> void:
	var states := {}
	var fresh: Array = data.get("new", [])
	for e: Array in data.get("state", []):
		states[int(e[0])] = [float(e[1]), float(e[2])]
	for e: Dictionary in data.get("edges", []):
		var i := int(e.i)
		states[i] = [float(e.load), 1.0 if e.closed else clampf(float(e.damage), 0.0, 0.8)]
		if e.get("new", false):
			fresh.append(e)
	ribbons.feed(states)
	ribbons.extend(fresh)
	traffic.feed(states)
