extends PanelBase

const TASKS := ["talk", "press", "law", "nation", "cabinet", "bank", "firm", "club", "person", "scenario"]
var _info := {}
var _chosen := ""

func title() -> String:
	return Kit.t("panel.settings")

func tabs() -> Array:
	return ["game", "screen", "sound", "audition", "models", "minds", "local"]

func fill(t: String) -> void:
	match t:
		"game": _game()
		"screen": add(ScreenSetup.new())
		"sound": add(SoundMixer.new())
		"audition": add(SoundAudition.new())
		"models": await _models()
		"minds": add(MindsSetup.new())
		"local": await _local()

func _choice(label: String, items: Array, at: int, f: Callable) -> void:
	var o := OptionButton.new()
	for i in items:
		o.add_item(i)
	o.select(at)
	o.item_selected.connect(f)
	add(Kit.row([Kit.wide(Kit.text(label)), o]))

func _game() -> void:
	_choice(Kit.t("ui.language"), ["Polski", "English"], 0 if I18n.lang == "pl" else 1, func(i: int) -> void: I18n.set_lang(["pl", "en"][i]))
	if Game.has_game():
		var me: Dictionary = {}
		for p in Game.status.meta.players:
			if int(p.id) == Game.player:
				me = p
		_choice(Kit.t("ui.interrupt"), [Kit.t("ui.interrupt.any"), Kit.t("ui.interrupt.big"), Kit.t("ui.interrupt.never")], 0 if me.interrupt <= 45 else (1 if me.interrupt <= 100 else 2), func(i: int) -> void:
			await Net.ask("game.settings", {"interrupt": [40, 60, 101][i]})
			Game.refresh())
	if Updater.installed():
		_choice(Kit.t("update.mode"), [Kit.t("update.mode.auto"), Kit.t("update.mode.ask"), Kit.t("update.mode.off")], maxi(Updater.MODES.find(Updater.mode), 0), func(i: int) -> void: Updater.set_mode(Updater.MODES[i]))
	_choice(Kit.t("cards.settings.delay"), range(4).map(func(i: int) -> String: return Kit.t("cards.settings.delay.%d" % i)), maxi(Cards.DELAYS.find(Cards.delay), 0), func(i: int) -> void: Cards.save("delay", Cards.DELAYS[i]))
	_choice(Kit.t("guide.after"), Guided.AFTER.map(func(k: String) -> String: return Kit.t("guide.after." + k)), Guided.AFTER.find(Guided.after()), func(i: int) -> void: Guided.save("after", Guided.AFTER[i]))
	var keep := CheckButton.new()
	keep.text = Kit.t("cards.settings.rest")
	keep.button_pressed = Cards.rest
	keep.toggled.connect(func(on: bool) -> void: Cards.save("rest", on))
	add(keep)

func _models() -> void:
	var r: Variant = await get_data("llm.info")
	if r == null:
		return
	_info = r
	add(ModelDesk.create(_info, _chosen, func(id: String) -> void:
		_chosen = id
		reload()))
	if _info.config.providers.is_empty() and not _info.config.local.enabled:
		return
	section(Kit.t("ui.models.tasks"))
	for t in TASKS:
		var names := [Kit.t("ui.models.auto")]
		var ids := [""]
		for p in _info.config.providers:
			names.append(p.label)
			ids.append(p.id)
		if _info.config.local.enabled:
			names.append(Kit.t("tab.local"))
			ids.append("local")
		var set_to: Array = _info.config.assign.get(t, [])
		_choice(Kit.t("task." + t), names, maxi(0, ids.find(set_to[0]) if not set_to.is_empty() else 0), func(i: int) -> void:
			if i == 0:
				_info.config.assign.erase(t)
			else:
				_info.config.assign[t] = [ids[i]]
			_save())
		for w: Dictionary in _info.get("work", []):
			if w.task == t and w.model != null:
				_work(w)
	section(Kit.t("ui.models.small"))
	add(Kit.dim(Kit.t("ui.models.small.about")))
	for t in ["nation", "bank", "firm", "club", "person"]:
		var names := [Kit.t("ui.models.small.same")]
		var ids := [""]
		for p in _info.config.providers:
			names.append(p.label)
			ids.append(p.id)
		if _info.config.local.enabled:
			names.append(Kit.t("tab.local"))
			ids.append("local")
		var small: Dictionary = _info.config.get("small", {})
		var now: Array = small.get(t, [])
		_choice(Kit.t("task." + t), names, maxi(0, ids.find(now[0]) if not now.is_empty() else 0), func(i: int) -> void:
			if i == 0:
				small.erase(t)
			else:
				small[t] = [ids[i]]
			_info.config["small"] = small
			_save())
	section(Kit.t("ui.models.at_once"))
	add(Kit.dim(Kit.t("ui.models.at_once.about")))
	for p in _info.config.providers:
		var hands := NumberField.new()
		hands.min_value = 1
		hands.max_value = 200
		hands.value = p.get("at_once", _info.at_once)
		hands.value_changed.connect(func(v: float) -> void:
			p["at_once"] = int(v)
			_save(false))
		add(Kit.row([Kit.wide(Kit.text(p.label)), hands]))
	section(Kit.t("ui.models.spending"))
	var limit := NumberField.new()
	limit.max_value = 1000
	limit.step = 1
	limit.value = _info.config.monthly_limit_usd
	limit.suffix = "USD"
	limit.custom_minimum_size.x = 150
	limit.value_changed.connect(func(v: float) -> void:
		_info.config.monthly_limit_usd = v
		_save(false))
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.models.limit"))), limit]))
	var spent: Dictionary = _info.usage.get("usd_by_task", {})
	var failed: Dictionary = _info.usage.get("failed", {})
	var dearest := spent.keys()
	dearest.append_array(failed.keys().filter(func(k: String) -> bool: return not spent.has(k)))
	dearest.sort_custom(func(x: String, y: String) -> bool: return spent.get(x, 0.0) > spent.get(y, 0.0))
	for k in dearest:
		var t: Array = _info.usage.by_task.get(k, [0, 0, 0])
		var kept: Array = _info.usage.get("cached", {}).get(k, [0, 0])
		add(Kit.row([Kit.wide(Kit.text(Kit.t("task." + str(k)))), Cards.skip(Kit.number(I18n.num(spent.get(k, 0.0), 2) + " USD"))]))
		add(Cards.skip(Kit.dim(Kit.t("ui.models.used.task", {"n": I18n.num(t[2], 0), "tokens": I18n.num(t[0] / 1000.0, 0), "cached": I18n.percent(float(kept[0]) / maxf(float(t[0]), 1.0), 0)}), 13)))
		if failed.has(k):
			add(Cards.skip(Kit.dim(Kit.t("models.failed", {"why": ", ".join(failed[k].keys().map(func(w: String) -> String: return "%s: %s" % [Kit.t("models.failed." + w), I18n.num(float(failed[k][w]), 0)]))}), 13)))
	add(Kit.line())
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.models.used"), 16, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.number(I18n.num(_info.usage.usd, 2) + " USD"))]))
	add(Kit.flow([Kit.button(Kit.t("ui.models.to_minds"), func() -> void: Game.open_panel.emit("settings", {"tab": "minds"}))]))

func _work(w: Dictionary) -> void:
	var list: Array = []
	for s in _info.catalogue.providers:
		if s.id == w.provider:
			list = s.models.map(func(m: Dictionary) -> String: return m.id)
	var desk: Dictionary = _info.desks.get(w.provider, {})
	if desk.get("list") != null and not desk.list.models.is_empty():
		list = desk.list.models.map(func(m: Dictionary) -> String: return m.id)
	if w.set != null and not list.has(w.set):
		list.append(w.set)
	if not list.is_empty():
		var names: Array = [Kit.t("models.work.auto")]
		names.append_array(list)
		_choice(Kit.t("models.work.model"), names, 0 if w.set == null else list.find(w.set) + 1, func(i: int) -> void:
			var all: Dictionary = _info.config.get("models", {})
			var mine: Dictionary = all.get(w.provider, {})
			if i == 0:
				mine.erase(w.task)
			else:
				mine[w.task] = list[i - 1]
			all[w.provider] = mine
			_info.config["models"] = all
			_save())
	var words: Array = [Kit.t("models.work.now", {"model": w.model}), Kit.t("models.work.wait", {"n": I18n.num(w.seconds, 0), "times": I18n.num(w.measured, 0)}) if w.seconds != null else Kit.t("models.work.unmeasured"), Kit.t("models.work.price", {"usd": I18n.num(w.usd, 3)}) if w.usd != null else Kit.t("models.work.no_price")]
	if w.set == null and w.suggested != null and w.suggested != w.model:
		words.append(Kit.t("models.work.advice", {"model": w.suggested}))
	add(Cards.skip(Kit.dim(" ".join(words), 13)))

func _save(redraw := true) -> void:
	var r: Dictionary = await Net.ask("llm.config", {"config": _info.config})
	if not r.ok:
		Game.notice.emit(r.error, true)
	elif redraw and is_inside_tree():
		reload()

func _local() -> void:
	var r: Variant = await get_data("llm.info")
	if r == null:
		return
	_info = r
	var l: Dictionary = r.local
	add(Kit.dim(Kit.t("ui.local.about"), 15))
	add(Kit.para(Kit.t("ui.local.program_ok") if l.binary != null else Kit.t("ui.local.program_missing", {"dir": str(l.get("runtime_dir", ""))}), 15, Look.TEXT if l.binary != null else Look.AMBER))
	if l.get("problem") != null:
		add(Kit.para(Kit.t("ui.local.problem") + ": " + I18n.error(str(l.problem)), 15, Look.AMBER))
	add(Kit.dim(Kit.t("ui.local.folder") + ": " + str(l.models_dir)))
	if l.models.is_empty():
		add(Kit.para(Kit.t("ui.local.no_models"), 15, Look.AMBER))
	else:
		_choice(Kit.t("ui.models.model"), l.models, maxi(0, l.models.find(_info.config.local.model_file)), func(i: int) -> void: _info.config.local.model_file = l.models[i])
		if _info.config.local.model_file == "":
			_info.config.local.model_file = l.models[0]
	var on := CheckButton.new()
	on.text = Kit.t("ui.local.on")
	on.button_pressed = l.enabled
	on.disabled = l.binary == null or l.models.is_empty()
	on.toggled.connect(func(v: bool) -> void:
		_info.config.local.enabled = v
		if v:
			Game.notice.emit(Kit.t("ui.local.starting"), false)
		var k: Dictionary = await Net.ask("llm.local", {"local": _info.config.local})
		Game.notice.emit(Kit.t("ui.local.started" if v else "ui.local.stopped") if k.ok else k.error, not k.ok)
		reload())
	add(on)
	var url := LineEdit.new()
	url.placeholder_text = Kit.t("ui.local.url")
	add(Kit.row([Kit.wide(url), Kit.button(Kit.t("ui.local.download"), func() -> void:
		var k: Dictionary = await Net.ask("llm.download", {"url": url.text})
		Game.notice.emit(Kit.t("ui.local.downloaded") if k.ok else k.error, not k.ok)
		if is_inside_tree():
			reload())]))
	if l.download[1] > 0:
		add(Kit.meter(Kit.t("ui.local.progress"), float(l.download[0]) / l.download[1]))
