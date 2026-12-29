class_name Menu
extends Control

const RECORD := 900.0

var _side := VBoxContainer.new()
var _column: VBoxContainer
var _page := VBoxContainer.new()
var _pick := -1
var _mode := "play"
var _models: Array = []
var _info := VBoxContainer.new()
var _at_home := false

func _ready() -> void:
	Screen.frame(self)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	if Look.look == "d":
		_side.free()
		_column = VBoxContainer.new()
		Cover.dress(self, _column)
	else:
		var p := PanelContainer.new()
		p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
		p.offset_right = 470
		p.offset_left = 26
		p.offset_top = 26
		p.offset_bottom = -26
		p.add_theme_stylebox_override("panel", Look.plate("sheet", 46, 40, 44))
		_side.add_theme_constant_override("separation", 10)
		p.add_child(_side)
		add_child(p)
	Game.selected.connect(_from_map)
	Updater.healthy()
	Updater.changed.connect(func() -> void:
		if _at_home:
			_home())
	_home()

func _home() -> void:
	_at_home = true
	_spread(0.0)
	if Look.look == "d":
		Kit.clear(_column)
		_side = Cover.front(_column)
	else:
		Kit.clear(_side)
		_side.add_child(Kit.gap(36))
		var name := Kit.text("National\nInterest", 66, Look.TEXT, Look.caps_bold)
		name.add_theme_constant_override("line_spacing", -22)
		_side.add_child(name)
		_side.add_child(Kit.line())
		_side.add_child(Kit.para(Kit.t("menu.tagline"), 19, Look.TEXT_DIM, Look.serif_italic))
		_side.add_child(Kit.gap(30))
	if Game.defs.is_empty():
		_side.add_child(Cover.padded(Kit.dim(Kit.t("menu.starting"), 16)) if Look.look == "d" else Kit.dim(Kit.t("menu.starting"), 16))
	else:
		_big("menu.play", func() -> void: _new("play"))
		_big("menu.scenarios", _scenarios)
		_big("menu.lessons", _lessons)
		_big("menu.observer", func() -> void: _new("observer"))
		_big("menu.editor", func() -> void: _new("editor"))
		_big("menu.load", _load)
		_big("menu.record", _record)
	_big("ui.settings", func() -> void: Game.open_panel.emit("settings", {}))
	_big("ui.quit", func() -> void:
		get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
		get_tree().quit())
	_update()

func _update() -> void:
	if not Updater.installed():
		return
	_side.add_child(Kit.fill())
	var c := Kit.col(6)
	var next := int(Updater.offer.get("build", 0))
	match Updater.state:
		"available":
			c.add_child(Kit.text(Kit.t("update.available", {"build": next}), 18, Look.TEXT, Look.caps_bold))
			c.add_child(Kit.dim(Kit.t("update.size", {"mb": maxi(1, int(Updater.size / 1048576.0))})))
			_notes(c)
			c.add_child(Kit.button(Kit.t("update.download"), Updater.fetch, true))
		"downloading":
			c.add_child(Kit.text(Kit.t("update.downloading", {"build": next, "percent": int(Updater.progress * 100.0)}), 16))
			c.add_child(Kit.bar(Updater.progress, Look.BLUE, 8, 360))
		"installing":
			c.add_child(Kit.text(Kit.t("update.installing", {"build": next}), 16))
		"ready":
			c.add_child(Kit.text(Kit.t("update.ready"), 18, Look.TEXT, Look.caps_bold))
			_notes(c)
			c.add_child(Kit.button(Kit.t("update.restart"), Updater.restart, true))
		"failed":
			c.add_child(Kit.dim(Kit.t("update.failed." + Updater.problem)))
			c.add_child(Kit.link(Kit.t("update.retry"), Updater.check, 14))
	if Updater.rejected() > 0:
		c.add_child(Kit.para(Kit.t("update.rejected", {"build": Updater.rejected()}), 14, Look.TEXT_DIM))
	c.add_child(Kit.dim(Kit.t("update.build", {"build": Updater.build, "date": str(Updater.info.get("date", ""))}) + (" · " + Kit.t("update.current") if Updater.state == "current" else "")))
	_side.add_child(Cover.padded(c) if Look.look == "d" else c)

func _notes(c: Control) -> void:
	for n in Updater.offer.get("notes", []).slice(0, 5):
		c.add_child(Kit.para("· " + str(n), 14, Look.TEXT_DIM))

func _big(key: String, f: Callable) -> void:
	if Look.look == "d":
		_side.add_child(Cover.line(key, f))
		return
	var b := Kit.button(Kit.t(key), f)
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.add_theme_font_override("font", Look.caps_bold)
	b.add_theme_font_size_override("font_size", 27)
	for st in ["normal", "hover", "pressed"]:
		b.add_theme_stylebox_override(st, Look.empty(3))
	_side.add_child(b)

func _head(key: String) -> void:
	_at_home = false
	_spread(0.0)
	if Look.look == "d":
		Kit.clear(_column)
		_side = Cover.page(_column, key, _home)
		return
	Kit.clear(_side)
	_side.add_child(Kit.link("← " + Kit.t("ui.back"), _home))
	_side.add_child(Kit.title(Kit.t(key)))

func _spread(wide: float) -> void:
	if Look.look == "d":
		Cover.spread(self, wide)
	elif get_child_count() > 0:
		get_child(0).offset_right = maxf(wide, 470.0)

func _record() -> void:
	_mode = "record"
	_head("menu.record")
	_spread(minf(RECORD, Screen.zone().size.x - 40.0))
	var r: Dictionary = await Net.ask("record.all", {"lang": I18n.lang})
	if not is_inside_tree() or _mode != "record":
		return
	if not r.ok:
		_side.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	var c := Kit.col(12)
	var add := func(x: Control) -> void: c.add_child(x)
	RecordView.fill(add, func(s: String) -> void:
		c.add_child(Kit.gap(2))
		c.add_child(Kit.heading(s)), r.result)
	_side.add_child(Kit.scroll(c))

func _load() -> void:
	_head("menu.load")
	_side.add_child(Kit.row([Kit.button(Kit.t("scenario.save_from_file"), func() -> void: ScenarioShare.pick_save(_load)), Kit.fill()]))
	var r: Dictionary = await Net.ask("game.saves")
	if not r.ok or not is_inside_tree():
		return
	var c := Kit.col(8)
	if r.result.is_empty():
		c.add_child(Kit.dim(Kit.t("menu.no_saves"), 15))
	for s in r.result:
		var info := Kit.col(0)
		info.add_child(Kit.text(str(s.get("name", s.file))))
		if s.has("date"):
			info.add_child(Kit.dim(I18n.date(int(s.date)) if s.date is float else str(s.date), 13))
		var out := Kit.button(Kit.t("scenario.share"), func() -> void: ScenarioShare.export_save(str(s.file)))
		out.tooltip_text = Kit.t("scenario.save_about")
		c.add_child(Kit.row([info, out, Kit.button(Kit.t("menu.open"), func() -> void: Game.load_game(s.file))]))
	_side.add_child(Kit.scroll(c))

func _new(mode: String) -> void:
	_mode = mode
	_models = []
	_head("menu." + mode)
	_side.add_child(Kit.dim(Kit.t("menu.%s.about" % mode), 15))
	var years: Array = Game.defs.starts.map(func(y: float) -> int: return int(y))
	var epoch := OptionButton.new()
	for y in years:
		epoch.add_item(Kit.t("start.%d" % y))
	epoch.select(years.find(int(Game.defs.start)))
	var world := Kit.col(0)
	var describe := func() -> void:
		Kit.clear(world)
		world.add_child(Kit.para(Kit.t("start.%d.desc" % years[epoch.selected]), 14, Look.TEXT_DIM))
	describe.call()
	_side.add_child(Kit.row([Kit.text(Kit.t("menu.epoch")), Kit.wide(epoch)]))
	_side.add_child(world)
	var after: Array[Callable] = []
	epoch.item_selected.connect(func(i: int) -> void:
		describe.call()
		await Game.era(years[i])
		if not is_instance_valid(world) or not world.is_inside_tree():
			return
		for f in after:
			f.call())
	if mode == "play":
		var find := LineEdit.new()
		find.placeholder_text = Kit.t("ui.search")
		var list := ItemList.new()
		list.size_flags_vertical = Control.SIZE_EXPAND_FILL
		var ids: Array = range(Game.defs.countries.size()).filter(func(i: int) -> bool: return str(Game.defs.countries[i].tier).to_lower() == "full")
		ids.sort_custom(func(a: int, b: int) -> bool: return Game.country_name(a).naturalnocasecmp_to(Game.country_name(b)) < 0)
		var shown: Array = []
		var show_list := func(q: String) -> void:
			list.clear()
			shown.clear()
			for i in ids:
				if q == "" or Game.country_name(i).to_lower().contains(q.to_lower()):
					shown.append(i)
					list.add_item(Game.country_name(i))
		show_list.call("")
		find.text_changed.connect(show_list)
		list.item_selected.connect(func(i: int) -> void:
			_choose(shown[i])
			Game.select("country:%d" % shown[i]))
		_side.add_child(find)
		_side.add_child(list)
		_info = Kit.col(6)
		_side.add_child(_info)
		after.append(func() -> void:
			show_list.call(find.text)
			if _pick >= 0:
				_choose(_pick))
	var length := OptionButton.new()
	for m in [1, 3, 6, 12]:
		length.add_item(Kit.t("ui.turn.%d" % m))
	length.select(1)
	_side.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.turn"))), length]))
	var ai := Kit.col(4)
	_side.add_child(ai)
	_model_choice(ai)
	if mode != "play":
		_side.add_child(Kit.gap(0))
	var go: Button = Kit.button(Kit.t("menu.start"), func() -> void: pass, true)
	go.pressed.connect(func() -> void:
		if mode == "play" and _pick < 0:
			Game.notice.emit(Kit.t("menu.pick"), true)
			return
		go.disabled = true
		go.text = Kit.t("menu.building")
		var p := {"mode": mode, "start": years[epoch.selected], "lang": I18n.lang, "turn_months": [1, 3, 6, 12][length.selected], "name": Game.country_name(_pick) if mode == "play" else Kit.t("mode." + mode), "llm": {}}
		if mode == "play":
			p.country = Game.defs.countries[_pick].iso3
		for x in _models:
			p.llm[x[0]] = x[1]
		var r: Dictionary = await Game.new_game(p)
		if not r.ok and is_instance_valid(go):
			go.disabled = false
			go.text = Kit.t("menu.start"))
	_side.add_child(go)

func _scenarios() -> void:
	_mode = "scenario"
	_head("menu.scenarios")
	_side.add_child(ScenarioList.new())

func _lessons() -> void:
	_mode = "lesson"
	_head("menu.lessons")
	_side.add_child(LessonList.new())

func _model_choice(box: VBoxContainer) -> void:
	var r: Dictionary = await Net.ask("llm.info")
	if not r.ok or not is_instance_valid(box) or not box.is_inside_tree():
		return
	var ready: Array = r.result.config.providers.filter(func(p: Dictionary) -> bool: return r.result["keys"].has(p.id) or not p.needs_key)
	if r.result.config.local.enabled:
		ready.append({"id": "local", "label": Kit.t("tab.local")})
	if ready.is_empty():
		box.add_child(Kit.dim(Kit.t("menu.no_models")))
		return
	box.add_child(Kit.text(Kit.t("menu.models"), 15))
	var chosen := Kit.flow([], 6)
	var pick := EntityPicker.create(["country"])
	var who := OptionButton.new()
	for p in ready:
		who.add_item(p.label)
	pick.kinds = ["static_country"]
	var names := LineEdit.new()
	names.placeholder_text = Kit.t("menu.models.hint")
	names.text_changed.connect(func(s: String) -> void:
		_models.clear()
		Kit.clear(chosen)
		for part in s.split(","):
			var q := part.strip_edges().to_lower()
			for c in Game.defs.countries:
				if q != "" and (str(c.iso3).to_lower() == q or I18n.pick(c.name).to_lower() == q):
					_models.append([c.iso3, ready[who.selected].id])
					chosen.add_child(Kit.text(I18n.pick(c.name), 14, Look.GREEN)))
	who.item_selected.connect(func(i: int) -> void:
		for x in _models:
			x[1] = ready[i].id)
	pick.free()
	box.add_child(Kit.row([Kit.wide(names), who]))
	box.add_child(chosen)

func _from_map(e: String) -> void:
	if _mode != "play" or not is_instance_valid(_info) or not _info.is_inside_tree():
		return
	if e.begins_with("country:"):
		_choose(int(e.get_slice(":", 1)))
	elif e.begins_with("region:"):
		var iso: String = Game.defs.regions[int(e.get_slice(":", 1))].iso3
		for i in Game.defs.countries.size():
			if Game.defs.countries[i].iso3 == iso:
				_choose(i)

func _choose(i: int) -> void:
	Kit.clear(_info)
	var c: Dictionary = Game.defs.countries[i]
	if str(c.tier).to_lower() != "full":
		_pick = -1
		_info.add_child(Kit.para(Kit.t("menu.not_playable", {"country": I18n.pick(c.name)}), 15, Look.AMBER))
		return
	_pick = i
	_info.add_child(Kit.row([Panels.swatch(i, 58), Kit.text(I18n.pick(c.name), 27, Look.TEXT, Look.caps_bold)]))
	_info.add_child(Kit.flow([Kit.stat(Kit.t("metric.gdp"), I18n.money(c.gdp, "USD")), Kit.stat(Kit.t("metric.population"), I18n.num(c.population / 1e6, 1) + " " + Kit.t("unit.million"))], 24))
	if not c.blocs.is_empty():
		_info.add_child(Kit.dim(", ".join(c.blocs)))
