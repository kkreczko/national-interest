extends PanelBase

var _sort := "gdp"

func title() -> String:
	return Kit.t("panel.tools")

func tabs() -> Array:
	return ["countries", "watch", "edit", "compare"] if Game.mode() == "editor" else ["countries", "watch", "compare"]

func fill(t: String) -> void:
	match t:
		"countries": await _countries()
		"watch": _watch()
		"edit": _edit()
		"compare": await _compare()

func _countries() -> void:
	var list: Variant = await get_data("world.countries")
	if list == null:
		return
	const COLS := ["gdp", "growth", "inflation", "unemployment", "approval", "stability"]
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a[_sort] > b[_sort])
	var pick := Kit.flow([Kit.text(Kit.t("ui.sort"), 14, Look.CHALK_DIM)], 4)
	for k in COLS:
		pick.add_child(Kit.button(Kit.t("metric." + k), func() -> void:
			_sort = k
			reload()))
	add(pick)
	var rows: Array = []
	for c in list.slice(0, 80):
		rows.append([Panels.country(int(c.id), 15), I18n.money(c.gdp), Kit.number(Kit.signed(c.growth) + "%", Look.score(c.growth * 20)), I18n.percent(c.inflation), I18n.percent(c.unemployment), Kit.number(I18n.percent(c.approval, 0), Look.score(c.approval * 2 - 1)), Kit.number(I18n.percent(c.stability, 0), Look.score(c.stability * 2 - 1))])
	add(Kit.table([Kit.t("ui.country")] + COLS.map(func(k: String) -> String: return Kit.t("short." + k)), rows))

func _watch() -> void:
	add(Kit.dim(Kit.t("ui.watch.about"), 15))
	var auto := CheckButton.new()
	auto.text = Kit.t("ui.auto")
	auto.button_pressed = Game.status.auto
	auto.toggled.connect(func(on: bool) -> void: Game.set_auto(on))
	add(auto)
	var speed := HSlider.new()
	speed.max_value = 3000
	speed.step = 100
	speed.value = 3000 - float(Game.status.delay_ms)
	speed.drag_ended.connect(func(_c: bool) -> void: Game.set_auto(Game.status.auto, int(3000 - speed.value)))
	add(Kit.row([Kit.text(Kit.t("ui.speed")), Kit.wide(speed)]))
	add(Kit.text(Kit.t("ui.view_as")))
	var pick := EntityPicker.create(["country"])
	pick.picked.connect(func(e: Dictionary) -> void: Game.set_focus(int(str(e.id).get_slice(":", 1))))
	add(pick)
	section(Kit.t("ui.controller"))
	if Game.mode() == "editor":
		add(Panels.act("editor.control"))

func _edit() -> void:
	add(Kit.dim(Kit.t("ui.editor.about"), 15))
	for d in Game.defs.actions:
		if d.editor:
			var about := Kit.col(0)
			about.add_child(Kit.text(Game.action_text(d.id)))
			about.add_child(Kit.dim(Game.action_text(d.id, true), 13))
			add(Kit.row([about, Panels.act(d.id, {}, Kit.t("ui.prepare"))]))

func _compare() -> void:
	add(Kit.dim(Kit.t("ui.compare.about"), 15))
	var who := LineEdit.new()
	who.text = "POL, DEU"
	var years := SpinBox.new()
	years.min_value = 1
	years.max_value = 50
	years.value = 5
	var runs := SpinBox.new()
	runs.min_value = 1
	runs.max_value = 10
	runs.value = 2
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.compare.countries"))), Kit.wide(who)]))
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.compare.years"))), years]))
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.compare.runs"))), runs]))
	add(Kit.row([Kit.button(Kit.t("ui.compare.start"), func() -> void:
		var list := Array(who.text.split(",")).map(func(s: String) -> String: return s.strip_edges().to_upper())
		var r: Dictionary = await Net.ask("compare.start", {"countries": list, "seeds": range(1, int(runs.value) + 1), "years": int(years.value)})
		Game.notice.emit(Kit.t("ui.compare.started") if r.ok else r.error, not r.ok)
		reload(), true)]))
	var r: Variant = await get_data("compare.report")
	if r == null or not r is Dictionary or r.is_empty():
		return
	if r.get("running", false):
		add(Kit.para(Kit.t("ui.compare.running"), 15, Look.OCHRE))
	elif r.has("error"):
		add(Kit.para(r.error, 15, Look.OCHRE))
	else:
		_report(r)

func _report(r: Dictionary) -> void:
	var out := RichTextLabel.new()
	out.fit_content = true
	out.text = JSON.stringify(r, "  ")
	out.add_theme_font_override("normal_font", Look.condensed)
	add(out)
