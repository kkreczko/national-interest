class_name MindsSetup
extends VBoxContainer

const TASK := {"state": "nation", "cabinet": "cabinet", "bank": "bank", "firm": "firm", "club": "club", "person": "person"}
var _now := {}
var _draft := {}
var _cost := VBoxContainer.new()
var _serial := 0

func _ready() -> void:
	add_theme_constant_override("separation", 12)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_child(Kit.dim(Kit.t("minds.about"), 15))
	if not Game.has_game():
		add_child(Kit.para(Kit.t("minds.no_game"), 15, Look.AMBER))
		return
	var r: Dictionary = await Net.ask("minds.info")
	if not is_inside_tree():
		return
	if not r.ok:
		add_child(Kit.para(I18n.error(r.error), 15, Look.AMBER))
		return
	_now = r.result
	_draft = _now.settings.duplicate(true)
	_draw_all()

func _draw_all() -> void:
	for c in get_children().slice(1):
		if c != _cost:
			c.queue_free()
	if _cost.get_parent():
		remove_child(_cost)
	var s: Dictionary = _draft
	var on := CheckButton.new()
	on.text = Kit.t("minds.on")
	on.button_pressed = s.on
	on.toggled.connect(func(to: bool) -> void: _change("on", to))
	add_child(Cards.skip(on))
	if _now.replay:
		add_child(Kit.para(Kit.t("minds.replay"), 15, Look.AMBER))
	if not _now.kinds.any(func(k: Dictionary) -> bool: return k.ready):
		add_child(Kit.row([Kit.para(Kit.t("minds.no_model"), 15, Look.AMBER), Kit.button(Kit.t("tab.models"), func() -> void: Game.open_panel.emit("settings", {"tab": "models"}))]))
	add_child(Kit.flow([Kit.button(Kit.t("panel.minds"), func() -> void: Game.open_panel.emit("minds", {}))]))
	add_child(Kit.heading(Kit.t("minds.who")))
	for k in _now.kinds:
		add_child(_kind(k, s))
	if s.kinds.is_empty():
		add_child(Kit.para(Kit.t("minds.pick"), 15, Look.AMBER))
	add_child(Kit.heading(Kit.t("minds.spread")))
	var spread := OptionButton.new()
	for x in _now.spreads:
		spread.add_item(Kit.t("minds.spread.%s" % x))
	var set_to: String = s.get("pace", "even")
	spread.select(maxi(_now.spreads.find(set_to), 0))
	spread.item_selected.connect(func(i: int) -> void: _change("pace", _now.spreads[i]))
	add_child(Kit.row([Kit.wide(Kit.text(Kit.t("minds.spread.label"))), Cards.skip(spread)]))
	add_child(Kit.dim(Kit.t("minds.spread.%s.about" % set_to)))
	add_child(Kit.heading(Kit.t("minds.reach")))
	var reach := OptionButton.new()
	for x in _now.reaches:
		reach.add_item(Kit.t("minds.reach.%s" % x))
	reach.select(maxi(_now.reaches.find(s.reach), 0))
	reach.item_selected.connect(func(i: int) -> void: _change("reach", _now.reaches[i]))
	add_child(Kit.row([Kit.wide(Kit.text(Kit.t("minds.reach.label"))), Cards.skip(reach)]))
	add_child(Kit.dim(Kit.t("minds.reach.%s.about" % s.reach)))
	if s.reach == "named":
		add_child(_states(s))
	if not _now.named.is_empty():
		add_child(Kit.dim(Kit.t("minds.named", {"list": ", ".join(_now.named.map(func(c: float) -> String: return Game.country_name(int(c))))})))
	add_child(Kit.heading(Kit.t("minds.cost")))
	_cost.add_theme_constant_override("separation", 6)
	add_child(_cost)
	add_child(Kit.heading(Kit.t("minds.wait")))
	var wait := OptionButton.new()
	var waits: Array = [["short", null]]
	for n in _now.wait_choices:
		waits.append(["some", n])
	waits.append(["all", null])
	for x in waits:
		wait.add_item(Kit.t("minds.wait.%s" % x[0], {"n": I18n.num(x[1], 0) if x[1] != null else ""}))
	var held: Array = [s.get("wait", "short"), null]
	if held[0] == "some":
		held[1] = float(s.get("wait_seconds", _now.wait_choices[0]))
	wait.select(maxi(waits.find(held), 0))
	wait.item_selected.connect(func(i: int) -> void:
		_draft = _draft.duplicate(true)
		_draft["wait"] = waits[i][0]
		if waits[i][1] == null:
			_draft.erase("wait_seconds")
		else:
			_draft["wait_seconds"] = int(waits[i][1])
		_draw_all())
	add_child(Kit.row([Kit.wide(Kit.text(Kit.t("minds.wait.label"))), Cards.skip(wait)]))
	add_child(Kit.dim(Kit.t("minds.wait.%s.about" % held[0])))
	if _draft != _now.settings:
		add_child(Kit.para(Kit.t("minds.unsaved"), 15, Look.AMBER))
		add_child(Kit.flow([
			Kit.button(Kit.t("minds.apply"), _apply, true),
			Kit.button(Kit.t("minds.undo"), func() -> void:
				_draft = _now.settings.duplicate(true)
				_draw_all()),
		], 6))
	if _now.get("waiting", 0) > 0:
		add_child(Cards.skip(Kit.dim(Kit.t("minds.waiting", {"n": I18n.num(_now.waiting, 0)}))))
	add_child(Kit.flow([
		Kit.button(Kit.t("minds.to_models"), func() -> void: Game.open_panel.emit("settings", {"tab": "models"})),
		Kit.button(Kit.t("panel.minds"), func() -> void: Game.open_panel.emit("minds", {})),
	], 6))
	_estimate()

func _kind(k: Dictionary, s: Dictionary) -> Control:
	var c := Kit.col(2)
	var on := CheckBox.new()
	on.text = Kit.t("minds.kind.%s" % k.kind)
	on.button_pressed = k.kind in s.kinds
	on.toggled.connect(func(to: bool) -> void:
		var list: Array = s.kinds.filter(func(x: String) -> bool: return x != k.kind)
		if to:
			list.append(k.kind)
		_change("kinds", list))
	var pace := OptionButton.new()
	for n in _now.paces:
		pace.add_item(Kit.t("minds.pace.%d" % int(n)))
	pace.select(maxi(_now.paces.find(float(s.every.get(k.kind, k.every))), 0))
	pace.item_selected.connect(func(i: int) -> void:
		var every: Dictionary = s.every.duplicate()
		every[k.kind] = int(_now.paces[i])
		_change("every", every))
	c.add_child(Kit.row([Kit.wide(Cards.skip(on)), Cards.skip(pace)]) if k.get("paced", true) else Cards.skip(on))
	c.add_child(Kit.dim(Kit.t("minds.kind.%s.about" % k.kind)))
	return c

func _states(s: Dictionary) -> Control:
	var c := Kit.col(8)
	var list: Array = s.get("states", [])
	if list.is_empty():
		c.add_child(Kit.para(Kit.t("minds.reach.named.empty"), 15, Look.AMBER))
	else:
		var chosen := Kit.flow([], 6)
		for iso in list:
			chosen.add_child(Cards.skip(Kit.button(GodPlan._name(iso) + "  ×", func() -> void: _change("states", list.filter(func(x: String) -> bool: return x != iso)))))
		c.add_child(chosen)
	var pick := EntityPicker.create(["country"])
	pick.picked.connect(func(e: Dictionary) -> void:
		var iso: String = Game.defs.countries[int(str(e.id).get_slice(":", 1))].iso3
		if not list.has(iso):
			_change("states", list + [iso]))
	c.add_child(pick)
	return c

func _change(key: String, value: Variant) -> void:
	_draft = _draft.duplicate(true)
	_draft[key] = value
	_draw_all()

func _apply() -> void:
	var r: Dictionary = await Net.ask("minds.set", {"settings": _draft})
	if not is_inside_tree():
		return
	if r.ok:
		_now = r.result
		_draft = _now.settings.duplicate(true)
	else:
		Game.notice.emit(I18n.error(r.error), true)
	_draw_all()

func _estimate() -> void:
	_serial += 1
	var mine := _serial
	Kit.clear(_cost)
	_cost.add_child(Kit.dim(Kit.t("minds.cost.counting")))
	var s: Dictionary = _draft.duplicate(true)
	s.on = true
	var r: Dictionary = await Net.ask("minds.estimate", {"settings": s})
	if not is_inside_tree() or mine != _serial:
		return
	Kit.clear(_cost)
	if not r.ok:
		_cost.add_child(Kit.para(I18n.error(r.error), 15, Look.AMBER))
		return
	var e: Dictionary = r.result
	for k in e.kinds:
		if k.calls <= 0:
			continue
		var line := Kit.t("minds.cost.line", {"actors": I18n.num(k.actors, 0), "calls": I18n.num(k.calls, 1), "in": I18n.num(k.tokens_in, 0), "out": I18n.num(k.tokens_out, 0)})
		_cost.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("minds.kind.%s" % k.kind))), Cards.skip(Kit.number(_usd(k)))]))
		_cost.add_child(Cards.skip(Kit.dim(line + (" " + Kit.t("minds.cost.measured") if k.measured else ""), 13)))
		if k.ranks.size() > 1 and s.get("pace", "even") != "even":
			for x in k.ranks:
				var every: String = Kit.t("minds.rank.rules") if x.every == null else Kit.t("minds.pace.any", {"n": I18n.num(x.every, 0)})
				_cost.add_child(Cards.skip(Kit.dim(Kit.t("minds.rank.line", {"who": Kit.t("minds.rank.%s" % x.rank), "actors": I18n.num(x.actors, 0), "every": every, "calls": I18n.num(x.calls, 1)}), 13)))
	if e.calls <= 0:
		_cost.add_child(Kit.dim(Kit.t("minds.cost.nobody")))
		return
	_cost.add_child(Kit.line())
	var total: String = I18n.num(e.usd, 2) + " USD" if e.price_known else Kit.t("minds.cost.unknown")
	_cost.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("minds.cost.total", {"calls": I18n.num(e.calls, 1)}), 16, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.number(total))]))
	if e.months_under_limit != null and e.price_known:
		_cost.add_child(Cards.skip(Kit.dim(Kit.t("minds.cost.limit", {"limit": I18n.num(e.limit, 0), "used": I18n.num(e.used, 2), "months": I18n.num(e.months_under_limit, 0)}))))
	if e.get("seconds") != null:
		_cost.add_child(Cards.skip(Kit.dim(Kit.t("minds.cost.wait", {"time": _time(e.seconds), "hands": I18n.num(e.hands, 0)}) + (" " + Kit.t("minds.cost.late", {"late": I18n.num(e.late_months, 0)}) if s.get("wait", "short") != "all" else ""))))
	if e.get("room") != null and e.room < e.calls:
		_cost.add_child(Cards.skip(Kit.para(Kit.t("minds.cost.room", {"n": I18n.num(e.room, 0), "calls": I18n.num(e.calls, 0)}), 15, Look.AMBER)))
	_cost.add_child(Kit.dim(Kit.t("minds.cost.about")))

func _usd(k: Dictionary) -> String:
	return I18n.num(k.usd, 3) + " USD" if k.price_known and k.usd != null else Kit.t("minds.cost.unknown")

func _time(seconds: float) -> String:
	return Kit.t("minds.cost.seconds", {"n": I18n.num(seconds, 0)}) if seconds < 90 else Kit.t("minds.cost.minutes", {"n": I18n.num(seconds / 60.0, 0)})
