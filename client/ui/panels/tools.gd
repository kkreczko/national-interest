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
	var pick := Kit.flow([Kit.text(Kit.t("ui.sort"), 14, Look.TEXT_DIM)], 4)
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

func _edit() -> void:
	add(Kit.para(Kit.t("ui.editor.about", {"country": Game.country_name(Game.me())}), 15, Look.TEXT_DIM))
	var pick := EntityPicker.create(["country"])
	pick.picked.connect(func(e: Dictionary) -> void:
		Game.set_focus(int(str(e.id).get_slice(":", 1)))
		reload())
	add(pick)
	var c: Variant = await get_data("world.country")
	if c == null:
		return
	section(Kit.t("ui.controller"))
	await _controller(c.controller)
	section(Kit.t("ui.editor.values"))
	var base := "countries/%d/" % Game.me()
	_value(Kit.t("top.capital"), c.politics.capital, 1.0, func(v: float) -> void: _put(base + "politics/capital", v))
	_value(Kit.t("metric.approval") + " (%)", c.politics.approval, 100.0, func(v: float) -> void: _put(base + "politics/approval", v))
	_value(Kit.t("metric.stability") + " (%)", c.politics.stability, 100.0, func(v: float) -> void: _put(base + "politics/stability", v))
	_value(Kit.t("top.covert"), c.services.points, 1.0, func(v: float) -> void: _put(base + "services/points", v))
	for k in ["personnel", "equipment", "supplies", "nukes"]:
		var whole: bool = k == "nukes"
		_value(Kit.t("military." + k), c.military[k], 1.0, func(v: float) -> void: _put(base + "military/" + k, int(v) if whole else v))
	_value(Kit.t("ui.editor.money", {"unit": c.currency.code}), 0.0, 1.0, func(v: float) -> void: _done(await Game.act("editor.money", {"country": Game.me(), "account": c.gov_account, "amount": v / float(c.currency.per_usd)})))
	section(Kit.t("tab.policies"))
	var policy := OptionButton.new()
	for p in Game.defs.policies:
		policy.add_item(p.name_pl if I18n.lang == "pl" else p.name_en)
	var amount := LineEdit.new()
	var now := func(i: int) -> void: amount.text = str(c.policies[i])
	now.call(0)
	policy.item_selected.connect(now)
	policy.fit_to_longest_item = false
	add(Kit.row([Kit.wide(policy), Kit.wide(amount), Kit.button(Kit.t("ui.editor.set"), func() -> void: _put(base + "policies/%d" % policy.selected, amount.text.to_float()))]))
	section(Kit.t("ui.editor.events"))
	for d in Game.defs.actions:
		if d.editor:
			var about := Kit.col(0)
			about.add_child(Kit.text(Game.action_text(d.id)))
			about.add_child(Kit.dim(Game.action_text(d.id, true), 13))
			add(Kit.row([about, Panels.act(d.id, {}, Kit.t("ui.prepare"))]))
	section(Kit.t("ui.editor.raw"))
	add(Kit.dim(Kit.t("ui.editor.raw.about")))
	var path := LineEdit.new()
	path.text = base + "military/morale"
	var value := LineEdit.new()
	value.text = "0.5"
	add(Kit.row([Kit.wide(path, 2.0), Kit.wide(value), Kit.button(Kit.t("ui.editor.set"), func() -> void: _put(path.text, JSON.parse_string(value.text)))]))

func _controller(now: Variant) -> void:
	var kinds := [["algorithm", "", Kit.t("ui.controller.algorithm")]]
	var r: Variant = await get_data("llm.info")
	if r == null:
		return
	for p in r.config.providers:
		kinds.append(["llm", p.id, p.label])
	if r.config.local.enabled:
		kinds.append(["llm", "local", Kit.t("tab.local")])
	var o := OptionButton.new()
	var at := 0
	for i in kinds.size():
		o.add_item(kinds[i][2])
		if now is Dictionary and now.has("Llm") and now.Llm.profile == kinds[i][1]:
			at = i
	o.select(at)
	o.item_selected.connect(func(i: int) -> void:
		var c: Variant = {"Llm": {"profile": kinds[i][1]}} if kinds[i][0] == "llm" else "Algorithm"
		_done(await Game.act("editor.control", {"country": Game.me(), "controller": c})))
	add(o)

func _value(label: String, now: float, k: float, f: Callable) -> void:
	var e := LineEdit.new()
	e.text = String.num(now * k, 3)
	e.custom_minimum_size.x = 150
	add(Kit.row([Kit.wide(Kit.text(label, 15)), e, Kit.button(Kit.t("ui.editor.set"), func() -> void: f.call(e.text.replace(",", ".").to_float() / k))]))

func _put(path: String, v: Variant) -> void:
	_done(await Game.act("editor.set", {"path": path, "value": v}))

func _done(_r: Dictionary) -> void:
	pass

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
		add(Kit.para(Kit.t("ui.compare.running"), 15, Look.AMBER))
	elif r.has("error"):
		add(Kit.para(I18n.error(str(r.error)), 15, Look.AMBER))
	else:
		_report(r)

func _report(r: Dictionary) -> void:
	add(Kit.dim(Kit.t("ui.compare.result", {"years": int(r.years)}), 15))
	if r.runs.is_empty():
		return
	for iso in r.runs[0].countries:
		add(Kit.text(iso, 18, Look.TEXT, Look.ui_bold))
		var sums := {"algorithm": {}, "llm": {}}
		var counts := {"algorithm": 0, "llm": 0}
		for run in r.runs:
			counts[run.variant] += 1
			for k in run.countries[iso]:
				var v: Variant = run.countries[iso][k]
				if v is float:
					sums[run.variant][k] = sums[run.variant].get(k, 0.0) + v
		var rows: Array = []
		for k in sums.algorithm:
			var a: float = sums.algorithm[k] / maxf(counts.algorithm, 1)
			var b: float = sums.llm.get(k, 0.0) / maxf(counts.llm, 1)
			rows.append([Kit.t("metric." + k) if I18n.has("metric." + k) else k, _short(a), _short(b)])
		add(Kit.table(["", Kit.t("ui.controller.algorithm"), Kit.t("ui.compare.model")], rows))

func _short(x: float) -> String:
	return I18n.num(x, 3 if absf(x) < 1 else (1 if absf(x) < 1000 else 0))
