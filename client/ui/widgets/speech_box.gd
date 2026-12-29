class_name SpeechBox
extends VBoxContainer

static var _text := ""
static var _country := -1
var _input := TextEdit.new()
var _out := VBoxContainer.new()

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	add_child(Kit.para(Kit.t("speech.about"), 17, Look.TEXT, Look.ui_medium) if Look.look == "d" else Kit.dim(Kit.t("speech.about"), 15))
	_input.custom_minimum_size.y = 170
	_input.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_input.placeholder_text = Kit.t("speech.placeholder")
	if _country != Game.me():
		_text = ""
	_country = Game.me()
	_input.text = _text
	_input.text_changed.connect(func() -> void: _text = _input.text)
	add_child(_input)
	add_child(Kit.row([Cards.skip(Kit.button(Kit.t("speech.read"), _read, true)), Panels.act("politics.address", {}, Kit.t("speech.short"))]))
	_out.add_theme_constant_override("separation", 8)
	add_child(_out)

func _read() -> void:
	var s := _input.text.strip_edges()
	if s == "":
		return
	Kit.clear(_out)
	_out.add_child(Kit.dim(Kit.t("speech.reading"), 15))
	var r: Dictionary = await Net.ask("speech.read", {"text": s})
	if not is_inside_tree():
		return
	Kit.clear(_out)
	if not r.ok:
		_out.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	_show(r.result)

func _show(r: Dictionary) -> void:
	if Look.look == "d":
		CounselPage.speech(_out, r)
	else:
		_told(r)
	var given := {"econ": 0.0, "social": 0.0, "auth": 0.0, "foreign": 0.0}
	given.merge(r.params, true)
	var form := ActionForm.create("politics.address", given)
	form.done.connect(func(_o: Dictionary) -> void:
		_text = ""
		_input.text = ""
		Kit.clear(_out)
		_out.add_child(Kit.para(Kit.t("speech.given"), 16)))
	form.cancelled.connect(func() -> void: Kit.clear(_out))
	_out.add_child(form)

func _told(r: Dictionary) -> void:
	if str(r.by) == "rules":
		_out.add_child(Cards.skip(Kit.dim(Kit.t("speech.rules") if r.note == null else Kit.t("speech.failed", {"why": I18n.error(str(r.note))}), 14)))
	_out.add_child(Kit.heading(Kit.t("speech.promises")))
	if r.promises.is_empty():
		_out.add_child(Kit.dim(Kit.t("speech.no_promises"), 15))
	for p in r.promises:
		_out.add_child(_line(str(p.quote), " ".join(p.described)))
	for p in r.refused:
		_out.add_child(_line(str(p.summary), I18n.error(str(p.why)), Look.AMBER))
	if not r.positions.is_empty():
		_out.add_child(Kit.heading(Kit.t("speech.positions")))
		for p in r.positions:
			_out.add_child(_line(str(p.quote), str(p.name)))
	_out.add_child(Kit.dim(Kit.t("speech.follows"), 14))

func _line(quote: String, meaning: String, color := Look.TEXT) -> Control:
	var c := Kit.col(2)
	c.add_child(Kit.para("„%s”" % quote if I18n.lang == "pl" else "“%s”" % quote, 15, Look.TEXT_DIM, Look.serif_italic))
	c.add_child(Kit.para(meaning, 15, color))
	return Cards.skip(Kit.card(c))
