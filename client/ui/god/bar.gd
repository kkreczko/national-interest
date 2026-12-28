class_name GodBar
extends Control

const WASTE := 0.18
const SLIM := 860.0
var left := 84.0
var beside: Control
var right := -1.0
var _list: Array = []
var _groups: Array = []
var _techs: Array = []
var _blocs: Array = []
var _extra := {}
var _editing := false
var _script: Button
var _group := ""
var _power := {}
var _params := {}
var _regions := {}
var _states := {}
var _sets := {}
var _subject: Variant = null
var _goal := {}
var _pointing := false
var _whole := false
var _erase := false
var _serial := 0
var _strip := PanelContainer.new()
var _tools := Kit.flow([], 6)
var _powers := Kit.flow([], 6)
var _card := PanelContainer.new()
var _aim: Label
var _say: VBoxContainer
var _do: Button
var _draft: Button
var _timer := Timer.new()
var _play: Button

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_to_group("god_bar")
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_strip.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	_strip.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_strip.offset_right = -335
	_strip.offset_bottom = -14
	_strip.add_theme_stylebox_override("panel", Look.plate("dark", 14, 10))
	var c := Kit.col(8)
	c.add_child(_powers)
	c.add_child(_tools)
	_strip.add_child(c)
	add_child(_strip)
	_strip.add_to_group(Toasts.SOLID)
	_card.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT)
	_card.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_card.offset_top = 86
	_card.offset_right = -14
	_card.custom_minimum_size.x = 400
	_card.add_theme_stylebox_override("panel", Look.plate("card", 16, 14))
	_card.visible = false
	add_child(_card)
	_card.add_to_group(Toasts.SOLID)
	_timer.one_shot = true
	_timer.wait_time = WASTE
	_timer.timeout.connect(_refresh)
	add_child(_timer)
	Game.refreshed.connect(_clock)
	tree_exiting.connect(func() -> void:
		if Game.brush == self:
			Game.brush = null
			_mark([], []))
	resized.connect(func() -> void: fit(left))
	if beside:
		beside.resized.connect(func() -> void: fit(left))
	fit(left)
	_load()

func fit(at: float) -> void:
	left = at
	_strip.offset_left = at + 14
	if right >= 0.0:
		_strip.offset_right = right - size.x - 14
		_hang(right - size.x - 14)
		return
	var narrow := beside != null and size.x - at < SLIM
	_strip.offset_right = -14 if narrow else -335
	_strip.offset_bottom = -28 - beside.size.y if narrow else -14.0

func _hang(at: float) -> void:
	_card.offset_left = at - _card.size.x
	_card.offset_right = at

func _load() -> void:
	var r: Dictionary = await Net.ask("god.powers")
	if not r.ok or not is_inside_tree():
		return
	_list = r.result.powers
	_groups = r.result.groups
	_techs = r.result.techs
	_blocs = r.result.get("blocs", [])
	_play = Kit.button("", func() -> void: Game.set_auto(not Game.status.auto))
	Look.dress(_play, "seal")
	_play.custom_minimum_size.x = 104
	_tools.add_child(_play)
	Cards.attach(_play, "god.time")
	var back := Kit.button(Kit.t("god.time"), func() -> void: Game.open_panel.emit("tools", {"tab": "time"}))
	Look.dress(back, "night")
	Cards.attach(back, "god.time")
	_tools.add_child(back)
	var log_button := Kit.button(Kit.t("tab.deeds"), func() -> void: Game.open_panel.emit("tools", {"tab": "deeds"}))
	Look.dress(log_button, "night")
	Cards.attach(log_button, "god.log")
	_tools.add_child(log_button)
	var set := ButtonGroup.new()
	set.allow_unpress = true
	for g: String in _groups:
		var b := Kit.button(Kit.t("god.group." + g), func() -> void: pass)
		b.toggle_mode = true
		b.button_group = set
		Look.dress(b, "night")
		b.toggled.connect(func(on: bool) -> void: _show_group(g if on else ""))
		b.set_meta("god_group", g)
		Cards.attach(b, "god.powers")
		_tools.add_child(b)
	_clock()
	_show_group("")

func _clock() -> void:
	if _play:
		_play.text = Kit.t("god.pause" if Game.status.get("auto", false) else "god.play")

func _show_group(g: String) -> void:
	_group = g
	Kit.clear(_powers)
	_powers.visible = g != ""
	for p in _list:
		if p.group != g:
			continue
		var b := Kit.button(Game.action_text(p.id), func() -> void: choose(p.id))
		Look.dress(b, "night")
		Cards.attach(b, "action." + p.id)
		_powers.add_child(b)

func open_group(g: String) -> void:
	for b in _tools.get_children():
		if b.get_meta("god_group", "") == g:
			b.button_pressed = true

func choose(id: String, preset := {}) -> void:
	for p in _list:
		if p.id == id:
			if _power.is_empty() or _power.scope != p.scope:
				_clear()
			_power = p
	_params = {}
	_goal = {}
	_pointing = false
	_editing = false
	for f in _power.fields:
		if f.value != null:
			_params[f.id] = f.value
	_params.merge(preset, true)
	_params.erase("target")
	Game.brush = self if _power.brush else null
	_build()
	_timer.start()

func edit(step: Dictionary) -> void:
	_clear()
	choose(str(step.do), step.get("with", {}) if step.get("with") is Dictionary else {})
	_clear()
	_editing = true
	var t: Variant = step.get("with", {}).get("target") if step.get("with") is Dictionary else null
	if t is String:
		t = {"subject": t} if _power.scope in ["person", "firm"] else {("states" if Draft.state(t) >= 0 else "regions"): [t]}
	if t is Dictionary:
		for g in t.get("groups", []) + (["world"] if t.get("world", false) else []):
			_sets[g] = true
		_subject = t.get("subject")
		for k: String in ["states", "regions", "except"]:
			for x in t.get(k, []):
				var i := -1 if k == "except" else (Draft.state(str(x)) if k == "states" else Draft.region(str(x)))
				if i < 0:
					_extra[k] = _extra.get(k, []) + [x]
				else:
					(_states if k == "states" else _regions)[i] = true
	for f in _power.fields:
		if f.type == "place" and _params.get(f.id) != null:
			_extra[f.id] = _params[f.id]
			_params.erase(f.id)
	_build()
	_timer.start()

func close() -> void:
	_power = {}
	_card.visible = false
	Game.brush = null
	_clear()
	_mark([], [])

func is_open() -> bool:
	return not _power.is_empty()

func _clear() -> void:
	_regions = {}
	_states = {}
	_sets = {}
	_extra = {}
	_subject = null

func _build() -> void:
	Kit.clear(_card)
	_card.visible = true
	var c := Kit.col(9)
	c.add_child(Kit.row([Kit.wide(Kit.heading(Game.action_text(_power.id), "action." + _power.id)), Kit.cross(close)]))
	c.add_child(Kit.dim(Game.action_text(_power.id, true), 14))
	match _power.scope:
		"regions", "states":
			_land(c)
		"person", "firm":
			c.add_child(Kit.text(Kit.t("god.pick." + _power.scope), 14, Look.TEXT_DIM))
			var pick := EntityPicker.create([_power.scope])
			pick.start = GodPlan.target_text(str(_subject)) if _subject != null else ""
			pick.picked.connect(func(e: Dictionary) -> void:
				_subject = e.get("id")
				_timer.start())
			c.add_child(pick)
	for f in _power.fields:
		if f.type == "place":
			var b := CheckButton.new()
			b.text = Kit.t("god.point")
			b.toggled.connect(func(on: bool) -> void: _pointing = on)
			c.add_child(Kit.text(Kit.t("param.%s.%s" % [_power.id, f.id]), 14, Look.TEXT_DIM))
			c.add_child(b)
		else:
			var now: Dictionary = f.duplicate()
			now.value = _params.get(f.id, f.value)
			c.add_child(GodField.create(_power.id, now, _blocs if f.type == "bloc" else _techs, _put))
	_aim = Kit.para("", 15, Look.TEXT, Look.ui_medium)
	_say = Kit.col(4)
	c.add_child(Kit.line())
	c.add_child(_aim)
	c.add_child(_say)
	_do = Kit.button(Kit.t("ui.do"), _execute, true)
	_draft = Kit.button(Kit.t("god.to_lab"), _to_lab)
	Cards.attach(_draft, "god.lab")
	_do.disabled = true
	_draft.disabled = true
	_script = Kit.button(Kit.t("scenario.keep" if _editing else "scenario.put"), _to_scenario)
	Cards.attach(_script, "scenario.editor")
	c.add_child(Kit.flow([_do, _draft, _script], 8))
	var s := Kit.scroll(c)
	_card.add_child(s)
	var room := func() -> void:
		if is_instance_valid(s) and is_inside_tree():
			var low := size.y - beside.position.y + 48 if right >= 0.0 else maxf(190, size.y - _strip.position.y + 48)
			s.custom_minimum_size.y = minf(c.get_combined_minimum_size().y + 6, size.y - 86 - low)
			_card.reset_size()
			_hang(right - size.x - 14 if right >= 0.0 else -14.0)
	c.minimum_size_changed.connect(room)
	c.resized.connect(room)
	_strip.resized.connect(room)
	s.tree_exiting.connect(func() -> void: _strip.resized.disconnect(room))
	room.call_deferred()

func _land(c: VBoxContainer) -> void:
	c.add_child(Kit.dim(Kit.t("god.paint." + _power.scope), 13))
	var sets := OptionButton.new()
	sets.fit_to_longest_item = false
	sets.clip_text = true
	sets.add_item(Kit.t("god.add_set"))
	var names := GodPlan.sets()
	for n: String in names:
		sets.add_item(GodPlan.group_text(n))
	sets.item_selected.connect(func(i: int) -> void:
		if i > 0:
			_sets[names[i - 1]] = true
		sets.select(0)
		_timer.start())
	var clean := Kit.button(Kit.t("god.clear"), func() -> void:
		_clear()
		_timer.start())
	c.add_child(Kit.row([Kit.wide(sets), clean]))
	var pick := EntityPicker.create(["country"])
	pick.picked.connect(func(e: Dictionary) -> void:
		_states[int(str(e.id).get_slice(":", 1))] = true
		_timer.start())
	c.add_child(pick)
	if _power.scope == "regions":
		var whole := CheckButton.new()
		whole.text = Kit.t("god.whole_states")
		whole.button_pressed = _whole
		whole.toggled.connect(func(on: bool) -> void: _whole = on)
		c.add_child(whole)

func _put(id: String, v: Variant) -> void:
	if v == null:
		_params.erase(id)
	elif id == "party":
		_states = {int(str(v).get_slice(":", 1)): true}
		_params.party = str(v).get_slice(":", 2)
	else:
		_params[id] = v
	_timer.start()

func paint(region: int, begin: bool, state := false) -> void:
	if region < 0 or _power.is_empty():
		return
	var owner := int(Game.owners[region]) if region < Game.owners.size() else -1
	var by_state: bool = not _pointing and (_power.scope == "states" or _whole or state)
	var into: Dictionary = _goal if _pointing else (_states if by_state else _regions)
	var key := owner if by_state else region
	if begin:
		_erase = into.has(key)
	if _erase:
		into.erase(key)
	else:
		into[key] = true
	_mark(_shown(), _goal.keys())
	_timer.start()

func _shown() -> Array:
	var out := _regions.duplicate()
	if not _states.is_empty():
		for i in Game.owners.size():
			if _states.has(int(Game.owners[i])):
				out[i] = true
	return out.keys()

func _mark(hit: Array, goal: Array) -> void:
	if is_inside_tree():
		get_tree().call_group("map", "mark", hit, goal)

func target() -> Dictionary:
	if _power.scope == "world":
		return {}
	if _power.scope in ["person", "firm"]:
		return {"subject": _subject} if _subject != null else {}
	var t := {}
	if _extra.has("except"):
		t.except = _extra.except
	var sets := _sets.keys()
	if sets.has("world"):
		t.world = true
		sets.erase("world")
	if not sets.is_empty():
		t.groups = sets
	if not _states.is_empty():
		t.states = _states.keys().map(func(i: int) -> String: return "country:%d" % i)
	if _extra.has("states"):
		t.states = t.get("states", []) + _extra.states
	if not _regions.is_empty():
		t.regions = _regions.keys().map(func(i: int) -> String: return "region:%d" % i)
	if _extra.has("regions"):
		t.regions = t.get("regions", []) + _extra.regions
	return t

func _all() -> Dictionary:
	var p := _params.duplicate(true)
	p.target = target()
	for f in _power.fields:
		if f.type == "place" and _goal.is_empty() and _extra.has(f.id):
			p[f.id] = _extra[f.id]
		if f.type == "place" and not _goal.is_empty():
			p[f.id] = {"regions": _goal.keys().map(func(i: int) -> String: return "region:%d" % i)}
	return p

func _refresh() -> void:
	if _power.is_empty():
		return
	_serial += 1
	var now := _serial
	var p := _all()
	var id := str(_power.id)
	var a: Dictionary = await Net.ask("god.aim", {"target": p.target})
	if now != _serial or not is_inside_tree():
		return
	var r: Dictionary = await Net.ask("action.preview", {"action": id, "params": p})
	if now != _serial or _power.is_empty() or not is_inside_tree():
		return
	var hit: Array = a.result.regions if a.ok else []
	if _power.brush:
		_mark(hit.map(func(x: Variant) -> int: return int(x)), _goal.keys())
	_aim.visible = _power.scope != "world"
	_aim.text = Kit.t("god.nothing")
	if a.ok and not hit.is_empty() and _power.brush:
		_aim.text = Kit.t("god.hit", {"regions": hit.size(), "states": a.result.states.size(), "people": people(float(a.result.people))}) + "\n" + GodPlan.target_text(p.target)
	elif not _power.brush:
		_aim.visible = false
	Kit.clear(_say)
	_do.disabled = not r.ok or Game.busy
	_draft.disabled = not r.ok
	if not r.ok:
		_say.add_child(Kit.para(_plain(r.error), 14, Look.AMBER))
		return
	for k in r.result.effects:
		if k in ["aim_regions", "aim_states", "aim_people"] or k == "aim_gdp" and not _power.brush:
			continue
		_say.add_child(Kit.row([Kit.para(Kit.t("god.effect." + k), 14, Look.TEXT_DIM), Kit.number(effect(k, float(r.result.effects[k])), Look.TEXT, 16)]))

func _plain(s: String) -> String:
	for f in _power.fields:
		for q in ["„%s”", "“%s”"]:
			s = s.replace(q % f.id, q % Kit.t("param.%s.%s" % [_power.id, f.id]))
	return s

static func people(n: float) -> String:
	if n >= 1e6:
		return I18n.num(n / 1e6, 1) + " " + Kit.t("unit.million")
	return I18n.num(n / 1e3, 0) + " " + Kit.t("unit.thousand") if n >= 1e4 else I18n.num(n, 0)

static func effect(k: String, v: float) -> String:
	if k in ["aim_gdp", "lethality", "infected_unchecked", "output_share", "world_output", "damage", "supply_change"]:
		return I18n.percent(v, 1)
	if k in ["people", "deaths_year", "dead_unchecked", "dead", "homeless", "living_there"]:
		return people(v)
	return I18n.num(v, 0 if absf(v) >= 20 or v == floorf(v) else 2)

func _execute() -> void:
	_do.disabled = true
	var r: Dictionary = await Game.act(_power.id, _all())
	if r.ok and is_inside_tree() and is_open():
		_clear()
		_goal = {}
		_mark([], [])
	_timer.start()

func _to_lab() -> void:
	GodPlan.add(_power.id, _all())
	Game.notice.emit(Kit.t("god.to_lab.done", {"branch": GodPlan.title(GodPlan.branches.size() - 1)}), false)

func _to_scenario() -> void:
	await Draft.ready()
	var r: Dictionary = await Net.ask("scenario.step", {"step": {"do": _power.id, "with": _all()}, "lead": Draft.now.country})
	if not r.ok:
		Game.notice.emit(r.error, true)
		return
	if not _editing:
		Draft.editing = {}
	Draft.put(r.result.step)
	Game.notice.emit(Kit.t("scenario.kept" if _editing else "scenario.put.done"), false)
	if _editing:
		close()

func _unhandled_input(e: InputEvent) -> void:
	if is_open() and e.is_action_pressed("ui_cancel"):
		close()
		get_viewport().set_input_as_handled()
