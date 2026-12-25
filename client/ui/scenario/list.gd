class_name ScenarioList
extends VBoxContainer

const TURNS := [1, 3, 6, 12]
var _all: Array = []
var _rows: Array = []
var _items := ItemList.new()
var _info := Kit.col(8)
var _how := OptionButton.new()
var _note := Kit.col(0)
var _go: Button
var _tools := Kit.flow([], 6)
var _length := OptionButton.new()
var _ways: Array = []
var _pick := -1

static func edit(scenario: Variant, id: String) -> void:
	var full: Dictionary = scenario
	if not full.has("format"):
		var got: Dictionary = await Net.ask("scenario.get", {"scenario": scenario})
		if not got.ok:
			Game.notice.emit(got.error, true)
			return
		full = got.result.scenario
	Game.notice.emit(Kit.t("menu.building"), false)
	var world := {"mode": "editor", "lang": I18n.lang, "turn_months": 1, "llm": {}, "name": Kit.t("scenario.editor.game", {"name": I18n.pick(full.name)}), "country": full.country if full.get("country") != null else "POL"}
	var r: Dictionary = await Net.ask("scenario.check", {"scenario": full, "lang": I18n.lang}) if not full.steps.is_empty() else {"ok": false}
	var sound: bool = r.ok and r.result.ok and full.get("kind") != "programme"
	if sound:
		var bare: Dictionary = full.duplicate(true)
		bare.timeline = []
		world.scenario = bare
	else:
		world.start = int(full.start)
	if full.get("seed") != null:
		world.seed = int(full.seed)
	var game: Dictionary = await Game.new_game(world)
	if not game.ok:
		return
	Draft.open(full, id)
	if r.ok:
		Draft.report = r.result
	Game.open_panel.emit("tools", {"tab": "scenario"})

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	add_to_group("scenario_list")
	add_child(Kit.dim(Kit.t("scenario.list.about"), 15))
	var fresh := Kit.button(Kit.t("scenario.new"), func() -> void: edit(Draft.blank(int(Game.defs.start)), ""))
	var file := Kit.button(Kit.t("scenario.from_file"), ScenarioShare.pick)
	var code := Kit.button(Kit.t("scenario.from_code"), ScenarioShare.paste)
	var ask := Kit.button(Kit.t("scenario.from_question"), func() -> void: Game.open_panel.emit("premise", {}))
	var against := Kit.button(Kit.t("compare.open"), func() -> void: Game.open_panel.emit("compare", {}))
	add_child(Kit.flow([ask, against, fresh, file, code], 6))
	_items.custom_minimum_size.y = 230
	_items.item_selected.connect(func(i: int) -> void: _describe(_rows[i]))
	add_child(_items)
	var box := Kit.scroll(_info)
	box.size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_child(box)
	add_child(_tools)
	_how.fit_to_longest_item = false
	_how.clip_text = true
	_how.item_selected.connect(func(_i: int) -> void: _explain())
	add_child(_how)
	add_child(_note)
	for m: int in TURNS:
		_length.add_item(Kit.t("ui.turn.%d" % m))
	_length.select(1)
	add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.turn"))), _length]))
	_go = Kit.button(Kit.t("menu.start"), _start, true)
	add_child(_go)
	Game.selected.connect(_from_map)
	refresh("")

func refresh(id: String) -> void:
	var r: Dictionary = await Net.ask("scenario.list")
	if not is_inside_tree():
		return
	if not r.ok:
		Game.notice.emit(r.error, true)
		return
	_all = []
	_rows = []
	_items.clear()
	_head("scenario.group.mine", r.result.mine)
	_head("scenario.group.library", r.result.library.filter(func(x: Dictionary) -> bool: return x.kind == "scenario"))
	_head("scenario.group.programmes", r.result.library.filter(func(x: Dictionary) -> bool: return x.kind == "programme"))
	for x in r.result.broken:
		_items.add_item("%s: %s" % [x.id, I18n.error(str(x.error))], null, false)
		_items.set_item_custom_fg_color(_items.item_count - 1, Look.RED)
		_rows.append(-1)
	var at := maxi(0, _all.find_custom(func(x: Dictionary) -> bool: return id != "" and x.id == id and x.mine))
	if not _all.is_empty():
		_items.select(_rows.find(at))
		_items.ensure_current_is_visible()
		_describe(at)

func _head(key: String, list: Array) -> void:
	if list.is_empty():
		return
	_items.add_item(Kit.t(key), null, false)
	_items.set_item_custom_fg_color(_items.item_count - 1, Look.TEXT_DIM)
	_rows.append(-1)
	for x in list:
		_items.add_item("   " + I18n.pick(x.name))
		_rows.append(_all.size())
		_all.append(x)

func _describe(i: int) -> void:
	if i < 0:
		return
	_pick = i
	var x: Dictionary = _all[i]
	Kit.clear(_info)
	_info.add_child(Kit.para(I18n.pick(x.name), 21, Look.TEXT, Look.caps_bold))
	_info.add_child(ScenarioSheet.facts(x, int(x.steps), int(x.moments)))
	if x.points != null:
		for j in x.points.size():
			_info.add_child(Kit.para("%d. %s" % [j + 1, I18n.pick(x.points[j]) if x.points[j] != null else ""], 14, Look.TEXT_DIM))
	if x.country != null and Draft.state(str(x.country)) >= 0:
		Game.select("country:%d" % Draft.state(str(x.country)))
	Kit.clear(_tools)
	var ref := _ref(x)
	_tools.add_child(Kit.button(Kit.t("scenario.edit"), func() -> void: edit(ref, str(x.id) if x.mine else "")))
	_tools.add_child(Kit.button(Kit.t("scenario.copy_code"), func() -> void: ScenarioShare.copy(ref)))
	_tools.add_child(Kit.button(Kit.t("scenario.to_file"), func() -> void: ScenarioShare.export(ref)))
	if x.mine:
		_tools.add_child(Kit.button(Kit.t("scenario.remove"), func() -> void:
			await Net.ask("scenario.remove", {"id": x.id})
			refresh("")))
	_ways = ["watch", "play", "decreed"] if x.kind == "programme" else (["lead", "observe", "other"] if x.country != null else ["observe", "other"])
	_how.clear()
	for w: String in _ways:
		_how.add_item(_way(w))
	_how.select(0)
	_explain()

func _ref(x: Dictionary) -> Dictionary:
	return {"id": x.id, "mine": x.mine}

func _way(w: String) -> String:
	if w == "lead":
		return Kit.t("scenario.you_lead", {"who": GodPlan.target_text(str(_all[_pick].country))})
	return Kit.t(("menu.scenarios." if w in ["watch", "play", "decreed"] else "scenario.way.") + w)

func _explain() -> void:
	Kit.clear(_note)
	var w: String = _ways[maxi(0, _how.selected)]
	if w in ["watch", "play", "decreed"]:
		_note.add_child(Kit.para(Kit.t("menu.scenarios.%s.about" % w), 14, Look.TEXT_DIM))
	elif w == "other":
		var c := _chosen()
		_note.add_child(Kit.para(Kit.t("scenario.way.other.none") if c < 0 else Kit.t("scenario.you_lead", {"who": Game.country_name(c)}), 14, Look.AMBER if c < 0 else Look.GREEN))

func _chosen() -> int:
	var e := Game.selection
	var c := -1
	if e.begins_with("country:"):
		c = int(e.get_slice(":", 1))
	elif e.begins_with("region:"):
		c = Draft.state(str(Game.defs.regions[int(e.get_slice(":", 1))].iso3))
	return c if c >= 0 and str(Game.defs.countries[c].tier).to_lower() == "full" else -1

func _from_map(_e: String) -> void:
	if is_inside_tree() and not _ways.is_empty():
		_explain()

func _start() -> void:
	if _pick < 0:
		return
	var x: Dictionary = _all[_pick]
	var w: String = _ways[maxi(0, _how.selected)]
	var more := {"name": I18n.pick(x.name)}
	match w:
		"watch": more.merge({"mode": "observer", "enact": true})
		"play": more.merge({"mode": "play", "enact": false})
		"decreed": more.merge({"mode": "play", "enact": true})
		"observe": more.mode = "observer"
		"other":
			if _chosen() < 0:
				Game.notice.emit(Kit.t("scenario.way.other.none"), true)
				return
			more.merge({"mode": "play", "country": Game.defs.countries[_chosen()].iso3})
	_go.disabled = true
	_go.text = Kit.t("menu.building")
	var r: Dictionary = await ScenarioShare.play(_ref(x), TURNS[_length.selected], more)
	if not r.ok and is_instance_valid(_go):
		_go.disabled = false
		_go.text = Kit.t("menu.start")
