class_name SpeechBox
extends VBoxContainer

static var _text := ""
static var _country := -1
var panel: PanelBase
var _input := TextEdit.new()
var _out := VBoxContainer.new()

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	add_child(Kit.para(Kit.t("speech.about"), 17, Look.TEXT, Look.ui_medium))
	_input.custom_minimum_size.y = 170
	_input.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_input.placeholder_text = Kit.t("speech.placeholder")
	if _country != Game.me():
		_text = ""
	_country = Game.me()
	_input.text = _text
	_input.text_changed.connect(func() -> void: _text = _input.text)
	add_child(_input)
	panel.offer([{"id": "", "title": Kit.t("speech.read"), "text": Kit.t("shell.speech.reads"), "main": true, "run": _read}, Panels.act("politics.address", {}, Kit.t("speech.short"))])
	_out.add_theme_constant_override("separation", 8)
	add_child(_out)
	_follow()

func _read() -> void:
	var s := _input.text.strip_edges()
	if s == "" or Asking.speech.running:
		return
	Asking.speech.hold("speech.read", {"text": s}, s)
	_follow()

func _follow() -> void:
	var r := await Asking.speech.show_in(_out)
	if r.is_empty():
		return
	if not r.ok:
		_out.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	_show(r.result)

func _show(r: Dictionary) -> void:
	CounselPage.speech(_out, r)
	var given := {"econ": 0.0, "social": 0.0, "auth": 0.0, "foreign": 0.0}
	given.merge(r.params, true)
	panel.withdraw(Kit.t("shell.speech.this"))
	panel.offer([{"id": "speech", "title": Kit.t("shell.speech.give"), "text": "", "main": true, "order": {"action": "politics.address", "params": given}}], Kit.t("shell.speech.this"), true)
