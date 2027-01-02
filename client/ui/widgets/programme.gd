class_name Programme
extends VBoxContainer

const FILE := "user://program.txt"

static var _plan := {}
static var _status := {}
static var _owner := -1
static var _seeded := ""

var panel: PanelBase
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
		add_child(Kit.card(DraftPage.decreed(run)))
	add_child(Kit.para(Kit.t("programme.about"), 18, Look.TEXT, Look.ui_medium))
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
	panel.offer([{"id": "", "title": Kit.t("programme.read"), "text": "", "main": true, "run": read}])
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
	DraftPage.plan(self, _out, _plan, _next())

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
