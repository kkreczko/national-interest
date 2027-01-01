extends PanelBase

const TASKS := ["talk", "press", "law", "nation", "cabinet", "bank", "firm", "club", "person", "scenario"]
var _info := {}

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
	add(Kit.dim(Kit.t("ui.models.about"), 15))
	var mine := {}
	for p in _info.config.providers:
		mine[p.id] = p
	var all: Array = _info.presets.map(func(p: Dictionary) -> Dictionary: return mine.get(p.id, p))
	for p in _info.config.providers:
		if not _info.presets.any(func(x: Dictionary) -> bool: return x.id == p.id):
			all.append(p)
	for p in all:
		add(_provider(p.duplicate(), mine.has(p.id)))
	add(Kit.button(Kit.t("ui.models.other"), func() -> void:
		var id := "own%d" % (_info.config.providers.size() + 1)
		_info.config.providers.append({"id": id, "label": Kit.t("ui.models.own"), "kind": "open_ai", "base_url": "https://", "model": "", "needs_key": true})
		_save()))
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
	var dearest := spent.keys()
	dearest.sort_custom(func(x: String, y: String) -> bool: return spent[x] > spent[y])
	for k in dearest:
		var t: Array = _info.usage.by_task.get(k, [0, 0, 0])
		var kept: Array = _info.usage.get("cached", {}).get(k, [0, 0])
		add(Kit.row([Kit.wide(Kit.text(Kit.t("task." + str(k)))), Cards.skip(Kit.number(I18n.num(spent[k], 2) + " USD"))]))
		add(Cards.skip(Kit.dim(Kit.t("ui.models.used.task", {"n": I18n.num(t[2], 0), "tokens": I18n.num(t[0] / 1000.0, 0), "cached": I18n.percent(float(kept[0]) / maxf(float(t[0]), 1.0), 0)}), 13)))
	add(Kit.line())
	add(Kit.row([Kit.wide(Kit.text(Kit.t("ui.models.used"), 16, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.number(I18n.num(_info.usage.usd, 2) + " USD"))]))
	add(Kit.flow([Kit.button(Kit.t("ui.models.to_minds"), func() -> void: Game.open_panel.emit("settings", {"tab": "minds"}))]))

func _provider(p: Dictionary, on: bool) -> Control:
	var c := Kit.col(6)
	var has_key: bool = _info["keys"].has(p.id)
	c.add_child(Kit.row([Kit.wide(Kit.text(p.label, 17, Look.TEXT, Look.ui_bold)), Kit.text(Kit.t("ui.models.on") if on and (has_key or not p.needs_key) else "", 14, Look.GREEN)]))
	var key := LineEdit.new()
	key.secret = true
	key.placeholder_text = Kit.t("ui.models.key_saved") if has_key else Kit.t("ui.models.key")
	var model := LineEdit.new()
	model.text = p.model
	model.placeholder_text = Kit.t("ui.models.model")
	var url := LineEdit.new()
	url.text = p.get("base_url", "")
	var out := Kit.col(4)
	if str(p.id).begins_with("own"):
		c.add_child(url)
	c.add_child(Kit.row([Kit.wide(key), Kit.wide(model)]))
	var apply := func() -> void:
		p.model = model.text.strip_edges()
		p.base_url = url.text.strip_edges()
		if key.text != "":
			var k: Dictionary = await Net.ask("llm.key", {"provider": p.id, "key": key.text})
			key.text = ""
			if not k.ok:
				Game.notice.emit(k.error, true)
				return
		Kit.clear(out)
		out.add_child(Kit.dim(Kit.t("ui.models.testing")))
		var r: Dictionary = await Net.ask("llm.test", {"provider": p})
		if not is_instance_valid(out) or not out.is_inside_tree():
			return
		Kit.clear(out)
		if not r.ok:
			out.add_child(Kit.para(r.error, 15, Look.AMBER))
			return
		var pick := OptionButton.new()
		for m in r.result.models:
			pick.add_item(m)
			if m == p.model:
				pick.select(pick.item_count - 1)
		if p.model == "" and not r.result.models.is_empty():
			p.model = r.result.models[0]
		pick.item_selected.connect(func(i: int) -> void:
			p.model = r.result.models[i]
			_put(p))
		out.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.models.works"), 15, Look.GREEN)), pick]))
		_put(p, false)
	var buttons := Kit.row([Kit.button(Kit.t("ui.models.connect"), apply, true)])
	if on or has_key:
		buttons.add_child(Kit.button(Kit.t("ui.models.remove"), func() -> void:
			await Net.ask("llm.key", {"provider": p.id, "key": ""})
			_info.config.providers = _info.config.providers.filter(func(x: Dictionary) -> bool: return x.id != p.id)
			_save()))
	c.add_child(buttons)
	c.add_child(out)
	return Kit.card(c)

func _put(p: Dictionary, redraw := true) -> void:
	_info.config.providers = _info.config.providers.filter(func(x: Dictionary) -> bool: return x.id != p.id)
	_info.config.providers.append(p)
	_save(redraw)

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
