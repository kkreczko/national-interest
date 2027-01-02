extends Node

const Watch := preload("res://dev/watch.gd")
const STRIP := 0.9

var out := OS.get_environment("NI_SHOTS")
var steps: Array = []

func _ready() -> void:
	Watch.start()
	DirAccess.make_dir_recursive_absolute(out)
	if OS.has_environment("NI_SIZE"):
		var wh := OS.get_environment("NI_SIZE").split("x")
		get_window().mode = Window.MODE_WINDOWED
		get_window().size = Vector2i(int(wh[0]), int(wh[1]))
	add_child(load("res://ui/ui.tscn").instantiate())
	if OS.has_environment("NI_MAP"):
		add_child(load("res://map/map.tscn").instantiate())
	Game.notice.connect(func(t: String, bad: bool) -> void: print("MESSAGE ", "WRONG " if bad else "", t))
	Game.defs_ready.connect(_run)
	if OS.has_environment("NI_STUB"):
		Way.stub = JSON.parse_string(FileAccess.get_file_as_string(OS.get_environment("NI_STUB")))
	Net.start_local()

func _settled() -> void:
	for i in 900:
		await get_tree().process_frame
		var open := get_tree().root.find_children("*", "PanelBase", true, false).filter(func(p: PanelBase) -> bool: return p.is_visible_in_tree())
		if i > 4 and open.all(func(p: PanelBase) -> bool: return p.body.get_child_count() > 0 and not p.body.get_children().any(func(c: Node) -> bool: return c.has_meta("old"))):
			return

func _shot(name: String, wait := 1.2) -> void:
	await get_tree().create_timer(float(OS.get_environment("NI_WAIT")) if OS.has_environment("NI_WAIT") else wait).timeout
	await _frame(name)

func _frame(name: String) -> void:
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(out.path_join(name + ".png"))
	print("screenshot ", name)
	for s: ScrollContainer in get_tree().root.find_children("*", "ScrollContainer", true, false):
		if s.is_visible_in_tree() and s.get_child_count() > 0 and s.get_child(0) is Control:
			var over: float = s.get_child(0).get_combined_minimum_size().x - s.size.x
			if over > 1.0:
				print("TOO WIDE ", name, " by ", roundi(over), " ", _widest(s.get_child(0)))

func _widest(c: Control) -> String:
	var out := ""
	while true:
		var most: Control
		for k in c.get_children():
			if k is Control and k.visible and (most == null or k.get_combined_minimum_size().x > most.get_combined_minimum_size().x):
				most = k
		if most == null:
			return out + " " + str(c.get("text")).left(40)
		c = most
		out += "%s %d > " % [c.get_class(), c.get_combined_minimum_size().x]
	return out

func _point(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	get_viewport().push_input(e, true)

func _aim(to: Vector2, down := 0) -> void:
	for turn in 2:
		var e: InputEventMouse = InputEventMouseButton.new() if down != 0 else InputEventMouseMotion.new()
		e.position = to if turn == 0 else get_viewport().get_screen_transform() * to
		e.global_position = e.position
		if down != 0:
			e.button_index = MOUSE_BUTTON_LEFT
			e.pressed = down > 0
			if turn == 1:
				return
		if turn == 0:
			get_viewport().push_input(e, true)
		else:
			Input.parse_input_event(e)
	await get_tree().process_frame

func _reach(words: String, pull: PackedStringArray) -> void:
	for c in get_tree().root.find_children("*", "Control", true, false):
		if not (c is Label or c is Button) or c.text != words or not c.is_visible_in_tree():
			continue
		var at: Vector2 = c.get_global_rect().get_center()
		await _aim(at)
		if pull.size() == 2:
			_aim(at, 1)
			for i in 12:
				await _aim(at + Vector2(int(pull[0]), int(pull[1])) * (i + 1) / 12.0)
			await get_tree().create_timer(0.6).timeout
		return
	print("MESSAGE WRONG nothing to point at with the words ", words)

func _type(words: String) -> void:
	for f: NumberField in get_tree().root.find_children("*", "NumberField", true, false):
		if not f.is_visible_in_tree():
			continue
		var up: Node = f.get_parent()
		while up != null and not up is ScrollContainer:
			up = up.get_parent()
		if up != null:
			up.ensure_control_visible(f)
			await get_tree().create_timer(0.3).timeout
		var line := f.get_line_edit()
		line.grab_focus()
		line.select_all()
		var keys: Array = Array(words.split("")).map(func(c: String) -> Array: return [KEY_NONE, c.unicode_at(0)]) + [[KEY_ENTER, 0]]
		for k: Array in keys:
			for down in [true, false]:
				var e := InputEventKey.new()
				e.keycode = k[0]
				e.unicode = k[1]
				e.pressed = down
				get_viewport().push_input(e, true)
			await get_tree().process_frame
		await get_tree().create_timer(2.5).timeout
		return
	print("MESSAGE WRONG no field to type ", words, " into")

func _strike(words: String) -> void:
	var parts := words.split("#")
	var left := int(parts[1]) if parts.size() > 1 else 1
	for c in get_tree().root.find_children("*", "Control", true, false):
		if not (c is Label or c is Button) or c.text != parts[0] or not c.is_visible_in_tree():
			continue
		left -= 1
		if left > 0:
			continue
		var up: Node = c.get_parent()
		while up != null and not up is ScrollContainer:
			up = up.get_parent()
		if up != null:
			up.scroll_vertical += int((c.global_position.y - up.global_position.y) / up.get_global_transform().get_scale().y) - 60
			await get_tree().create_timer(0.3).timeout
		var at: Vector2 = c.get_global_rect().get_center()
		_point(at)
		await get_tree().process_frame
		for down in [true, false]:
			var e := InputEventMouseButton.new()
			e.position = at
			e.global_position = at
			e.button_index = MOUSE_BUTTON_LEFT
			e.pressed = down
			get_viewport().push_input(e, true)
			await get_tree().process_frame
		return
	print("MESSAGE WRONG nothing to press with the words ", words)

func _hover(chain: PackedStringArray) -> void:
	Cards.close_all()
	await get_tree().create_timer(1.5).timeout
	for u in get_tree().root.find_children("*", "", true, false):
		if u.has_method("close_modal") and not OS.has_environment("NI_KEEP"):
			u.close_modal()
	await get_tree().create_timer(0.4).timeout
	var room := get_viewport().get_visible_rect()
	for i in chain.size():
		var at := Vector2.ZERO
		var from: Node = Cards.stack[i - 1] if i > 0 else get_tree().root
		if chain[i] == "name":
			var papers := get_tree().root.find_children("*", "Newspaper", true, false)
			from = papers[0] if not papers.is_empty() else from
		for c in from.find_children("*", "Control", true, false):
			if c is RichCard and i > 0:
				at = c.spot(chain[i])
			elif c is RichCard and chain[i] == "name" and c.is_visible_in_tree() and room.encloses(c.get_global_rect()):
				for word in c.words:
					if word.topic != "":
						at = c.global_position + word.rect.get_center()
						break
			elif str(c.get_meta("card", "")).match(chain[i]) and str(c.get_meta("card", "")) != "" and c.is_visible_in_tree() and room.encloses(c.get_global_rect()):
				at = c.get_global_rect().get_center()
			if at != Vector2.ZERO:
				break
		if at == Vector2.ZERO:
			print("MESSAGE WRONG nothing to hover over for ", chain[i])
			return
		_point(at)
		await get_tree().create_timer(1.0).timeout
		if Cards.stack.size() != i + 1:
			var under := get_viewport().gui_get_hovered_control()
			print("MESSAGE WRONG no card for ", chain[i], " at ", at, " over ", under.get_class() if under else "nothing", " ", under.get_path() if under else "")
			return
		if i < chain.size() - 1 or OS.has_environment("NI_PIN"):
			_point(Cards.stack[i].get_global_rect().position + Vector2(40, 14))
			await get_tree().create_timer(0.8).timeout

func _drag(points: Array) -> void:
	for i in points.size():
		var at := Vector2(points[i][0], points[i][1])
		_point(at)
		if i == 0 or i == points.size() - 1:
			var e := InputEventMouseButton.new()
			e.button_index = MOUSE_BUTTON_LEFT
			e.pressed = i == 0
			e.position = at
			e.global_position = at
			get_viewport().push_input(e, true)
		await get_tree().create_timer(0.2).timeout

func _power(x: Dictionary) -> void:
	await get_tree().create_timer(1.5).timeout
	for bar in get_tree().root.find_children("*", "GodBar", true, false):
		bar.open_group(str(x.get("group", "")))
		if x.has("power"):
			bar.choose(str(x.power), x.get("params", {}))
		for iso in x.get("states", []):
			bar._states[Game.defs.countries.find_custom(func(c: Dictionary) -> bool: return c.iso3 == iso)] = true
		for r in x.get("regions", []):
			bar.paint(int(r), true)
		if x.has("drag"):
			await _drag(x.drag)
		await get_tree().create_timer(2.0).timeout
		await _shot(OS.get_environment("NI_NAME") if OS.has_environment("NI_NAME") else "god")

func _press(words: String) -> bool:
	for b in get_tree().root.find_children("*", "Button", true, false):
		if b.text == words and b.is_visible_in_tree() and not b.disabled:
			b.pressed.emit()
			return true
	return false

func _lesson(x: Dictionary) -> void:
	_press(Kit.t("menu.lessons"))
	await _shot("lessons")
	await Watch.entered(await Game.open_lesson(str(x.id)))
	var view: Node = get_tree().get_first_node_in_group("lesson")
	var began := Time.get_ticks_msec()
	for i in x.picks.size():
		await _shot("lesson_%d_a" % (i + 1))
		if not view.pick(str(x.picks[i])):
			print("MESSAGE WRONG no choice ", x.picks[i])
			return
		if x.get("form", false):
			await _shot("lesson_%d_b" % (i + 1))
		while view.waits():
			_press(Kit.t("ui.do"))
			await get_tree().create_timer(0.5).timeout
			if x.get("wait", false) and Time.get_ticks_msec() - began > 15000:
				x.wait = false
				await _shot("lesson_wait")
		print("MESSAGE step ", i + 1, " took ", (Time.get_ticks_msec() - began) / 1000, " s")
		await _shot("lesson_%d_c" % (i + 1))
		for s in view.find_children("*", "ScrollContainer", true, false):
			s.scroll_vertical = 100000
		await _shot("lesson_%d_d" % (i + 1))
		began = Time.get_ticks_msec()
		if _press(Kit.t("lesson.next")):
			await get_tree().create_timer(2.0).timeout
	if x.get("free", false):
		_press(Kit.t("lesson.free"))
		await Watch.within(Game.game_changed, 60.0, "the lesson was not left for a free game")
		await _shot("lesson_free", 3.0)

func _run() -> void:
	var want := OS.get_environment("NI_ONLY").split(",", false)
	if OS.has_environment("NI_LANG"):
		I18n.lang = OS.get_environment("NI_LANG")
		I18n.changed.emit()
	if want.is_empty() or want.has("menu"):
		await _shot("menu")
	for page in ["scenarios", "lessons", "play", "record"]:
		if want.has(page):
			_press(Kit.t("menu." + page))
			if page == "play":
				Game.select("country:%d" % Game.defs.countries.find_custom(func(c: Dictionary) -> bool: return c.iso3 == "POL"))
			await _shot(page)
			for m in get_tree().root.find_children("*", "Menu", true, false):
				m._home()
	if OS.has_environment("NI_LESSON"):
		await _lesson(JSON.parse_string(OS.get_environment("NI_LESSON")))
		get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
		Watch.finish(get_tree())
		return
	var iso := OS.get_environment("NI_COUNTRY") if OS.has_environment("NI_COUNTRY") else "POL"
	var mode := OS.get_environment("NI_MODE") if OS.has_environment("NI_MODE") else "play"
	var p := {"mode": mode, "country": iso, "lang": I18n.lang, "turn_months": 3, "seed": int(OS.get_environment("NI_SEED")) if OS.has_environment("NI_SEED") else 7, "name": "Test"}
	if OS.has_environment("NI_PROGRAMME"):
		p.erase("country")
		p.programme = OS.get_environment("NI_PROGRAMME")
		p.enact = OS.get_environment("NI_ENACT") != "0"
	if OS.has_environment("NI_DRAFT"):
		var draft := OS.get_environment("NI_DRAFT")
		await ScenarioList.edit(JSON.parse_string(FileAccess.get_file_as_string(draft)) if draft.is_absolute_path() else {"id": draft, "mine": false}, "")
		Game.open_panel.emit("tools", {"tab": "countries"})
	elif OS.has_environment("NI_SAVE"):
		await Watch.entered(await Game.load_game(OS.get_environment("NI_SAVE")))
	else:
		await Watch.entered(await Game.new_game(p))
	var turns := int(OS.get_environment("NI_TURNS"))
	for i in turns:
		await Watch.turn()
	await Watch.deeds()
	if OS.has_environment("NI_BORDERS"):
		var q := {"action": "editor.border", "params": JSON.parse_string(OS.get_environment("NI_BORDERS")), "country": Game.me()}
		print("MESSAGE border ", JSON.stringify(await Net.ask("action.execute", q)).left(300))
		for i in maxi(1, int(OS.get_environment("NI_AFTER"))):
			await Watch.turn()
		await get_tree().create_timer(6.0).timeout
	if OS.has_environment("NI_FOCUS"):
		get_tree().call_group("map", "focus", OS.get_environment("NI_FOCUS"))
		await get_tree().create_timer(2.0).timeout
	if OS.has_environment("NI_LAYER"):
		Game.show_layer(OS.get_environment("NI_LAYER"))
	if OS.has_environment("NI_GOD"):
		await _power(JSON.parse_string(OS.get_environment("NI_GOD")))
	if OS.has_environment("NI_PREMISE"):
		PremiseForm._text = OS.get_environment("NI_PREMISE")
	if OS.has_environment("NI_SPEECH"):
		SpeechBox._text = OS.get_environment("NI_SPEECH")
		SpeechBox._country = Game.me()
	if OS.has_environment("NI_FIND"):
		Finder._last = OS.get_environment("NI_FIND")
	if OS.has_environment("NI_ASK"):
		AskBox._last = {"question": OS.get_environment("NI_ASK")}
	for w in want:
		if w in ["menu", "scenarios", "lessons", "play", "record"]:
			continue
		var parts := w.split("/")
		var a := {}
		if parts.size() > 1 and parts[1] != "":
			a.tab = parts[1]
		for x in parts.slice(2):
			var kv := x.split("=")
			a[kv[0]] = int(kv[1]) if kv[1].is_valid_int() else kv[1]
		var clicks: PackedStringArray = str(a.get("click", "")).split("+", false)
		a.erase("click")
		var presses: PackedStringArray = str(a.get("press", "")).split("+", false)
		a.erase("press")
		if a.has("iso"):
			a.country = Game.defs.countries.find_custom(func(c: Dictionary) -> bool: return c.iso3 == a.iso)
			a.erase("iso")
		var typed := str(a.get("typed", ""))
		a.erase("typed")
		var down := int(a.get("scroll", 0))
		a.erase("scroll")
		var tell: String = a.get("notice", "")
		a.erase("notice")
		var strip := int(a.get("strip", 0))
		a.erase("strip")
		var hold := int(a.get("wait", 0))
		a.erase("wait")
		var keep: bool = a.has("save")
		a.erase("save")
		var name: String = a.get("name", "")
		a.erase("name")
		if a.has("size"):
			Screen.keep("scale", Screen.SCALES[int(a.size)])
			a.erase("size")
			await get_tree().create_timer(1.0).timeout
		var said: String = a.get("say", "")
		a.erase("say")
		var spot: String = a.get("point", "")
		a.erase("point")
		var pull: PackedStringArray = str(a.get("pull", "")).split("x", false)
		a.erase("pull")
		var over: PackedStringArray = str(a.get("over", "")).split("x", false)
		a.erase("over")
		if a.has("params"):
			a.params = JSON.parse_string(a.params)
		if a.has("office"):
			var g: Dictionary = await Net.ask("politics.government", {"country": Game.me()})
			for o in g.result.offices:
				if str(o.id) == str(a.office) and o.person != null:
					a.person = "person:%d" % int(o.person.id)
			if not a.has("person"):
				print("MESSAGE WRONG nobody holds ", a.office, " ", JSON.stringify(g).left(200))
				a.person = "person:0"
			a.erase("office")
		if a.has("clear"):
			get_child(0).close_modal()
			a.erase("clear")
			await get_tree().process_frame
		if a.has("bare"):
			a.erase("bare")
			for s: Shell in get_tree().root.find_children("*", "Shell", true, false):
				s.close()
		if a.has("layer"):
			Game.show_layer(str(a.layer), {"good": str(a.of)} if a.has("of") else {})
			a.erase("layer")
			a.erase("of")
		if a.has("focus"):
			get_tree().call_group("map", "focus", str(a.focus))
			if a.has("near"):
				for m in get_tree().get_nodes_in_group("map"):
					m.rig.goal_reach = float(a.near)
			a.erase("focus")
			a.erase("near")
			await get_tree().create_timer(2.5).timeout
		var held := int(a.get("held", -1))
		a.erase("held")
		for n in get_tree().get_nodes_in_group("night"):
			n.closed.emit()
		if parts[0] != "-":
			Game.open_panel.emit(parts[0], a)
			await _settled()
		if held >= 0:
			for n in get_tree().get_nodes_in_group("night"):
				while is_instance_valid(n) and n.is_inside_tree() and not n.built:
					await get_tree().process_frame
				if is_instance_valid(n) and n.built:
					n.hold(held / 100.0)
		if keep:
			await get_tree().create_timer(1.5).timeout
			for page: Page in get_tree().root.find_children("*", "Page", true, false):
				for x: Dictionary in Export.charts(page.panel):
					print("saved ", Export.numbers(x), " and ", await Export.picture(x))
		if said != "":
			await get_tree().create_timer(1.5).timeout
			for t: Talk in get_tree().root.find_children("*", "Talk", true, false):
				t._input.text = said
				t._say()
		if tell != "":
			for i in 2:
				Game.notice.emit(tell, false)
		if hold > 0:
			await get_tree().create_timer(hold).timeout
		for t in clicks:
			await get_tree().create_timer(0.8).timeout
			for b in get_tree().root.find_children("*", "Button", true, false):
				if b.text == t and b.is_visible_in_tree():
					b.pressed.emit()
					break
		if down > 0:
			await get_tree().create_timer(0.8).timeout
			for s in get_tree().root.find_children("*", "ScrollContainer", true, false):
				if s.is_visible_in_tree():
					s.scroll_vertical = down
		if typed != "":
			await get_tree().create_timer(1.5).timeout
			await _type(typed)
		for t in presses:
			await get_tree().create_timer(0.8).timeout
			await _strike(t)
		if spot != "":
			await get_tree().create_timer(0.8).timeout
			await _reach(spot, pull)
		if over.size() == 2:
			await _aim(Vector2(int(over[0]), int(over[1])))
			await get_tree().create_timer(0.6).timeout
		if a.has("glide"):
			get_child(0).hud.glide()
		for i in strip:
			await _frame("%s_%d" % [name, i + 1])
			await get_tree().create_timer(STRIP).timeout
		if OS.has_environment("NI_HOVER"):
			await _hover(OS.get_environment("NI_HOVER").split(">", false))
		await _shot(OS.get_environment("NI_NAME") if OS.has_environment("NI_NAME") else name if name != "" else w.replace("/", "_").replace("=", "-").replace(":", "-"))
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree())
