extends Node

const Watch := preload("res://dev/watch.gd")
const SHAPES := [Vector2i(1600, 900), Vector2i(1920, 1080), Vector2i(2560, 1600), Vector2i(2560, 1080), Vector2i(3440, 1440), Vector2i(5120, 1440), Vector2i(1280, 720)]
const LOOKED := [Vector2i(1920, 1080), Vector2i(3440, 1440), Vector2i(5120, 1440)]
var _wrong := 0
var _views := 0
var _faults := {}
var _key := RegEx.create_from_string("^[a-z_]+(\\.[a-z_0-9]+)+$")

func _ready() -> void:
	Watch.start()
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

func _settled(body: Control) -> void:
	for i in 400:
		await get_tree().process_frame
		if i > 6 and body.get_child_count() > 0 and not body.get_children().any(func(c: Node) -> bool: return c.has_meta("old")):
			break
	await _frames(6)

func _check(where: String, root: Control) -> void:
	for c: Node in root.find_children("*", "Control", true, false):
		if c.is_visible_in_tree():
			var drawn: Dictionary = c.get_meta(Drawn.KEY, {})
			for words: String in drawn:
				_fault("%s: the drawn \"%s\" is cut to %d pixels" % [where, words, drawn[words]])
		if not (c is Label or c is Button) or not c.is_visible_in_tree() or c.text.strip_edges() == "":
			continue
		if _key.search(c.text) or c.text.contains("{") and c.text.contains("}"):
			_fault("%s: no text for %s" % [where, c.text])
		var font: Font = c.get_theme_font("font")
		var tall: int = c.get_theme_font_size("font_size")
		if c is Label and c.clip_text and c.autowrap_mode != TextServer.AUTOWRAP_OFF and c.get_visible_line_count() < c.get_line_count():
			_fault("%s: \"%s\" shows %d of %d lines" % [where, c.text.left(60), c.get_visible_line_count(), c.get_line_count()])
		var most: float = c.size.x + 1.0
		var wraps: bool = c.autowrap_mode != TextServer.AUTOWRAP_OFF
		if c is Button:
			most -= c.get_theme_stylebox("normal").get_minimum_size().x
		for line: String in (c.text.replace("\n", " ") if wraps else c.text).split(" " if wraps else "\n"):
			if wraps and (line.contains("/") or line.contains("\\")):
				continue
			if font.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, tall).x > most and (wraps or c.clip_text or c is Label and c.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING):
				_fault("%s: \"%s\" is cut to %d pixels" % [where, c.text.left(60), most])
				break

func _fault(line: String) -> void:
	if not _faults.has(line):
		_faults[line] = true
		_say(line, false)

func _held(hud: Control, name: String) -> Control:
	return hud._find(name) if hud is Hud else hud._page

func _tour(hud: Control, names: Array) -> void:
	Screen.keep("width", "wide")
	Screen.keep("panels", 1)
	for l: String in ["en", "pl"]:
		I18n.lang = l
		await Net.ask("game.settings", {"lang": l})
		for name: String in names:
			var probe: PanelBase = load("res://ui/panels/%s.gd" % name).new()
			var tabs: Array = probe.tabs()
			probe.free()
			for t: String in (tabs if not tabs.is_empty() else [""]):
				hud.open(name, {"tab": t, "country": Game.me(), "region": 40})
				var body: Control = _held(hud, name).panel.body
				await _settled(body)
				for s: Vector2i in LOOKED:
					await _shape(s)
					var need := body.get_combined_minimum_size().x
					var has: float = body.get_parent().get_parent().size.x - 14.0
					var where := "%s/%s in %s at %s" % [name, t, l, s]
					if need > has + 1.0:
						_fault("%s: the contents need %d pixels and have %d" % [where, need, has])
					_check(where, _held(hud, name))
					if hud is Shell:
						_check(where + ", contents", hud._contents)
						_check(where + ", rail", hud._rail)
				_views += 1
		Game.open_panel.emit("settings", {"tab": ""})
		var page: PanelBase = get_tree().root.find_children("*", "PanelBase", true, false).filter(func(x: Node) -> bool: return x.get_script().resource_path.ends_with("settings.gd"))[0]
		for t: String in page.tabs():
			page.tab = t
			page.reload()
			await _settled(page.body)
			_check("settings/%s in %s" % [t, l], page)
			_views += 1
		_ui().close_modal()
	I18n.lang = "en"
	await Net.ask("game.settings", {"lang": "en"})

func _ui() -> Node:
	return get_child(0)

func _fields() -> void:
	var before: String = I18n.lang
	var box := VBoxContainer.new()
	var other := LineEdit.new()
	var field := NumberField.new()
	field.max_value = 100.0
	field.step = 0.1
	field.suffix = "mies."
	add_child(box)
	box.add_child(other)
	box.add_child(field)
	var line := field.get_line_edit()
	for l: String in ["pl", "en"]:
		I18n.lang = l
		var point := "," if l == "pl" else "."
		field.value = 0.0
		await _frames()
		field.value = 7.3
		await _frames()
		_say("a number field shows 7.3 in %s" % l, line.text == "7%s3 mies." % point, line.text)
		line.grab_focus()
		line.edit()
		await _frames()
		other.grab_focus()
		await _frames()
		_say("leaving a field without a change keeps its number in %s" % l, is_equal_approx(field.value, 7.3), field.value)
		line.grab_focus()
		line.edit()
		await _frames()
		line.text = "3%s7" % point
		line.text_submitted.emit(line.text)
		await _frames()
		_say("a typed number is read in %s" % l, is_equal_approx(field.value, 3.7), field.value)
		line.text = "4%s5" % point
		other.grab_focus()
		await _frames()
		_say("a number left in the field is read in %s" % l, is_equal_approx(field.value, 4.5), field.value)
	I18n.lang = before
	box.queue_free()

func _messages(hud: Hud) -> void:
	var box: Toasts = _ui()._toasts
	Screen.keep("panels", 0)
	for s: Vector2i in SHAPES:
		await _shape(s)
		for stage: String in ["map", "panel", "window"]:
			hud.open("economy" if stage == "panel" else "cabinet")
			if stage == "map":
				while hud.is_open():
					hud.close()
			if stage == "window":
				Game.open_panel.emit("settings", {})
			await _frames(6)
			for i in 3:
				Game.notice.emit("The turn stopped: something important happened.", false)
			await _frames(6)
			_say("%s, %s: one event gives one message" % [s, stage], box.get_child_count() == 1, box.get_child_count())
			var mine := box.get_global_rect()
			var hit := box._solid(box.level.call()).filter(func(r: Rect2) -> bool: return r.intersects(mine))
			_say("%s, %s: the message covers nothing" % [s, stage], hit.is_empty() and Screen.zone().encloses(mine), [mine, hit])
			Kit.clear(box)
			_ui().close_modal()

func _shell(hud: Shell) -> void:
	for size: int in Screen.scales.size():
		Screen.keep("scale", Screen.scales[size])
		for s: Vector2i in SHAPES:
			await _shape(s)
			var where := "%s at size %d" % [s, size]
			while hud.is_open():
				hud.close()
			await _frames(6)
			_say("%s: without a page the map is free up to the desk" % where, Game.covered == 0.0 and not hud.inbox.slim, Game.covered)
			for name: String in ["cabinet", "budget", "society", "foreign", "military", "interest"]:
				hud.open(name)
				await _frames(6)
				var page: Rect2 = hud._page.get_global_rect()
				var parts := [hud._rail, hud._contents, hud._page, hud._desk].map(func(c: Control) -> Rect2: return c.get_global_rect().grow(-1.0))
				if hud._told.visible:
					parts.append(hud._told.get_global_rect().grow(-3.0))
				var clash := []
				for i in parts.size():
					for j in range(i + 1, parts.size()):
						if parts[i].intersects(parts[j]):
							clash.append([i, j, parts[i], parts[j]])
				_say("%s: nothing covers anything beside %s" % [where, name], clash.is_empty() and Screen.zone().grow(1.0).encloses(page), clash if not clash.is_empty() else page)
			_say("%s: explanation has a column where there is room" % where, hud._told.visible == (Screen.zone().size.x >= Shell.DOCKED) and hud._told.visible == Cards.dock.has_area(), Screen.zone())
			hud.toggle("force")
			hud.close()
	Screen.keep("scale", Screen.scales[Look.form.usual])
	var names := []
	for d: Dictionary in Book.DOMAINS:
		for a: Dictionary in d.areas:
			if a.of != "press" and a.of not in names:
				names.append(a.of)
	await _tour(hud, names + ["country", "region", "minds"])
	_say("views looked at: %d" % _views, _views > 150)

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
	await _fields()
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": "Screen"}))
	await _frames(10)
	if Look.look == "d":
		await _shell(get_tree().root.find_children("*", "Shell", true, false)[0])
		print("wrong: ", _wrong)
		get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
		Watch.finish(get_tree(), _wrong)
		return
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
	await _messages(hud)
	await _tour(hud, Hud.RAIL.filter(func(n: String) -> bool: return n != "press") + ["country", "region", "minds"])
	await Watch.entered(await Game.new_game({"mode": "editor", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": "Screen"}))
	await _frames(10)
	hud = get_tree().root.find_children("*", "Hud", true, false).filter(func(h: Node) -> bool: return not h.is_queued_for_deletion())[0]
	Screen.keep("panels", 0)
	for s: Vector2i in [Vector2i(3440, 1440), Vector2i(5120, 1440)]:
		await _shape(s)
		hud.open("tools")
		hud.open("cabinet")
		hud.god.open_group("nature")
		hud.god.choose("god.weather")
		await _frames(20)
		_say("%s: the editor holds a panel beside its tools" % s, hud._drawers.size() == 2, hud._drawers.size())
		var parts := [hud.god._strip, hud.god._card, hud._layers, hud._row].map(func(c: Control) -> Rect2: return c.get_global_rect())
		var clash := []
		for i in parts.size():
			for j in range(i + 1, parts.size()):
				if parts[i].intersects(parts[j]):
					clash.append([i, j, parts[i], parts[j]])
		_say("%s: nothing of the editor covers anything" % s, clash.is_empty() and parts.all(func(r: Rect2) -> bool: return r.end.x <= Screen.zone().end.x + 1.0 and r.end.y <= Screen.view().y + 1.0), clash)
		hud.god.close()
	await _tour(hud, ["tools"])
	_say("views looked at: %d" % _views, _views > 150)
	Screen.keep("panels", 1)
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
	Watch.finish(get_tree(), _wrong)
