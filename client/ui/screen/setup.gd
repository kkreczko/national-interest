class_name ScreenSetup
extends VBoxContainer

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 12)
	_draw_all()

func _draw_all() -> void:
	Kit.clear(self)
	add_child(Kit.heading(Kit.t("screen.window")))
	_words("screen.window", Screen.WINDOWS, "window")
	if DisplayServer.get_name() == "Wayland":
		_note(Kit.t("screen.monitor.wayland"))
	elif DisplayServer.get_screen_count() > 1:
		_monitors()
	if Screen.window == "windowed":
		var sizes := Screen.sizes()
		_choice(Kit.t("screen.size"), sizes.map(_across), sizes.find(Screen.size), func(i: int) -> void: Screen.keep("size", sizes[i]))
	else:
		var s := DisplayServer.screen_get_size(get_window().current_screen)
		_note(Kit.t("screen.size.full", {"w": s.x, "h": s.y}))
	_words("screen.vsync", Screen.VSYNCS, "vsync")
	_choice(Kit.t("screen.cap"), Screen.CAPS.map(func(n: int) -> String: return str(n) if n > 0 else Kit.t("screen.cap.off" if Screen.vsync == "off" else "screen.cap.none")), maxi(Screen.CAPS.find(Screen.cap), 0), func(i: int) -> void: Screen.keep("cap", Screen.CAPS[i]))
	_switch("screen.calm", "calm")
	_note(Kit.t("screen.calm.about"))
	add_child(Kit.heading(Kit.t("screen.interface")))
	var looks: Array = Looks.KEPT.keys()
	_choice(Kit.t("screen.look"), looks.map(func(k: String) -> String: return Kit.t("screen.look." + k)), looks.find(Looks.kept()), func(i: int) -> void:
		Looks.keep(looks[i])
		_draw_all.call_deferred())
	if OS.has_environment("NI_LOOK"):
		_note(Kit.t("screen.look.forced"))
	elif Looks.KEPT[Looks.kept()] != Look.look:
		_note(Kit.t("screen.look.next"))
	_choice(Kit.t("screen.scale"), Screen.scales.map(func(k: float) -> String: return I18n.percent(k, 0) if Screen.scales == Screen.SCALES else Kit.t("shell.scale.%d" % Screen.scales.find(k))), maxi(Screen.scales.find(Screen.scale), 0), func(i: int) -> void: Screen.keep("scale", Screen.scales[i]))
	_words("screen.width", Screen.WIDTHS, "width")
	_note(Kit.t("screen.width.about"))
	if Look.look != "d":
		_words("screen.panels", Screen.PANELS, "panels")
		_note(Kit.t("screen.panels.about"))
	add_child(Kit.heading(Kit.t("screen.map")))
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	_choice(Kit.t("ui.quality"), range(4).map(func(i: int) -> String: return Kit.t("ui.quality.%d" % i)), clampi(int(cfg.get_value("map", "quality", 2)), 0, 3), func(i: int) -> void: get_tree().call_group("map", "set_quality", i))
	_choice(Kit.t("screen.render"), Screen.RENDERS.map(func(k: float) -> String: return Kit.t("screen.render.full") if k >= 1.0 else I18n.percent(k, 0)), maxi(Screen.RENDERS.find(Screen.render), 0), func(i: int) -> void: Screen.keep("render", Screen.RENDERS[i]))
	_switch("screen.edge", "edge")

func _across(s: Vector2i) -> String:
	return "%d × %d" % [s.x, s.y]

func _monitors() -> void:
	var names := [Kit.t("screen.monitor.any")]
	for i in DisplayServer.get_screen_count():
		var s := DisplayServer.screen_get_size(i)
		names.append(Kit.t("screen.monitor.one", {"n": i + 1, "w": s.x, "h": s.y}))
	_choice(Kit.t("screen.monitor"), names, Screen.monitor + 1 if Screen.monitor < DisplayServer.get_screen_count() else 0, func(i: int) -> void: Screen.keep("monitor", i - 1))

func _words(key: String, options: Array, what: String) -> void:
	_choice(Kit.t(key), options.map(func(x: Variant) -> String: return Kit.t("%s.%s" % [key, x])), maxi(options.find(Screen.get(what)), 0), func(i: int) -> void:
		Screen.keep(what, options[i])
		_draw_all.call_deferred())

func _choice(label: String, items: Array, at: int, f: Callable) -> void:
	var o := OptionButton.new()
	for i: String in items:
		o.add_item(i)
	o.select(at)
	o.item_selected.connect(f)
	add_child(Kit.row([Kit.wide(Kit.text(label)), o]))

func _switch(key: String, what: String) -> void:
	var b := CheckButton.new()
	b.text = Kit.t(key)
	b.button_pressed = Screen.get(what)
	b.toggled.connect(func(on: bool) -> void: Screen.keep(what, on))
	add_child(b)

func _note(s: String) -> void:
	add_child(Kit.para(s, 14, Look.TEXT_DIM))
