class_name PremiseForm
extends VBoxContainer

signal closed
static var _text := ""
static var _draft := {}
var _start := OptionButton.new()
var _years: Array = []
var _write := TextEdit.new()
var _result := Kit.col(10)
var _go: Button

static func create() -> PremiseForm:
	return PremiseForm.new()

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	add_child(Kit.para(Kit.t("premise.about"), 15, Look.TEXT_DIM))
	_write.placeholder_text = Kit.t("premise.example")
	_write.custom_minimum_size.y = 110
	_write.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_write.text = _text
	_write.text_changed.connect(func() -> void: _text = _write.text.left(4000))
	add_child(_write)
	_years = Game.defs.starts.duplicate()
	if not int(Game.defs.start) in _years.map(func(y: Variant) -> int: return int(y)):
		_years.push_front(Game.defs.start)
	for y in _years:
		_start.add_item(Kit.t("start.%d" % int(y)))
	_start.select(maxi(0, _years.find_custom(func(y: Variant) -> bool: return int(y) == int(Game.defs.start))))
	_go = Kit.button(Kit.t("premise.draft"), func() -> void: _ask([]), true)
	add_child(Kit.row([_start, Kit.fill(), _go]))
	add_child(_result)
	var r: Dictionary = await Net.ask("scenario.actions")
	if not is_inside_tree():
		return
	if not (r.ok and r.result.drafting):
		_go.disabled = true
		_result.add_child(Kit.para(Kit.t("premise.no_model"), 15, Look.AMBER))
		_result.add_child(Kit.row([Kit.button(Kit.t("premise.choose_model"), func() -> void: Game.open_panel.emit("settings", {"tab": "models"})), Kit.fill()]))
	elif Asking.premise.running or Asking.premise.kept.has("reply"):
		_follow()
	elif not _draft.is_empty():
		_show()

func _ask(answers: Array) -> void:
	if Asking.premise.running:
		return
	if _text.strip_edges() == "":
		Game.notice.emit(Kit.t("premise.empty"), true)
		return
	var q := {"premise": _text, "lang": I18n.lang, "start": int(_years[_start.selected])}
	if not answers.is_empty():
		q.answers = answers
		q.past = _draft.past
	Asking.premise.hold("scenario.draft", q, _text)
	_follow()

func _follow() -> void:
	_go.disabled = true
	var r := await Asking.premise.show_in(_result)
	if not is_inside_tree():
		return
	_go.disabled = false
	if r.is_empty():
		return
	Asking.premise.kept = {"seen": true}
	if r.ok:
		_draft = r.result
	if r.ok:
		_show()
	else:
		Kit.clear(_result)
		_result.add_child(Kit.para(I18n.error(str(r.error)), 15, Look.RED))

func _show() -> void:
	Kit.clear(_result)
	var s: Dictionary = _draft.scenario
	_result.add_child(Kit.para(I18n.pick(s.name), 24, Look.TEXT, Look.caps_bold))
	_result.add_child(Kit.para(str(_draft.reading), 16))
	_result.add_child(ScenarioSheet.facts(s, s.steps.size(), s.get("timeline", []).size()))
	if not _draft.sound:
		_result.add_child(Kit.para(Kit.t("premise.unsound"), 15, Look.RED))
	_result.add_child(Kit.heading(Kit.t("scenario.steps")))
	_steps(s.steps)
	for m in s.get("timeline", []):
		_result.add_child(Kit.para(Draft.when(m), 15, Look.TEXT, Look.ui_bold))
		_steps(m.steps)
	if not _draft.impossible.is_empty():
		_result.add_child(Kit.heading(Kit.t("premise.impossible")))
		for x in _draft.impossible:
			var note := str(x.get("note_" + I18n.lang, ""))
			_result.add_child(Kit.para("· %s — %s" % [note if note != "" else str(x.what), I18n.error(str(x.why))], 14, Look.AMBER))
	_choices()
	var foot: Array = []
	if _draft.sound:
		foot.append(Kit.button(Kit.t("scenario.play"), func() -> void: ScenarioShare.play(s, 3), true))
	foot.append(Kit.button(Kit.t("scenario.open_editor"), func() -> void: ScenarioList.edit(s, "")))
	foot.append(Kit.button(Kit.t("scenario.keep_mine"), _keep))
	foot.append(Kit.button(Kit.t("ui.cancel"), func() -> void: closed.emit()))
	_result.add_child(Kit.flow(foot, 8))

func _steps(list: Array) -> void:
	for i in list.size():
		var x: Dictionary = list[i]
		var c := Kit.col(2)
		var why: String = I18n.pick(x.note) if x.get("note") is Dictionary else ""
		c.add_child(Kit.para("%d. %s" % [i + 1, Draft.title(x)], 15, Look.TEXT, Look.ui_medium))
		c.add_child(Kit.para(" · ".join([Draft.about(x), why].filter(func(t: String) -> bool: return t != "")), 14, Look.TEXT_DIM))
		_result.add_child(c)

func _choices() -> void:
	if _draft.choices.is_empty():
		return
	_result.add_child(Kit.heading(Kit.t("premise.choices")))
	var fields: Array = []
	for x in _draft.choices:
		_result.add_child(Kit.para(str(x.question), 15))
		var own := LineEdit.new()
		own.placeholder_text = Kit.t("premise.own_answer")
		own.max_length = 400
		var pick := OptionButton.new()
		pick.clip_text = true
		pick.fit_to_longest_item = false
		pick.add_item(Kit.t("premise.taken", {"what": x.taken}))
		for o in x.others:
			pick.add_item(str(o))
		_result.add_child(Kit.row([Kit.wide(pick), Kit.wide(own)]))
		fields.append(func() -> Dictionary:
			var said := own.text.strip_edges()
			return {"question": x.question, "answer": said if said != "" else (str(x.taken) if pick.selected <= 0 else str(x.others[pick.selected - 1]))})
	_result.add_child(Kit.row([Kit.button(Kit.t("premise.again"), func() -> void: _ask(fields.map(func(f: Callable) -> Dictionary: return f.call()))), Kit.fill()]))

func _keep() -> void:
	var r: Dictionary = await Net.ask("scenario.save", {"scenario": _draft.scenario})
	Game.notice.emit(Kit.t("scenario.saved") if r.ok else r.error, not r.ok)
	if r.ok:
		get_tree().call_group("scenario_list", "refresh", str(r.result.id))
		closed.emit()
