class_name ScenarioEditor
extends VBoxContainer

static var _details := false
var _busy := false

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 12)
	add_to_group("draft")

func redraw() -> void:
	if is_inside_tree():
		fill()

func fill() -> void:
	await Draft.ready()
	if not is_inside_tree():
		return
	Kit.clear(self)
	var s := Draft.now
	add_child(Kit.para(I18n.pick(s.name) if I18n.pick(s.name) != "" else Kit.t("scenario.unnamed"), 25, Look.TEXT, Look.caps_bold))
	add_child(Kit.dim(Kit.t("scenario.editor.about"), 15))
	var save := Kit.button(Kit.t("ui.save"), _save, true)
	var check := Kit.button(Kit.t("scenario.check"), _check)
	var play := Kit.button(Kit.t("scenario.play"), _play)
	var share := Kit.button(Kit.t("scenario.copy_code"), func() -> void: ScenarioShare.copy(Draft.now))
	var file := Kit.button(Kit.t("scenario.to_file"), func() -> void: ScenarioShare.export(Draft.now))
	for b: Button in [save, check, play, share, file]:
		b.disabled = _busy
		Cards.attach(b, "scenario.editor")
	add_child(Kit.flow([save, check, play, share, file], 8))
	if Draft.changed:
		add_child(Kit.dim(Kit.t("scenario.unsaved"), 14))
	if _busy:
		add_child(Kit.para(Kit.t("scenario.checking"), 15, Look.AMBER))
	elif not Draft.report.is_empty():
		var hide_it := Kit.link(Kit.t("scenario.report.hide"), func() -> void:
			Draft.report = {}
			fill())
		var box := Kit.col(6)
		box.add_child(ScenarioReport.create(Draft.report))
		box.add_child(hide_it)
		add_child(Kit.card(box))
	_record()
	_facts()
	add_child(Kit.heading(Kit.t("scenario.steps"), "scenario.editor"))
	_steps(self, Draft.FIRST)
	add_child(Kit.heading(Kit.t("scenario.timeline"), "scenario.editor"))
	add_child(Kit.dim(Kit.t("scenario.timeline.about"), 14))
	for i in s.timeline.size():
		_moment(i)
	var more := Kit.button(Kit.t("scenario.add_moment"), func() -> void: Game.open_panel.emit("moment", {}))
	Cards.skip(more)
	add_child(Kit.row([more, Kit.fill()]))

func _record() -> void:
	var on := CheckButton.new()
	on.text = Kit.t("scenario.record")
	on.button_pressed = Draft.recording
	on.toggled.connect(func(yes: bool) -> void: Draft.recording = yes)
	Cards.attach(on, "scenario.record")
	add_child(on)

func _facts() -> void:
	var s := Draft.now
	var open := CheckButton.new()
	open.text = Kit.t("scenario.details")
	open.button_pressed = _details
	Cards.skip(open)
	open.toggled.connect(func(yes: bool) -> void:
		_details = yes
		fill())
	add_child(open)
	if not _details:
		var who := Kit.t("scenario.observer_mode") if s.country == null else GodPlan.target_text(str(s.country))
		add_child(Kit.dim("%s · %s · %s" % [Kit.t("start.%d" % int(s.start)), who, Kit.t("scenario.seed.any") if s.seed == null else Kit.t("scenario.seed.is", {"n": int(s.seed)})], 15))
		return
	var c := Kit.col(8)
	for k: String in ["name", "about", "limits"]:
		c.add_child(Kit.text(Kit.t("scenario.field." + k), 14, Look.TEXT_DIM))
		var pair := Kit.row([])
		for lang: String in ["pl", "en"]:
			if k == "name":
				var e := LineEdit.new()
				e.placeholder_text = Kit.t("scenario.lang." + lang)
				e.max_length = 80
				e.text = str(s[k].get(lang, ""))
				e.text_changed.connect(func(t: String) -> void: _write(k, lang, t))
				pair.add_child(Kit.wide(e))
			else:
				var e := TextEdit.new()
				e.placeholder_text = Kit.t("scenario.lang." + lang)
				e.custom_minimum_size.y = 96 if k == "about" else 64
				e.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
				e.text = str(s[k].get(lang, ""))
				e.text_changed.connect(func() -> void: _write(k, lang, e.text))
				pair.add_child(Kit.wide(e))
		c.add_child(pair)
	var author := LineEdit.new()
	author.text = str(s.get("author", ""))
	author.max_length = 80
	author.text_changed.connect(func(t: String) -> void:
		s.author = t
		Draft.changed = true)
	c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("scenario.field.author"), 15)), Kit.wide(author, 2.0)]))
	c.add_child(Kit.text(Kit.t("scenario.field.country"), 14, Look.TEXT_DIM))
	var who := AimPicker.create(s.country, true, Kit.t("scenario.observer_mode"))
	who.changed.connect(func(v: Variant) -> void:
		s.country = v
		Draft.changed = true)
	c.add_child(who)
	var fixed := CheckBox.new()
	fixed.text = Kit.t("scenario.seed.fixed")
	fixed.button_pressed = s.seed != null
	var seed := NumberField.new()
	seed.max_value = 1e9
	seed.value = float(s.seed) if s.seed != null else float(Game.status.get("seed", 1))
	seed.editable = s.seed != null
	fixed.toggled.connect(func(yes: bool) -> void:
		s.seed = int(seed.value) if yes else null
		seed.editable = yes
		Draft.changed = true)
	seed.value_changed.connect(func(v: float) -> void:
		if fixed.button_pressed:
			s.seed = int(v))
	c.add_child(Kit.row([Kit.wide(fixed), seed]))
	add_child(Kit.card(c))

func _write(k: String, lang: String, t: String) -> void:
	if str(Draft.now[k].get(lang, "")) == t:
		return
	Draft.now[k][lang] = t
	Draft.changed = true

func _steps(box: VBoxContainer, at: int) -> void:
	var list := Draft.steps(at)
	if list.is_empty():
		box.add_child(Kit.dim(Kit.t("scenario.empty"), 15))
	for i in list.size():
		box.add_child(_step(list, i, at))
	var here := func(f: Callable) -> Callable:
		return func() -> void:
			Draft.into = at
			Draft.editing = {}
			f.call()
	var god := Kit.button(Kit.t("scenario.add.god"), here.call(func() -> void:
		Game.notice.emit(Kit.t("scenario.add.god.how"), false)
		fill()))
	var act := Kit.button(Kit.t("scenario.add.action"), here.call(func() -> void: Game.open_panel.emit("step", {"kind": "action"})))
	var law := Kit.button(Kit.t("scenario.add.law"), here.call(func() -> void: Game.open_panel.emit("step", {"kind": "law"})))
	if Draft.into == at:
		Look.dress(god, "seal")
	for b: Button in [god, act, law]:
		Cards.attach(b, "scenario.step")
	box.add_child(Kit.flow([god, act, law], 8))

func _step(list: Array, i: int, at: int) -> Control:
	var x: Dictionary = list[i]
	var c := Kit.col(3)
	var name := Kit.para("%d. %s" % [i + 1, Draft.title(x)], 16, Look.TEXT, Look.ui_medium)
	if x.get("do") != null:
		Cards.attach(name, "action." + str(x.do))
	var tools: Array = [Kit.wide(name)]
	for way: int in [-1, 1]:
		var b := Kit.button("↑" if way < 0 else "↓", func() -> void:
			list.remove_at(i)
			list.insert(i + way, x)
			Draft.touch())
		b.disabled = i + way < 0 or i + way >= list.size()
		Cards.skip(b)
		tools.append(b)
	var pin := Kit.button(Kit.t("scenario.pinned" if x.get("pin", false) else "scenario.pin"), func() -> void:
		if x.get("pin", false):
			x.erase("pin")
		else:
			x.pin = true
		Draft.touch())
	pin.tooltip_text = Kit.t("scenario.pin.about")
	tools.append(pin)
	var edit := Kit.button(Kit.t("scenario.edit"), func() -> void: _edit(at, i))
	Cards.skip(edit)
	tools.append(edit)
	var gone := Kit.cross(func() -> void:
		list.remove_at(i)
		Draft.editing = {}
		Draft.touch())
	Cards.skip(gone)
	tools.append(gone)
	c.add_child(Kit.row(tools, 6))
	var about := Draft.about(x)
	if about != "":
		c.add_child(Kit.para(about, 14, Look.TEXT_DIM))
	if x.get("note") is Dictionary and I18n.pick(x.note) != "":
		c.add_child(Kit.para(I18n.pick(x.note), 14, Look.TEXT_DIM, Look.serif_italic))
	var t := Draft.trouble(at, i)
	if t.get("error") != null:
		c.add_child(Kit.para(I18n.error(str(t.error)), 14, Look.RED))
	for w in t.get("warnings", []):
		c.add_child(Kit.para(I18n.error(str(w)), 14, Look.AMBER))
	return Kit.card(c)

func _edit(at: int, i: int) -> void:
	var x: Dictionary = Draft.steps(at)[i]
	Draft.into = at
	Draft.editing = {"at": at, "index": i}
	if x.get("law") != null:
		Game.open_panel.emit("step", {"kind": "law", "step": x})
	elif str(x.do).begins_with("god."):
		get_tree().call_group("god_bar", "edit", x)
	else:
		Game.open_panel.emit("step", {"kind": "action", "step": x})

func _moment(i: int) -> void:
	var m: Dictionary = Draft.now.timeline[i]
	var c := Kit.col(8)
	var edit := Kit.button(Kit.t("scenario.edit"), func() -> void: Game.open_panel.emit("moment", {"index": i}))
	Cards.skip(edit)
	var gone := Kit.cross(func() -> void:
		Draft.now.timeline.remove_at(i)
		Draft.into = Draft.FIRST
		Draft.editing = {}
		Draft.touch())
	Cards.skip(gone)
	c.add_child(Kit.row([Kit.wide(Kit.para(Draft.when(m), 17, Look.TEXT, Look.ui_bold)), edit, gone]))
	if not Draft.report.is_empty() and i < Draft.report.moments.size() and Draft.report.moments[i].error != null:
		c.add_child(Kit.para(I18n.error(str(Draft.report.moments[i].error)), 14, Look.RED))
	_steps(c, i)
	add_child(Kit.card(c))

func _save() -> void:
	var r: Dictionary = await Net.ask("scenario.save", {"scenario": Draft.now, "replace": Draft.saved_as})
	if r.ok:
		Draft.saved_as = str(r.result.id)
		Draft.changed = false
	Game.notice.emit(Kit.t("scenario.saved") if r.ok else r.error, not r.ok)
	redraw()

func _check() -> void:
	_busy = true
	Draft.report = {}
	await fill()
	var r: Dictionary = await Net.ask("scenario.check", {"scenario": Draft.now, "lang": I18n.lang})
	_busy = false
	if r.ok:
		Draft.report = r.result
	else:
		Game.notice.emit(r.error, true)
	redraw()

func _play() -> void:
	_busy = true
	await fill()
	var r: Dictionary = await ScenarioShare.play(Draft.now, 3)
	_busy = false
	if not r.ok:
		redraw()
