class_name CompareForm
extends VBoxContainer

signal closed
const OVERVIEW := ["output", "trade_real", "price.semiconductors", "made.electronics_ind", "inflation", "unemployment", "stock"]
const RATES := ["growth", "inflation", "unemployment", "approval", "mood", "stability", "trust", "gini", "crime", "legitimacy", "unrest", "coup_risk", "bond_yield", "policy_rate", "shadow_share", "health", "education", "fear"]
const HIDDEN := ["states", "democracies", "wars", "warming", "capital", "gdp"]
const LINES := 5
static var _shown := ""
static var _area := "world"
static var _figure := "output"
static var _few := false
var _families: Array = []
var _family := {}
var _left := {}
var _years := NumberField.new()
var _runs := NumberField.new()
var _go: Button
var _setup := Kit.col(8)
var _state := Kit.col(6)
var _result := Kit.col(10)
var _drawn: Array = []

static func create() -> CompareForm:
	return CompareForm.new()

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 12)
	add_child(_setup)
	add_child(_state)
	add_child(_result)
	Net.pushed.connect(_on_push)
	var r: Dictionary = await Net.ask("scenario.list")
	if not r.ok or not is_inside_tree():
		return
	_families = r.result.get("families", [])
	if _families.is_empty():
		_setup.add_child(Kit.para(Kit.t("compare.none"), 15, Look.AMBER))
		return
	_family = _families[0]
	_fill(r.result.library)
	var s: Dictionary = await Net.ask("lab.status")
	if s.ok and is_inside_tree():
		_progress(s.result)
	await _results()

func _exit_tree() -> void:
	if Net.pushed.is_connected(_on_push):
		Net.pushed.disconnect(_on_push)

func _on_push(kind: String, data: Variant) -> void:
	if kind == "lab" and data is Dictionary:
		_progress(data)
		if data.has("result"):
			_shown = str(data.result)
			await _results()

func _spin(s: SpinBox, lo: int, hi: int, now: int) -> SpinBox:
	s.min_value = lo
	s.max_value = hi
	s.value = now
	return s

func _fill(library: Array) -> void:
	Kit.clear(_setup)
	if _families.size() > 1:
		var pick := OptionButton.new()
		for f in _families:
			pick.add_item(I18n.pick(f.name))
		pick.select(_families.find(_family))
		pick.item_selected.connect(func(i: int) -> void:
			_family = _families[i]
			_left = {}
			_fill(library))
		_setup.add_child(pick)
	_setup.add_child(Kit.para(I18n.pick(_family.name), 21, Look.TEXT, Look.caps_bold))
	_setup.add_child(Kit.para(I18n.pick(_family.about), 15, Look.TEXT_DIM))
	_setup.add_child(Kit.para(I18n.pick(_family.limits), 14, Look.TEXT_DIM))
	for id: String in _family.scenarios:
		var at := library.find_custom(func(x: Dictionary) -> bool: return x.id == id)
		if at < 0:
			continue
		var b := CheckBox.new()
		b.text = I18n.pick(library[at].name)
		b.button_pressed = not _left.has(id)
		b.toggled.connect(func(on: bool) -> void:
			if on:
				_left.erase(id)
			else:
				_left[id] = true)
		_setup.add_child(b)
	_setup.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("lab.years"))), _spin(_years, 1, 50, int(_family.years))]))
	_setup.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("lab.runs"))), _spin(_runs, 3, 20, int(_family.runs))]))
	_go = Kit.button(Kit.t("compare.start"), _start, true)
	_setup.add_child(Kit.row([Kit.fill(), _go]))

func _start() -> void:
	var list: Array = _family.scenarios.filter(func(id: String) -> bool: return not _left.has(id))
	var r: Dictionary = await Net.ask("lab.compare", {"family": _family.id, "scenarios": list, "years": int(_years.value), "runs": int(_runs.value), "lang": I18n.lang})
	if not is_inside_tree():
		return
	if not r.ok:
		Game.notice.emit(r.error, true)
	else:
		_progress({"running": true, "name": r.result.name, "done": 0, "total": 1})

func _progress(s: Dictionary) -> void:
	Kit.clear(_state)
	var on: bool = s.get("running", false)
	if is_instance_valid(_go):
		_go.disabled = on
	if on:
		var k := float(s.done) / maxf(float(s.total), 1.0)
		_state.add_child(Kit.para(Kit.t("lab.running", {"name": s.name, "percent": I18n.percent(k, 0), "branch": s.get("branch", "")}), 15, Look.AMBER))
		if s.has("seconds_left"):
			_state.add_child(Kit.dim(Kit.t("lab.left", {"n": I18n.num(ceilf(float(s.seconds_left) / 60.0), 0)}), 14))
		var bar := Kit.bar(k, Look.BLUE, 10, 200)
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_state.add_child(bar)
		_state.add_child(Kit.button(Kit.t("lab.cancel"), func() -> void: await Net.ask("lab.cancel")))
	elif s.has("error"):
		_state.add_child(Kit.para(I18n.error(str(s.error)), 15, Look.AMBER))
	elif s.get("cancelled", false):
		_state.add_child(Kit.para(Kit.t("lab.cancelled"), 15, Look.AMBER))

func _results() -> void:
	var l: Dictionary = await Net.ask("lab.list")
	if not l.ok or not is_inside_tree():
		return
	if not l.result.has(_shown):
		var own: Array = l.result.filter(func(n: String) -> bool: return _families.any(func(f: Dictionary) -> bool: return f.name.values().any(func(x: String) -> bool: return n.begins_with(x.replace(":", "").replace(",", "")))))
		if own.is_empty():
			Kit.clear(_result)
			return
		_shown = own[0]
	var r: Dictionary = await Net.ask("lab.report", {"name": _shown})
	if not is_inside_tree():
		return
	Kit.clear(_result)
	if not r.ok:
		_result.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	_report(r.result)

static func named(k: String) -> String:
	var tail := k.get_slice(".", 1)
	if k.begins_with("made."):
		return Kit.t("compare.made", {"what": _of(Game.defs.industries, tail)})
	if k.begins_with("price."):
		return Kit.t("compare.price", {"what": _of(Game.defs.goods, tail)})
	if k.begins_with("sector."):
		return Kit.t("compare.sector", {"what": Kit.t("compare.sector." + tail)})
	if I18n.has("compare.metric." + k):
		return Kit.t("compare.metric." + k)
	return GodLab.metric(k)

static func _of(list: Array, id: String) -> String:
	var at := list.find_custom(func(x: Dictionary) -> bool: return x.id == id)
	return I18n.pick(list[at].name) if at >= 0 else id

func _area_name(a: String) -> String:
	match a:
		"world": return Kit.t("god.target.world")
		"exchanges": return Kit.t("compare.exchanges")
		"currencies": return Kit.t("compare.currencies")
	return GodPlan._name(a)

func _title(k: String) -> String:
	return GodPlan._name(k) if _area in ["exchanges", "currencies"] else named(k)

static func _shift(cell: Dictionary, span := "average") -> String:
	var e: Dictionary = cell.effect[span] if cell.has("effect") else {}
	if e.is_empty():
		return "-"
	var size: String = Kit.signed(float(e.value)) + (" " + Kit.t("lab.points") if cell.effect.points else "%")
	if _few:
		return "(" + size + ")"
	return size if e.real else Kit.t("compare.noise")

static func _label(t: String) -> Control:
	var b := Kit.row([Kit.text(t, 15)])
	b.custom_minimum_size.x = 250
	return b

static func _noise(cell: Dictionary) -> String:
	if not cell.has("effect"):
		return "-"
	return "±" + I18n.num(float(cell.effect.average.noise) * 100.0, 2) + (" " + Kit.t("lab.points") if cell.effect.points else "%")

func _value(k: String, v: float) -> String:
	if k in RATES:
		return I18n.percent(v, 1)
	return I18n.num(v, 0 if absf(v) >= 100 else (2 if absf(v) >= 0.1 else 4))

func _report(r: Dictionary) -> void:
	var names: Array = r.plan.branches.map(func(b: Dictionary) -> String: return b.name)
	_result.add_child(Kit.heading(Kit.t("lab.results")))
	_result.add_child(Kit.dim(Kit.t("compare.what", {"years": int(r.months) / 12, "runs": int(r.plan.runs), "date": I18n.date(int(r.start))}), 14))
	for x in r.runs:
		for why in x.refused:
			_result.add_child(Kit.para("%s: %s" % [names[int(x.branch)], I18n.error(str(why))], 14, Look.AMBER))
	_few = int(r.plan.runs) < 3 or r.cancelled
	if _few:
		_result.add_child(Kit.para(Kit.t("compare.few"), 15, Look.AMBER))
	var world: Dictionary = r.table.world
	var keys: Array = OVERVIEW.filter(func(k: String) -> bool: return world.has(k))
	var rows: Array = []
	for i in range(1, names.size()):
		rows.append([_label(names[i])] + keys.map(func(k: String) -> String: return _noise(world[k][i]) if r.plan.branches[i].get("placebo", false) else _shift(world[k][i])))
	var wide := ScrollContainer.new()
	wide.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	wide.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	wide.add_child(Kit.table([Kit.t("compare.scenario")] + keys.map(func(k: String) -> String: return Kit.t("compare.short." + k)), rows))
	_result.add_child(wide)
	var areas: Array = r.table.keys()
	for a: String in ["currencies", "exchanges", "world"]:
		if areas.has(a):
			areas.erase(a)
			areas.push_front(a)
	if not areas.has(_area):
		_area = "world"
	var where := OptionButton.new()
	for a: String in areas:
		where.add_item(_area_name(a))
	where.select(areas.find(_area))
	where.item_selected.connect(func(i: int) -> void:
		_area = areas[i]
		_results())
	var figures: Array = r.table[_area].keys().filter(func(k: String) -> bool: return not k in HIDDEN)
	figures.sort_custom(func(a: String, b: String) -> bool: return _title(a).naturalnocasecmp_to(_title(b)) < 0)
	if not figures.has(_figure):
		_figure = figures[0]
	var what := OptionButton.new()
	what.fit_to_longest_item = false
	what.clip_text = true
	for k: String in figures:
		what.add_item(_title(k))
	what.select(figures.find(_figure))
	var box := Kit.col(8)
	what.item_selected.connect(func(i: int) -> void:
		_figure = figures[i]
		_detail(box, r, names))
	_result.add_child(Kit.row([Kit.wide(where), Kit.wide(what)]))
	_result.add_child(box)
	_drawn = range(mini(names.size(), LINES)) if _drawn.is_empty() else _drawn
	_detail(box, r, names)
	_result.add_child(Kit.dim(Kit.t("lab.csv", {"path": r.csv}), 13))
	_result.add_child(Kit.row([Kit.button(Kit.t("lab.open"), func() -> void: OS.shell_show_in_file_manager(str(r.csv))), Kit.fill()]))

func _detail(box: VBoxContainer, r: Dictionary, names: Array) -> void:
	Kit.clear(box)
	var line: Array = r.table[_area][_figure]
	var rows: Array = []
	for i in names.size():
		var x: Dictionary = line[i]
		rows.append([_label(names[i]), _value(_figure, float(x.average)), "" if i == 0 else (_noise(x) if r.plan.branches[i].get("placebo", false) else _shift(x)), _value(_figure, float(x.low)), _value(_figure, float(x.high)), "" if i == 0 or r.plan.branches[i].get("placebo", false) else _shift(x, "end")])
	box.add_child(Kit.table([Kit.t("compare.scenario"), Kit.t("compare.average"), Kit.t("compare.change"), Kit.t("compare.low"), Kit.t("compare.high"), Kit.t("compare.end")], rows))
	var chart := LineChart.new()
	chart.custom_minimum_size.y = 230
	var picks := Kit.flow([], 10)
	var draw := func() -> void:
		var data := {}
		for i: int in _drawn:
			if i < names.size():
				data[names[i]] = r.curves[_area][_figure][i].mean
		chart.show_series(data, int(r.start), _figure in RATES)
	for i in names.size():
		var b := CheckBox.new()
		b.text = names[i]
		b.button_pressed = i in _drawn
		b.toggled.connect(func(on: bool) -> void:
			if on and _drawn.size() >= LINES:
				b.set_pressed_no_signal(false)
				Game.notice.emit(Kit.t("compare.lines", {"n": LINES}), false)
				return
			if on:
				_drawn.append(i)
				_drawn.sort()
			else:
				_drawn.erase(i)
			draw.call())
		picks.add_child(b)
	box.add_child(chart)
	box.add_child(picks)
	draw.call()
