extends Node

const SHAPES := [Vector2i(1600, 900), Vector2i(1920, 1080), Vector2i(2560, 1600), Vector2i(2560, 1080), Vector2i(3440, 1440), Vector2i(5120, 1440), Vector2i(1280, 720)]
var _wrong := 0

func _ready() -> void:
	add_child(load("res://ui/ui.tscn").instantiate())
	Game.defs_ready.connect(_run)
	Net.start_local()

func _say(what: String, ok: bool, seen: Variant = "") -> void:
	print("ok    " if ok else "WRONG ", what, "" if ok else "  " + str(seen))
	if not ok:
		_wrong += 1

func _frames(n := 4) -> void:
	for i in n:
		await get_tree().process_frame

func _shape(s: Vector2i) -> void:
	get_window().size = s
	await _frames()

func _widths(hud: Hud) -> void:
	await _shape(Vector2i(5120, 1440))
	Screen.keep("width", "wide")
	var names: Array = Hud.RAIL.filter(func(n: String) -> bool: return n != "press")
	for l: String in ["en", "pl"]:
		I18n.lang = l
		await Net.ask("game.settings", {"lang": l})
		for name: String in names:
			var probe: PanelBase = load("res://ui/panels/%s.gd" % name).new()
			var tabs: Array = probe.tabs()
			probe.free()
			for t: String in (tabs if not tabs.is_empty() else [""]):
				hud.open(name, {"tab": t})
				var body: Control = hud._find(name).panel.body
				for i in 200:
					await get_tree().process_frame
					if i > 6 and body.get_child_count() > 0:
						break
				await _frames(3)
				var need := body.get_combined_minimum_size().x
				var has: float = body.get_parent().get_parent().size.x - 14.0
				if need > has + 1.0:
					_say("%s/%s in %s fits its panel" % [name, t, l], false, "%d of %d" % [need, has])
	I18n.lang = "en"

func _run() -> void:
	Screen.width = "wide"
	Screen.panels = 0
	for s: Vector2i in SHAPES:
		await _shape(s)
		for w: String in Screen.WIDTHS:
			Screen.keep("width", w)
			var v := Screen.view()
			var z := Screen.zone()
			_say("%s %s: the zone is centred and inside the view" % [s, w], absf(z.get_center().x - v.x * 0.5) <= 1.0 and z.position.x >= 0.0 and z.end.x <= v.x, z)
			_say("%s %s: the zone keeps its shape" % [s, w], w == "full" and z.size.x == v.x or w != "full" and z.size.x <= maxf(v.y * Screen.RATIOS[w], Screen.NARROWEST) + 48.0, z)
	Screen.keep("width", "wide")
	await Game.new_game({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": "Screen"})
	await _frames(10)
	var hud: Hud = get_tree().root.find_children("*", "Hud", true, false)[0]
	for want: Array in [[Vector2i(1600, 900), 1], [Vector2i(3440, 1440), 2], [Vector2i(5120, 1440), 2]]:
		await _shape(want[0])
		for name: String in ["cabinet", "budget", "society", "military"]:
			hud.open(name)
			await _frames()
		_say("%s holds %d panels side by side" % want, hud._drawers.size() == want[1], hud._drawers.size())
		_say("%s: the newest panel is open" % want[0], hud._drawers[-1].key == "military", hud._drawers.map(func(d: Drawer) -> String: return d.key))
		var end: float = hud._drawers[-1].get_global_rect().end.x
		_say("%s: the panels end inside the zone" % want[0], end <= Screen.zone().end.x + 1.0 and absf(end - Game.covered) < 2.0, [end, Game.covered])
	hud._drawers[0].pinned = true
	var kept: String = hud._drawers[0].key
	hud.open("people")
	hud.open("tech")
	_say("a pinned panel stays", hud._find(kept) != null, hud._drawers.map(func(d: Drawer) -> String: return d.key))
	await _shape(Vector2i(1600, 900))
	_say("a narrower window drops panels that no longer fit", hud._drawers.size() == 1, hud._drawers.size())
	await _shape(Vector2i(5120, 1440))
	Screen.keep("width", "full")
	for name: String in ["cabinet", "budget", "society"]:
		hud.open(name)
	_say("the whole screen holds three panels", hud._drawers.size() == 3, hud._drawers.size())
	Screen.keep("panels", 1)
	_say("the limit of one panel is kept", hud._drawers.size() == 1, hud._drawers.size())
	hud.toggle("society")
	_say("the medal closes its panel", not hud.is_open() and Game.covered == 0.0, Game.covered)
	await _widths(hud)
	Screen.cap = 144
	Screen.calm = true
	_say("another window in front: 30 frames", Screen.rate(false, true, false) == 30)
	_say("the menu and reading: 60 frames", Screen.rate(true, false, false) == 60 and Screen.rate(true, true, true) == 60)
	_say("play: the chosen limit", Screen.rate(true, true, false) == 144)
	Screen.cap = 30
	_say("the rest never raises the limit", Screen.rate(true, true, true) == 30 and Screen.rate(false, true, true) == 30)
	Screen.calm = false
	Screen.cap = 0
	_say("without the rest nothing is limited", Screen.rate(false, false, true) == 0)
	Screen.keep("cap", 120)
	Screen.keep("size", Vector2i(2560, 1080))
	var cfg := ConfigFile.new()
	cfg.load(Screen.SETTINGS)
	_say("settings are written", cfg.get_value("screen", "cap") == 120 and cfg.get_value("screen", "size") == Vector2i(2560, 1080) and cfg.get_value("screen", "panels") == 1)
	Game.open_panel.emit("settings", {"tab": "screen"})
	await _frames(6)
	var page: Array = get_tree().root.find_children("*", "ScreenSetup", true, false)
	_say("the settings show the screen page", page.size() == 1 and page[0].find_children("*", "OptionButton", true, false).size() >= 7)
	print("wrong: ", _wrong)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	get_tree().quit(1 if _wrong else 0)
