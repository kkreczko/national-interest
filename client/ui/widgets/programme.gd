class_name Programme
extends VBoxContainer

const FILE := "user://program.txt"

static var _plan := {}
static var _status := {}
static var _owner := -1
static var _seeded := ""

var _out := Kit.col(10)
var _text := TextEdit.new()

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	if _owner != Game.me():
		_owner = Game.me()
		_plan = {}
		_status = {}
	var run = Game.status.get("meta", {}).get("programme")
	if run is Dictionary and run.enacted:
		add_child(Kit.card(DraftPage.decreed(run) if Look.look == "d" else _decreed(run)))
	add_child(Kit.para(Kit.t("programme.about"), 18, Look.TEXT, Look.ui_medium) if Look.look == "d" else Kit.dim(Kit.t("programme.about"), 15))
	_text.custom_minimum_size.y = 170
	_text.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_text.placeholder_text = Kit.t("programme.placeholder")
	_text.text = FileAccess.get_file_as_string(FILE) if FileAccess.file_exists(FILE) else ""
	if run is Dictionary and not run.enacted:
		var mark := "%s:%s" % [run.id, Game.status.meta.get("name", "")]
		for p in Game.defs.get("programmes", []):
			if p.id == run.id and (_seeded != mark or _text.text.strip_edges() == ""):
				_seeded = mark
				_text.text = str(p.text)
	add_child(_text)
	add_child(Kit.row([Cards.skip(Kit.button(Kit.t("programme.read"), read, true))]))
	add_child(_out)
	if not _plan.is_empty():
		_show()

func read() -> void:
	if _text.text.strip_edges() == "":
		return
	var f := FileAccess.open(FILE, FileAccess.WRITE)
	if f:
		f.store_string(_text.text)
		f.close()
	Kit.clear(_out)
	_out.add_child(Kit.dim(Kit.t("ui.law.reading"), 15))
	var r: Dictionary = await Net.ask("politics.plan", {"text": _text.text, "country": Game.me()})
	if not is_inside_tree():
		return
	Kit.clear(_out)
	if not r.ok:
		_out.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	_plan = r.result
	_status = {}
	_show()

func _show() -> void:
	Kit.clear(_out)
	if Look.look == "d":
		DraftPage.plan(self, _out, _plan, _next())
		return
	if _plan.title != null:
		_out.add_child(Kit.heading(str(_plan.title)))
	var ready: int = _plan.points.filter(func(p: Dictionary) -> bool: return not p.laws.is_empty() or p.actions.any(func(a: Dictionary) -> bool: return a.available)).size()
	_out.add_child(Kit.para(Kit.t("programme.count", {"n": ready, "all": _plan.points.size()}), 16))
	if Game.can_act() and _next() >= 0:
		_out.add_child(Kit.row([Kit.button(Kit.t("programme.submit_all"), _submit_all)]))
	for i in _plan.points.size():
		_out.add_child(Kit.card(_point(i, _plan.points[i])))

func _decreed(run: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.heading(Kit.t("programme." + str(run.id))))
	c.add_child(Kit.dim(Kit.t("programme.decreed"), 14))
	for i in run.report.size():
		var p: Dictionary = run.report[i]
		c.add_child(Kit.para("%d. %s" % [i + 1, p.text], 15, Look.TEXT, Look.ui_bold))
		for x in p.done:
			var what := ""
			if x.has("law"):
				what = "; ".join(PackedStringArray((x.law if x.law is Array else []).map(func(y: Variant) -> String: return str(y))))
			else:
				var where := _where(x.params if x.params is Dictionary else {})
				what = str(x.get("name", x.action)) + ("" if where == "" else ": " + where)
			if x.has("error"):
				c.add_child(Kit.para("%s — %s" % [what, I18n.error(str(x.error))], 14, Look.AMBER))
			else:
				c.add_child(Kit.para("• " + what + ("" if not x.has("result") else " — " + str(x.result)), 14))
		for x in (p.lost if p.lost is Array else []):
			c.add_child(Kit.para(Kit.t("ui.law.unsupported", {"what": str(x)}), 13, Look.AMBER))
		if p.done.is_empty():
			c.add_child(Kit.para(Kit.t("ui.law.nothing"), 13, Look.AMBER))
	for x in run.later:
		c.add_child(Kit.dim("%s %s" % [Kit.t("programme.if_refused"), str(x.get("name", x.action))], 14))
	for x in run.after:
		c.add_child(Kit.para(Kit.t("programme.after", {"what": str(x)}), 14, Look.RED))
	return c

func _point(i: int, p: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.para("%d. %s" % [i + 1, p.text], 16, Look.TEXT, Look.ui_bold))
	for x in p.changes:
		c.add_child(Kit.para("• " + str(x), 15))
	for x in p.unsupported:
		c.add_child(Kit.para(Kit.t("ui.law.unsupported", {"what": str(x)}), 14, Look.AMBER))
	if not p.get("unread", []).is_empty():
		c.add_child(Kit.para(Kit.t("ui.law.unread", {"what": ", ".join(PackedStringArray(p.unread))}), 13, Look.TEXT_DIM))
	if p.laws.is_empty() and p.actions.is_empty() and p.unsupported.is_empty():
		c.add_child(Kit.para(Kit.t("ui.law.nothing"), 14, Look.AMBER))
	if p.problem != null and str(p.problem) != "":
		c.add_child(Kit.para(I18n.error(str(p.problem)), 14, Look.AMBER))
	if p.constitutional and not p.laws.is_empty():
		c.add_child(Kit.dim(Kit.t("programme.constitutional"), 13))
	if not p.laws.is_empty():
		var key := "law:%d" % i
		if _status.has(key):
			c.add_child(Kit.para(_status[key].text, 14, Look.GREEN if _status[key].ok else Look.RED))
		var box := Kit.col(6)
		var row := Kit.flow([], 6)
		if Game.can_act() and not (_status.has(key) and _status[key].ok):
			row.add_child(Kit.button(Kit.t("programme.submit"), func() -> void: _submit(i)))
		row.add_child(Kit.button(Kit.t("programme.forecast"), func() -> void:
			if box.get_child_count() > 0:
				Kit.clear(box)
			else:
				box.add_child(LawVote.create({"text": p.text, "title": p.title, "ops": p.laws, "changes": []}))))
		c.add_child(row)
		c.add_child(box)
	for a in p.actions:
		c.add_child(step(a))
	return c

static func step(a: Dictionary) -> Control:
	var c := Kit.col(4)
	var line := Kit.flow([], 6)
	var later: bool = str(a.when) == "refused"
	var where := _where(a.params)
	var label: String = a.name + ("" if where == "" else ": " + where)
	if later:
		line.add_child(Kit.dim(Kit.t("programme.if_refused"), 14))
	if a.available:
		line.add_child(Panels.act(a.action, a.params, label))
	else:
		line.add_child(Kit.dim(Kit.t("programme.unavailable", {"what": label}), 14))
	c.add_child(line)
	if a.problem != null and not later:
		c.add_child(Kit.para(I18n.error(str(a.problem)), 13, Look.AMBER))
	return c

static func _where(p: Dictionary) -> String:
	if p.has("country"):
		var i: int = Game.defs.countries.find_custom(func(c: Dictionary) -> bool: return c.iso3 == str(p.country))
		return Game.country_name(i) if i >= 0 else str(p.country)
	for k in ["bloc", "name"]:
		if p.has(k):
			return str(p[k])
	return ""

func _next() -> int:
	for i in _plan.points.size():
		if not _plan.points[i].laws.is_empty() and not _status.has("law:%d" % i):
			return i
	return -1

func _submit(i: int, alone := true) -> bool:
	var p: Dictionary = _plan.points[i]
	var r: Dictionary = await Net.ask("action.execute", {"action": "politics.bill", "params": {"title": p.title, "text": p.text, "ops": p.laws}, "country": Game.me()})
	_status["law:%d" % i] = {"ok": r.ok, "text": r.result.text if r.ok else r.error}
	if alone:
		await Game.refresh()
		if is_inside_tree():
			_show()
	return r.ok

func _submit_all() -> void:
	for i in _plan.points.size():
		var key := "law:%d" % i
		if not _plan.points[i].laws.is_empty() and not (_status.has(key) and _status[key].ok):
			await _submit(i, false)
	await Game.refresh()
	if is_inside_tree():
		_show()
