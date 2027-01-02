extends CanvasLayer

const PANELS := ["decisions", "cabinet", "economy", "exchange", "budget", "law", "powers", "society", "people", "intel", "foreign", "military", "climate", "tech", "interest", "chronicle", "guide", "tools", "minds", "settings", "country", "region"]
var root := Control.new()
var hud: Control
var menu: Menu
var _modal: Control
var _battle: Control
var _turned := -1
var _toasts := Toasts.new()

func _ready() -> void:
	root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.theme = Look.theme
	add_child(root)
	_toasts.level = func() -> String: return Toasts.STAGE if _battle else Toasts.WINDOW if _modal else Toasts.SOLID
	_build()
	Game.game_changed.connect(_build)
	Game.defs_ready.connect(_build)
	Game.open_panel.connect(_open)
	Game.notice.connect(toast)
	Game.turn_finished.connect(_after_turn)
	I18n.changed.connect(_build)
	get_window().files_dropped.connect(ScenarioShare.drop)
	Net.lost.connect(func(reason: String) -> void: toast(Kit.t("net." + reason), true))

func _build() -> void:
	close_modal()
	for x in [hud, menu, _battle]:
		if x:
			x.queue_free()
	_battle = null
	hud = null
	menu = null
	if Game.has_game():
		hud = Shell.new()
		root.add_child(hud)
	else:
		menu = Menu.new()
		root.add_child(menu)
	if _toasts.get_parent():
		_toasts.get_parent().remove_child(_toasts)
	root.add_child(_toasts)

func toast(s: String, bad := false) -> void:
	if s != "":
		_toasts.say(s, bad)

func close_modal() -> void:
	if _modal:
		Sound.play("ui.close")
		_modal.queue_free()
		_modal = null
		if is_instance_valid(hud):
			hud.cover(false)

func modal(title: String, inner: Control, width := 620.0, height := 0.0, paper := false) -> void:
	close_modal()
	_modal = Control.new()
	_modal.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var shade := ColorRect.new()
	shade.color = Look.SHADE
	shade.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	shade.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			close_modal())
	_modal.add_child(shade)
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	center.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_modal.add_child(center)
	var room := root.get_viewport_rect().size
	var c := Kit.col(10)
	if not paper:
		var head := Kit.row([Kit.wide(Kit.text(title, 28, Look.TEXT, Look.condensed_bold) if inner is PanelBase else Kit.text(title, 15, Look.TEXT_DIM, Look.ui_bold)), Kit.cross(close_modal)])
		c.add_child(head)
	inner.size_flags_vertical = Control.SIZE_EXPAND_FILL
	if height > 0:
		c.add_child(inner)
	else:
		var s := Kit.scroll(inner)
		c.add_child(s)
		var fit := func() -> void:
			if is_instance_valid(s):
				s.custom_minimum_size.y = minf(inner.get_combined_minimum_size().y + 4, room.y * 0.76)
		inner.minimum_size_changed.connect(fit)
		inner.resized.connect(fit)
		fit.call_deferred()
	var p := PanelContainer.new()
	if paper:
		p.add_theme_stylebox_override("panel", Look.box(Newspaper._sheet(), Newspaper._sheet(), 0, 30) if inner is Newspaper else Look.box(Look.PAPER, Look.INK, 0, 26))
	else:
		p.add_theme_stylebox_override("panel", Look.plate("window", 40, 32))
	p.add_child(c)
	p.custom_minimum_size = Vector2(minf(width, room.x - 40), minf(height, room.y - 60))
	p.add_to_group(Toasts.WINDOW)
	p.add_to_group(Toasts.STAGE)
	center.add_child(p)
	root.add_child(_modal)
	if is_instance_valid(hud):
		hud.cover(true)
	root.move_child(_toasts, -1)

func _fight(id: int) -> void:
	close_modal()
	if _battle:
		_battle.queue_free()
	_battle = load("res://ui/battle/view.gd").new()
	var view := _battle
	view.closed.connect(func() -> void:
		view.queue_free()
		if _battle == view:
			_battle = null)
	root.add_child(Stage.around(view, Stage.FIELD))
	root.move_child(_toasts, -1)
	view.start(id)

func _situation() -> void:
	close_modal()
	if _battle:
		_battle.queue_free()
	_battle = load("res://ui/crisis/view.gd").new()
	var view := _battle
	view.closed.connect(func() -> void:
		view.queue_free()
		if _battle == view:
			_battle = null
			Game.refresh())
	root.add_child(Stage.around(view))
	root.move_child(_toasts, -1)
	view.start()

func _ask(ids: Array, then: Callable, last := false) -> void:
	var w := CallWindow.create(hud.inbox, ids, last)
	var go := func() -> void:
		close_modal()
		then.call()
	w.closed.connect(go, CONNECT_ONE_SHOT | CONNECT_DEFERRED)
	w.passed.connect(go, CONNECT_ONE_SHOT | CONNECT_DEFERRED)
	modal(Kit.t("ui.inbox.last" if last else "ui.inbox.title") if ids.size() < 2 else Kit.t("ui.inbox.many", {"k": 1, "n": ids.size()}), w, Matter.WIDE)

func _pass() -> void:
	_turned = Game.date()
	await Game.end_turn()

func _end_turn() -> void:
	if Game.busy or not hud or await Guided.holds():
		return
	var ids: Array = hud.inbox.pressing().map(func(x: Dictionary) -> String: return x.id)
	if ids.is_empty():
		await _pass()
		hud.turn_state()
	else:
		_ask(ids, func() -> void:
			await _pass()
			hud.turn_state(), true)

func _night(a: Dictionary, now := false) -> Control:
	close_modal()
	if _battle:
		_battle.queue_free()
	_battle = load("res://ui/night/view.gd").new()
	var view := _battle
	view.closed.connect(func() -> void:
		view.queue_free()
		if _battle == view:
			_battle = null)
	root.add_child(Stage.around(view, Screen.RATIOS.wide))
	root.move_child(_toasts, -1)
	view.start(int(a.get("country", Game.me())), {"date": int(a.date), "kind": a.kind} if a.has("date") else {}, now or a.has("now"))
	return view

func _voted() -> Dictionary:
	var r: Dictionary = await Net.ask("politics.elections", {"country": Game.me()})
	if not r.ok:
		return {}
	for x: Dictionary in r.result.past:
		if x.get("night", false) and int(x.date) >= _turned:
			return x
	return {}

func _lesson() -> void:
	close_modal()
	if _battle:
		_battle.queue_free()
	_battle = load("res://ui/lesson/view.gd").new()
	var view := _battle
	view.closed.connect(func() -> void:
		view.queue_free()
		if _battle == view:
			_battle = null)
	root.add_child(Stage.around(view))
	root.move_child(_toasts, -1)
	view.start()

func _open(name: String, a: Dictionary) -> void:
	match name:
		"inbox":
			if hud:
				_ask([str(a.call)] if a.has("call") else hud.inbox.ids(str(a.get("class", ""))), func() -> void: pass)
		"end_turn":
			_end_turn()
		"find":
			if hud:
				hud.find()
		"battle":
			_fight(int(a.battle))
		"crisis":
			_situation()
		"night":
			_night(a)
		"lesson":
			_lesson()
		"action":
			var f := ActionForm.create(a.action, a.get("params", {}), a.get("text", []))
			f.done.connect(func(_o: Dictionary) -> void: close_modal())
			f.cancelled.connect(close_modal)
			modal(Game.action_text(a.action), f)
		"sheet":
			modal(str(a.title), a.inner, 860)
		"scenario":
			_form(Kit.t("scenario.received"), ScenarioSheet.create(a.scenario))
		"premise":
			_form(Kit.t("premise.title"), PremiseForm.create())
		"compare":
			var f := CompareForm.create()
			f.closed.connect(close_modal)
			modal(Kit.t("compare.title"), f, 980, 860)
		"step":
			_form(Kit.t("scenario.add." + str(a.kind)), StepForm.create(a.kind, a.get("step", {})))
		"moment":
			_form(Kit.t("scenario.moment"), MomentForm.create(int(a.get("index", -1))))
		"entity":
			_entity(str(a.id))
		"talk":
			modal(Kit.t("ui.talk"), Talk.create(str(a.person), str(a.get("lay", ""))), 1120, 0)
		"press":
			modal("", Newspaper.create(int(a.get("date", Game.date() - 1)), close_modal), 1180, 900, true)
		"wall":
			if hud:
				close_modal()
				hud.hang(true)
				if a.has("take"):
					hud.walls.take(str(a.take))
		"finale":
			var f := Finale.new()
			f.stay.connect(close_modal)
			f.leave.connect(func() -> void:
				await Net.ask("game.save", {"name": "%s %s" % [Game.status.meta.name, I18n.date(Game.date())], "played": Game.played()})
				Game.status = {}
				Game.game_changed.emit())
			modal("", f, 1080, 840, true)
		"menu":
			modal(Kit.t("ui.game_menu"), GameMenu.new(), 420)
		"settings":
			var p: PanelBase = load("res://ui/panels/settings.gd").new()
			p.args = a
			p.tab = a.get("tab", "")
			p.aside = true
			modal(p.title(), p, 980, 800)
		_:
			if hud and name in PANELS:
				close_modal()
				hud.open(name, a)

func _form(title: String, f: Control) -> void:
	f.closed.connect(close_modal)
	modal(title, f, 760)

func _entity(id: String) -> void:
	var n := id.get_slice(":", 1)
	match id.get_slice(":", 0):
		"person": _open("people", {"tab": "card", "person": id})
		"country": _open("country", {"country": int(n)})
		"region":
			Game.select(id)
			_open("region", {"region": int(n)})
		"party": _open("law", {"tab": "parliament"})
		"media": _open("people", {"tab": "media"})
		"firm": _open("economy", {"tab": "firms", "firm": id})
		_: _open("people", {"tab": "list", "near": id})

func _reading() -> bool:
	return is_instance_valid(_modal) and not _modal.find_children("*", "Newspaper", true, false).is_empty()

func _after_turn(stopped: int) -> void:
	if not hud or _battle or Game.status.get("auto", false):
		return
	if Game.mode() != "play":
		if stopped >= 0:
			toast(Kit.t("ui.stopped"))
	else:
		var vote := await _voted() if _turned >= 0 and hud else {}
		if not vote.is_empty():
			await _night(vote, true).closed
			if not hud:
				return
		await hud.inbox.check()
		while _reading():
			await _modal.tree_exited
			if not hud:
				return
		var ids: Array = hud.inbox.urgent().map(func(x: Dictionary) -> String: return x.id)
		if ids.is_empty():
			Guided.show()
			if stopped >= 0:
				_toasts.say(Kit.t("ui.stopped"), false, true)
		else:
			_ask(ids, Guided.show)

func _key(i: int) -> void:
	if i < hud.RAIL.size():
		hud.toggle(hud.RAIL[i])

func _input(e: InputEvent) -> void:
	if hud and not _modal and not _battle and e is InputEventKey and e.pressed and not e.echo and e.ctrl_pressed and e.keycode == KEY_K:
		hud.find()
		get_viewport().set_input_as_handled()

func _unhandled_input(e: InputEvent) -> void:
	if e.is_action_pressed("ui_cancel"):
		if _modal:
			close_modal()
		elif hud and (hud.is_open() or hud.hung):
			hud.close()
		elif hud:
			_open("menu", {})
		get_viewport().set_input_as_handled()
	elif hud and not _modal and e is InputEventKey and e.pressed and not e.echo:
		if e.keycode == KEY_ENTER or e.keycode == KEY_KP_ENTER:
			_end_turn()
		elif e.keycode == KEY_Q and not e.ctrl_pressed:
			hud.toggle("decide")
		elif e.keycode == KEY_0:
			_key(9)
		elif e.keycode >= KEY_1 and e.keycode <= KEY_9:
			_key(e.keycode - KEY_1)
