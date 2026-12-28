extends Node

signal changed

const SETTINGS := "user://settings.cfg"
const SECTION := "screen"
const WINDOWS := ["borderless", "exclusive", "windowed"]
const WIDTHS := ["wide", "classic", "full"]
const RATIOS := {"full": 0.0, "wide": 43.0 / 18.0, "classic": 16.0 / 9.0}
const VSYNCS := ["on", "off", "adaptive", "fast"]
const CAPS := [0, 30, 60, 90, 120, 144, 165, 240]
const SCALES := [0.75, 0.85, 0.9, 1.0, 1.15, 1.3, 1.5]
const RENDERS := [1.0, 0.85, 0.75, 0.67, 0.5]
const PANELS := [0, 1, 2, 3]
const SIZES := [Vector2i(1280, 720), Vector2i(1600, 900), Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(2560, 1080), Vector2i(2560, 1440), Vector2i(2560, 1600), Vector2i(3440, 1440), Vector2i(3840, 1080), Vector2i(3840, 1600), Vector2i(3840, 2160), Vector2i(5120, 1440), Vector2i(5120, 2160)]
const LEAST := Vector2i(1024, 640)
const NARROWEST := 1600.0
const CALM_FPS := 60
const AWAY_FPS := 30
const CALM_AFTER := 1500

var window := "borderless"
var monitor := -1
var size := Vector2i(1600, 900)
var vsync := "on"
var cap := 0
var calm := true
var edge := true
var render := 1.0
var width := "wide"
var panels := 0
var scale := 1.0
var scales: Array = SCALES
var _scale_key := "scale"
var _stirred := 0
var _view := Vector2.ZERO
var _framed := {}

func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	for key: String in ["window", "monitor", "size", "vsync", "cap", "calm", "edge", "render", "width", "panels"]:
		var kept: Variant = cfg.get_value(SECTION, key, get(key))
		if typeof(kept) == typeof(get(key)):
			set(key, kept)
	if not WINDOWS.has(window):
		window = "borderless"
	if not WIDTHS.has(width):
		width = "wide"
	if not VSYNCS.has(vsync):
		vsync = "on"
	var form: Dictionary = Looks.FORMS.get(OS.get_environment("NI_LOOK"), {})
	if form.has("scales"):
		scales = form.scales
		_scale_key = "size"
	scale = clampf(float(cfg.get_value("ui", _scale_key, scales[form.usual] if form.has("scales") else 1.0)), 0.5, 2.0)
	if form.has("scales"):
		scale = scales.reduce(func(a: float, b: float) -> float: return a if absf(a - scale) <= absf(b - scale) else b)
	if trial() and form.has("scales") and OS.has_environment("NI_SCALE"):
		scale = scales[clampi(int(OS.get_environment("NI_SCALE")), 0, scales.size() - 1)]
	get_tree().root.content_scale_factor = scale
	get_tree().root.size_changed.connect(_resized)
	_view = view()
	if not trial():
		get_tree().root.min_size = LEAST
		dress()
		pace()

func trial() -> bool:
	return DisplayServer.get_name() == "headless" or OS.has_environment("NI_SIZE")

func keep(key: String, value: Variant) -> void:
	set(key, value)
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("ui" if key == "scale" else SECTION, _scale_key if key == "scale" else key, value)
	cfg.save(SETTINGS)
	match key:
		"window", "monitor", "size":
			dress()
		"vsync", "cap", "calm":
			pace()
		"scale":
			get_tree().root.content_scale_factor = value
			_view = view()
			_announce()
		"render":
			get_tree().call_group("map", "sharpen")
		"width", "panels":
			_announce()

func dress() -> void:
	var w := get_tree().root
	if monitor >= 0 and monitor < DisplayServer.get_screen_count() and w.current_screen != monitor:
		if w.mode in [Window.MODE_FULLSCREEN, Window.MODE_EXCLUSIVE_FULLSCREEN]:
			w.mode = Window.MODE_WINDOWED
		w.current_screen = monitor
	match window:
		"borderless":
			w.mode = Window.MODE_FULLSCREEN
		"exclusive":
			w.mode = Window.MODE_EXCLUSIVE_FULLSCREEN
		"windowed":
			w.mode = Window.MODE_WINDOWED
			w.size = size.max(LEAST)
			w.move_to_center()

func pace() -> void:
	DisplayServer.window_set_vsync_mode({"on": DisplayServer.VSYNC_ENABLED, "off": DisplayServer.VSYNC_DISABLED, "adaptive": DisplayServer.VSYNC_ADAPTIVE, "fast": DisplayServer.VSYNC_MAILBOX}[vsync])
	_throttle()

func stir() -> void:
	_stirred = Time.get_ticks_msec()

func sizes() -> Array:
	var room := DisplayServer.screen_get_size(get_tree().root.current_screen)
	var out: Array = SIZES.filter(func(s: Vector2i) -> bool: return room.x <= 0 or s.x <= room.x and s.y <= room.y)
	if not out.has(size):
		out.append(size)
	return out

func view() -> Vector2:
	return get_tree().root.get_visible_rect().size

func zone(limit := 0.0) -> Rect2:
	var v := view()
	var ratio: float = RATIOS[width]
	if limit > 0.0:
		ratio = minf(ratio, limit) if ratio > 0.0 else limit
	var wide := v.x if ratio <= 0.0 else minf(v.x, maxf(roundf(v.y * ratio), NARROWEST))
	if v.x - wide < 48.0:
		wide = v.x
	return Rect2(floorf((v.x - wide) * 0.5), 0.0, wide, v.y)

func winged() -> bool:
	return zone().size.x < view().x

func frame(c: Control, limit := 0.0) -> void:
	c.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_framed[c] = limit
	c.tree_exiting.connect(func() -> void: _framed.erase(c), CONNECT_ONE_SHOT)
	_fit(c, limit)

func _announce() -> void:
	for c: Control in _framed:
		_fit(c, _framed[c])
	changed.emit()

func _fit(c: Control, limit: float) -> void:
	var z := zone(limit)
	c.offset_left = z.position.x
	c.offset_right = z.end.x - view().x

func _resized() -> void:
	var now := view()
	if now != _view:
		_view = now
		_announce()

func _input(_e: InputEvent) -> void:
	stir()

func _process(_dt: float) -> void:
	if not trial():
		_throttle()

func rate(has_focus: bool, playing: bool, still: bool) -> int:
	if not calm:
		return cap
	if not has_focus:
		return AWAY_FPS
	if not playing or still:
		return mini(cap, CALM_FPS) if cap > 0 else CALM_FPS
	return cap

func _throttle() -> void:
	var most := rate(get_tree().root.has_focus(), Game.has_game(), Time.get_ticks_msec() - _stirred > CALM_AFTER)
	if Engine.max_fps != most:
		Engine.max_fps = most

func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and window == "windowed" and not trial():
		var w := get_tree().root
		if w.mode == Window.MODE_WINDOWED and w.size != size:
			size = w.size
			var cfg := ConfigFile.new()
			cfg.load(SETTINGS)
			cfg.set_value(SECTION, "size", size)
			cfg.save(SETTINGS)
