class_name ModelDesk
extends VBoxContainer

var _info := {}
var _id := ""
var _again: Callable
var _desk := {}
var _shop := {}
var _provider := {}
var _key := LineEdit.new()
var _url := LineEdit.new()
var _said := Kit.col(6)
var _models := Kit.col(8)
var _length := 0
var _busy := false

static func create(info: Dictionary, id: String, again: Callable) -> ModelDesk:
	var d := ModelDesk.new()
	d._info = info
	d._again = again
	d._id = id
	d._build()
	return d

func _build() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 14)
	var all := _all()
	if _id == "":
		_id = all[0].id
		for p in all:
			if _info.config.providers.any(func(x: Dictionary) -> bool: return x.id == p.id):
				_id = p.id
				break
	for p in all:
		if p.id == _id:
			_provider = p.duplicate()
	_desk = _info.desks.get(_id, {"key": false, "accepted": null, "tested": null, "list": null})
	for x in _info.catalogue.providers:
		if x.id == _id:
			_shop = x
	if _desk.tested != null and _desk.tested.model != "":
		_provider.model = _desk.tested.model
	add_child(Kit.para(Kit.t("models.free"), 17))
	add_child(Kit.dim(Kit.t("models.about"), 15))
	_step(1, _pick(all))
	_step(2, _enter())
	_choose()
	_step(3, _models)
	_tell(_desk.tested)
	if _desk.key and _desk.list == null:
		_bring()

func _bring() -> void:
	var r: Dictionary = await Net.ask("llm.models", {"provider": _id})
	if is_inside_tree() and r.ok and r.result != null:
		_desk.list = r.result
		_choose()

func _all() -> Array:
	var mine := {}
	for p in _info.config.providers:
		mine[p.id] = p
	var all: Array = _info.presets.map(func(p: Dictionary) -> Dictionary: return mine.get(p.id, p))
	for p in _info.config.providers:
		if not _info.presets.any(func(x: Dictionary) -> bool: return x.id == p.id):
			all.append(p)
	var n := 1
	while mine.has("own%d" % n):
		n += 1
	all.append({"id": "own%d" % n, "label": Kit.t("ui.models.other"), "kind": "open_ai", "base_url": "https://", "model": "", "needs_key": true, "fresh": true})
	return all

func _step(n: int, inner: Control) -> void:
	var c := Kit.col(10)
	c.add_child(Kit.text("%d. %s" % [n, Kit.t("models.step.%d" % n)], 19, Look.TEXT, Look.ui_bold))
	c.add_child(inner)
	add_child(Kit.card(c))

func _pick(all: Array) -> Control:
	var f := Kit.flow([], 8)
	for p in all:
		var id: String = p.id
		f.add_child(Kit.button(p.label, func() -> void: _again.call(id), id == _id))
	return f

func _enter() -> Control:
	var c := Kit.col(8)
	if _shop.is_empty():
		_url.text = _provider.base_url
		_url.placeholder_text = Kit.t("models.address")
		c.add_child(Kit.row([Kit.fixed(Kit.text(Kit.t("models.address")), 190), Kit.wide(_url)]))
		c.add_child(Kit.dim(Kit.t("models.address.about")))
	else:
		var page := Kit.button(Kit.t("models.key.page"), func() -> void: OS.shell_open(_shop.key_page))
		page.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		c.add_child(Kit.row([Kit.wide(Kit.para(Kit.t("models.key.where", {"name": _provider.label}), 15)), page]))
	_key.secret = true
	_key.middle_mouse_paste_enabled = false
	_key.placeholder_text = Kit.t("models.key.again") if _desk.key else Kit.t("models.key.here")
	_key.text_changed.connect(func(t: String) -> void:
		var grown := t.length() - _length
		_length = t.length()
		if grown > 1 and not _shop.is_empty():
			_test(t))
	_key.text_submitted.connect(func(t: String) -> void: _test(t))
	var buttons := Kit.row([Kit.wide(_key), Kit.button(Kit.t("models.key.paste"), func() -> void:
		var t := DisplayServer.clipboard_get().strip_edges()
		if t == "":
			Game.notice.emit(Kit.t("models.key.empty"), true)
			return
		_key.text = t
		_length = t.length()
		_test(t)), Kit.button(Kit.t("models.check"), func() -> void: _test(_key.text), true)])
	if _desk.key or _info.config.providers.any(func(x: Dictionary) -> bool: return x.id == _id):
		buttons.add_child(Kit.button(Kit.t("ui.models.remove"), _remove))
	c.add_child(buttons)
	if _desk.key and (_desk.tested == null or _desk.tested.verdict != "accepted"):
		if _desk.accepted != null:
			c.add_child(Kit.para(Kit.t("models.key.accepted", {"when": _when(int(_desk.accepted))}), 15, Look.GREEN))
		elif _desk.tested == null:
			c.add_child(Kit.dim(Kit.t("models.key.untried"), 15))
	c.add_child(_said)
	return c

func _choose() -> void:
	var c := _models
	Kit.clear(c)
	var live: Array = _desk.list.models if _desk.list != null else []
	var list: Array = live if not live.is_empty() else _shop.get("models", [])
	var known := {}
	for m in _shop.get("models", []):
		known[m.id] = m
	var pick := OptionButton.new()
	pick.get_popup().allow_search = true
	var ids := []
	for m in list:
		ids.append(m.id)
		pick.add_item(_line(known.get(m.id, m)))
	if _provider.model != "" and not ids.has(_provider.model):
		ids.push_front(_provider.model)
		pick.clear()
		for id in ids:
			var found: Array = list.filter(func(m: Dictionary) -> bool: return m.id == id)
			pick.add_item(id if found.is_empty() else _line(known.get(id, found[0])))
	pick.select(ids.find(_provider.model))
	pick.item_selected.connect(func(i: int) -> void: _model(ids[i]))
	if not ids.is_empty():
		c.add_child(Kit.row([Kit.fixed(Kit.text(Kit.t("models.list")), 190), Kit.wide(pick)]))
	var name := LineEdit.new()
	name.placeholder_text = Kit.t("models.other.hint")
	name.text_submitted.connect(func(t: String) -> void: _model(t.strip_edges()))
	c.add_child(Kit.row([Kit.fixed(Kit.text(Kit.t("models.list" if ids.is_empty() else "models.other")), 190), Kit.wide(name), Kit.button(Kit.t("models.other.use"), func() -> void: _model(name.text.strip_edges()))]))
	if list.any(func(m: Dictionary) -> bool: return known.get(m.id, m).get("price_in") != null):
		c.add_child(Kit.dim(Kit.t("models.price.about")))
	if not live.is_empty():
		c.add_child(Kit.dim(Kit.t("models.list.live", {"name": _provider.label, "when": _when(int(_desk.list.at))})))
	elif not _shop.is_empty():
		c.add_child(Kit.dim(Kit.t("models.list.kept", {"when": _day(_info.catalogue.read_on), "page": _shop.models_read.get_slice("/", 2)})))
	if not _shop.is_empty() and not list.any(func(m: Dictionary) -> bool: return m.id == _provider.model and known.get(m.id, m).get("price_in") != null):
		c.add_child(Kit.dim(Kit.t("models.price.unknown")))

func _line(m: Dictionary) -> String:
	var name: String = m.id if str(m.get("name", "")) in ["", m.id] else "%s (%s)" % [m.name, m.id]
	if m.get("price_in") == null or m.get("price_out") == null:
		return name
	return Kit.t("models.price", {"name": name, "in": I18n.num(m.price_in, 2), "out": I18n.num(m.price_out, 2)})

func _model(id: String) -> void:
	if id == "":
		return
	_provider.model = id
	if _desk.key or _key.text != "" or not _provider.needs_key or _shop.is_empty():
		_test(_key.text)
	else:
		Kit.clear(_said)
		_said.add_child(Kit.para(Kit.t("models.say.no_key"), 15, Look.AMBER))

func _test(key: String) -> void:
	if _busy:
		return
	_busy = true
	var p := _provider.duplicate()
	if p.has("fresh"):
		p.erase("fresh")
		p.label = _url.text.get_slice("/", 2)
	if _shop.is_empty():
		p.base_url = _url.text.strip_edges()
		p.needs_key = _desk.key or key.strip_edges() != ""
	Kit.clear(_said)
	_said.add_child(Kit.dim(Kit.t("models.say.testing", {"name": p.label}), 15))
	var r: Dictionary = await Net.ask("llm.test", {"provider": p, "key": key})
	_busy = false
	if not is_inside_tree():
		return
	if not r.ok:
		Kit.clear(_said)
		_said.add_child(Kit.para(r.error, 15, Look.AMBER))
	elif r.result.verdict in ["unsendable", "key", "no_key"]:
		_tell(r.result)
	else:
		_again.call(_id)

func _tell(t: Variant) -> void:
	Kit.clear(_said)
	if t == null:
		return
	var words := Kit.t("models.say.pick" if t.verdict == "model" and t.model == "" else "models.say." + t.verdict, {"name": _provider.label, "model": t.model})
	if t.detail != "":
		words += " " + Kit.t("models.say.detail", {"text": t.detail})
	_said.add_child(Kit.para(words, 16, Look.GREEN if t.verdict == "accepted" else Look.AMBER, Look.ui_bold))

func _remove() -> void:
	await Net.ask("llm.key", {"provider": _id, "key": ""})
	_info.config.providers = _info.config.providers.filter(func(x: Dictionary) -> bool: return x.id != _id)
	var r: Dictionary = await Net.ask("llm.config", {"config": _info.config})
	if not r.ok:
		Game.notice.emit(r.error, true)
	_again.call(_id)

func _when(at: int) -> String:
	var d := Time.get_datetime_dict_from_unix_time(at + int(Time.get_time_zone_from_system().bias) * 60)
	return "%d.%02d.%d, %02d:%02d" % [d.day, d.month, d.year, d.hour, d.minute]

func _day(iso: String) -> String:
	var p := iso.split("-")
	return "%d.%s.%s" % [int(p[2]), p[1], p[0]]
