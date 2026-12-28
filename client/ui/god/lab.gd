class_name GodLab
extends VBoxContainer

const WORLD := ["gdp", "population", "growth", "inflation", "unemployment", "approval", "mood", "stability", "wars", "states", "democracies", "warming"]
const STATE := ["gdp_real", "population", "growth", "inflation", "unemployment", "wage", "approval", "stability", "debt", "exports", "imports", "military"]
const RATES := ["growth", "inflation", "unemployment", "approval", "mood", "stability", "trust", "gini", "crime", "legitimacy", "unrest", "coup_risk", "bond_yield", "policy_rate", "shadow_share", "health", "education"]
const SCALE := {"gdp": 1e6, "population": 1e3}
const KNOWN := ["gdp", "growth", "inflation", "unemployment", "approval", "mood", "stability", "gdp_real", "wage", "debt"]
static var _area := "world"
var _state := VBoxContainer.new()
var _result := VBoxContainer.new()
var _start: Button

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 12)
	Net.pushed.connect(_on_push)

func _exit_tree() -> void:
	if Net.pushed.is_connected(_on_push):
		Net.pushed.disconnect(_on_push)

func _on_push(kind: String, data: Variant) -> void:
	if kind == "lab" and data is Dictionary:
		_progress(data)
		if data.has("result"):
			GodPlan.shown = str(data.result)
			await _results()

func fill() -> void:
	Kit.clear(self)
	add_child(Kit.dim(Kit.t("lab.about"), 15))
	var name := LineEdit.new()
	name.placeholder_text = Kit.t("lab.name")
	add_child(name)
	add_child(Kit.row([Kit.wide(_term("lab.years")), _spin(1, 50, GodPlan.years, func(v: int) -> void: GodPlan.years = v)]))
	add_child(Kit.row([Kit.wide(_term("lab.runs")), _spin(1, 20, GodPlan.runs, func(v: int) -> void: GodPlan.runs = v)]))
	add_child(_term("lab.follow"))
	var chosen := Kit.flow([], 6)
	for iso in GodPlan.countries:
		var b := Kit.button(GodPlan._name(iso) + "  ×", func() -> void:
			GodPlan.countries.erase(iso)
			fill())
		Cards.skip(b)
		chosen.add_child(b)
	add_child(chosen)
	var pick := EntityPicker.create(["country"])
	pick.picked.connect(func(e: Dictionary) -> void:
		var iso: String = Game.defs.countries[int(str(e.id).get_slice(":", 1))].iso3
		if not GodPlan.countries.has(iso):
			GodPlan.countries.append(iso)
		fill())
	add_child(pick)
	for i in GodPlan.branches.size():
		add_child(_branch(i))
	var more := Kit.button(Kit.t("lab.add_branch"), func() -> void:
		GodPlan.branches.append({"name": "", "steps": []})
		fill())
	more.disabled = GodPlan.branches.size() >= 5
	_start = Kit.button(Kit.t("lab.start"), func() -> void:
		var r: Dictionary = await Net.ask("lab.start", {"plan": GodPlan.plan(name.text)})
		if not r.ok:
			Game.notice.emit(r.error, true)
		else:
			_progress({"running": true, "name": r.result.name, "done": 0, "total": 1}), true)
	Cards.attach(more, "god.lab")
	Cards.attach(_start, "god.lab")
	add_child(Kit.row([_start, more]))
	_state = Kit.col(6)
	add_child(_state)
	_result = Kit.col(10)
	add_child(_result)
	var s: Dictionary = await Net.ask("lab.status")
	if s.ok and is_inside_tree():
		_progress(s.result)
	await _results()

func _term(key: String) -> Label:
	return Kit.term(Kit.t(key), "god.lab", 16)

func _spin(lo: int, hi: int, now: int, f: Callable) -> SpinBox:
	var s := NumberField.new()
	s.min_value = lo
	s.max_value = hi
	s.value = now
	s.value_changed.connect(func(v: float) -> void: f.call(int(v)))
	return s

func _branch(i: int) -> Control:
	var b: Dictionary = GodPlan.branches[i]
	var c := Kit.col(5)
	var name := LineEdit.new()
	name.text = b.name
	name.placeholder_text = Kit.t("lab.branch", {"n": char(65 + i)})
	name.text_changed.connect(func(s: String) -> void: b.name = s)
	var head := Kit.row([Kit.wide(name)])
	if GodPlan.branches.size() > 1:
		var drop := Kit.cross(func() -> void:
			GodPlan.branches.remove_at(i)
			fill())
		Cards.skip(drop)
		head.add_child(drop)
	c.add_child(head)
	if b.steps.is_empty():
		c.add_child(Kit.dim(Kit.t("lab.empty"), 14))
	for s in b.steps:
		var about := Kit.col(0)
		var n := Kit.text(Game.action_text(s.action), 15)
		Cards.attach(n, "action." + str(s.action))
		about.add_child(n)
		about.add_child(Kit.dim(GodPlan.target_text(s.params.get("target")) + " · " + GodPlan.params_text(s.action, s.params), 13))
		var after := _spin(0, 599, int(s.after), func(v: int) -> void: s.after = v)
		after.prefix = Kit.t("lab.after")
		after.suffix = Kit.t("unit.field.months")
		var drop := Kit.cross(func() -> void:
			b.steps.erase(s)
			fill())
		Cards.skip(drop)
		c.add_child(Kit.row([about, after, drop]))
	return Kit.card(c)

func _progress(s: Dictionary) -> void:
	Kit.clear(_state)
	var on: bool = s.get("running", false)
	if is_instance_valid(_start):
		_start.disabled = on
	if on:
		var k := float(s.done) / maxf(float(s.total), 1.0)
		_state.add_child(Kit.para(Kit.t("lab.running", {"name": s.name, "percent": I18n.percent(k, 0), "branch": s.get("branch", "")}), 15, Look.AMBER))
		if s.has("seconds_left"):
			_state.add_child(Kit.dim(Kit.t("lab.left", {"n": I18n.num(ceilf(float(s.seconds_left) / 60.0), 0)}), 14))
		var bar := Kit.bar(k, Look.BLUE, 10, 200)
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_state.add_child(bar)
		var stop := Kit.button(Kit.t("lab.cancel"), func() -> void: await Net.ask("lab.cancel"))
		Cards.skip(stop)
		_state.add_child(stop)
	elif s.has("error"):
		_state.add_child(Kit.para(I18n.error(str(s.error)), 15, Look.AMBER))
	elif s.get("cancelled", false):
		_state.add_child(Kit.para(Kit.t("lab.cancelled"), 15, Look.AMBER))

func _results() -> void:
	var l: Dictionary = await Net.ask("lab.list")
	if not l.ok or not is_inside_tree():
		return
	Kit.clear(_result)
	if l.result.is_empty():
		return
	if not l.result.has(GodPlan.shown):
		GodPlan.shown = l.result[0]
	_result.add_child(Kit.heading(Kit.t("lab.results"), "god.lab"))
	var o := OptionButton.new()
	for n in l.result:
		o.add_item(n)
	o.select(l.result.find(GodPlan.shown))
	o.item_selected.connect(func(i: int) -> void:
		GodPlan.shown = l.result[i]
		_results())
	var gone := Kit.button(Kit.t("lab.remove"), func() -> void:
		await Net.ask("lab.remove", {"name": GodPlan.shown})
		_results())
	Cards.skip(gone)
	_result.add_child(Kit.row([Kit.wide(o), gone]))
	var r: Dictionary = await Net.ask("lab.report", {"name": GodPlan.shown})
	if not is_inside_tree():
		return
	if not r.ok:
		_result.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	_report(r.result)

static func metric(k: String) -> String:
	return Kit.t("lab.metric." + k) if I18n.has("lab.metric." + k) else Kit.t("metric." + k)

func _report(r: Dictionary) -> void:
	var areas: Array = r.curves.keys()
	areas.erase("world")
	areas.push_front("world")
	if not areas.has(_area):
		_area = "world"
	var pick := Kit.flow([], 4)
	for a: String in areas:
		var b := Kit.button(Kit.t("god.target.world") if a == "world" else GodPlan._name(a), func() -> void:
			_area = a
			_results())
		b.disabled = a == _area
		Cards.skip(b)
		pick.add_child(b)
	_result.add_child(Kit.dim(Kit.t("lab.what", {"years": int(r.months) / 12, "runs": int(r.plan.runs), "date": I18n.date(int(r.start))}), 14))
	_result.add_child(pick)
	var names: Array = r.plan.branches.map(func(b: Dictionary) -> String: return b.name)
	var refused: Array[String] = []
	for x in r.runs:
		for why in x.refused:
			if not refused.has(str(why)):
				refused.append(str(why))
	for why in refused:
		var action := why.get_slice(": ", 0)
		_result.add_child(Kit.para(Kit.t("lab.refused", {"power": Game.action_text(action), "why": I18n.error(why.trim_prefix(action + ": "))}), 14, Look.AMBER))
	var rows: Array = []
	var curves: Dictionary = r.curves[_area]
	var wanted: Array = (WORLD if _area == "world" else STATE).filter(func(k: String) -> bool: return curves.has(k))
	for k: String in wanted:
		var line: Array = r.table[_area][k]
		var row: Array = [_named(k)]
		for b in line:
			row.append(_value(k, float(b.mean)) + ("  ± " + _value(k, float(b.spread)) if float(b.spread) > 0.0 else ""))
		if line.size() > 1:
			var from := float(line[0].mean)
			var gap := float(line[-1].mean) - from
			row.append(Kit.signed(gap) + (" " + Kit.t("lab.points") if k in RATES else "") if k in RATES else (Kit.signed(gap / absf(from)) + "%" if absf(from) > 1e-9 and k not in ["wars", "states", "democracies", "warming"] else Kit.signed(gap, false)))
		rows.append(row)
	var head: Array = [Kit.t("lab.figure")] + names
	if names.size() > 1:
		head.append(Kit.t("lab.difference"))
	_result.add_child(Kit.table(head, rows))
	for k: String in wanted:
		_result.add_child(_named(k))
		var data := {}
		for i in names.size():
			var line: Array = curves[k][i].mean
			if k == "population" or _area == "world":
				line = line.map(func(v: float) -> float: return v / SCALE.get(k, 1.0))
			data[names[i] if not data.has(names[i]) else "%s %d" % [names[i], i + 1]] = line
		var ch := LineChart.new()
		Cards.attach(ch, k if k in KNOWN else "god.lab")
		_result.add_child(ch)
		ch.show_series(data, int(r.start), k in RATES)
	_result.add_child(Kit.heading(Kit.t("lab.only"), "god.lab"))
	if r.only.is_empty():
		_result.add_child(Kit.dim(Kit.t("lab.only.none"), 15))
	var kinds := {}
	for x in r.only:
		if not kinds.has(x.key):
			kinds[x.key] = []
		kinds[x.key].append(x)
	for key in kinds.keys().slice(0, 40):
		var c := Kit.col(2)
		for x in kinds[key].slice(0, 3):
			c.add_child(RichCard.create(I18n.date(int(x.date)) + " · " + I18n.pick(x.title), 15, Look.TEXT, Look.ui_medium))
			var share: Array[String] = []
			for i in names.size():
				share.append("%s: %s" % [names[i], I18n.percent(float(x.share[i]), 0)])
			c.add_child(Kit.dim(Kit.t("lab.share", {"list": ", ".join(share)}), 13))
		if kinds[key].size() > 3:
			c.add_child(Kit.dim(Kit.t("lab.alike", {"n": kinds[key].size() - 3}), 13))
		_result.add_child(Kit.card(c))
	_result.add_child(Kit.dim(Kit.t("lab.csv", {"path": r.csv}), 13))
	var open := Kit.button(Kit.t("lab.open"), func() -> void: OS.shell_show_in_file_manager(str(r.csv)))
	Cards.skip(open)
	_result.add_child(open)
	for n in _result.find_children("*", "Label", true, false):
		if not n.has_meta("card"):
			Cards.attach(n, "god.lab")

func _named(k: String) -> Label:
	return Kit.term(metric(k), k if k in KNOWN else "god.lab")

func _value(k: String, v: float) -> String:
	if k in RATES:
		return I18n.percent(v, 1)
	if k == "gdp" and _area == "world":
		return I18n.num(v / SCALE.gdp, 2)
	if k == "population":
		return I18n.num(v / 1000.0, 2 if absf(v) < 1e5 else 0)
	if k in ["gdp", "gdp_real", "debt", "exports", "imports"]:
		return I18n.money(v)
	return I18n.num(v, 0 if absf(v) >= 100 or v == floorf(v) else 2)
