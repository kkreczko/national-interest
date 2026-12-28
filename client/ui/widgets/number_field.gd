class_name NumberField
extends SpinBox

static var _point := RegEx.create_from_string("(?<=[0-9])[.](?=[0-9])")
static var _comma := RegEx.create_from_string("(?<=[0-9]),(?=[0-9])")

func _init() -> void:
	var line := get_line_edit()
	line.expand_to_text_length = true
	for c: Dictionary in line.text_submitted.get_connections():
		var read: Callable = c.callable
		line.text_submitted.disconnect(read)
		line.text_submitted.connect(func(s: String) -> void: read.call(_plain(s)))
	for s: Signal in [line.focus_exited, line.editing_toggled]:
		var own: Array = s.get_connections().map(func(c: Dictionary) -> Callable: return c.callable)
		for f: Callable in own:
			s.disconnect(f)
		s.connect(_undress if s == line.focus_exited else func(_on: bool) -> void: _undress())
		for f: Callable in own:
			s.connect(f)
	for s: Signal in [line.focus_entered, line.focus_exited]:
		s.connect(_dress, CONNECT_DEFERRED)
	line.editing_toggled.connect(func(_on: bool) -> void: _dress.call_deferred())
	line.text_submitted.connect(func(_s: String) -> void: _dress.call_deferred())
	value_changed.connect(func(_v: float) -> void: _dress.call_deferred())
	draw.connect(_dress)

func _plain(s: String) -> String:
	return _comma.sub(s, ".", true) if I18n.lang == "pl" else s

func _undress() -> void:
	_put(_plain(get_line_edit().text))

func _dress() -> void:
	if I18n.lang == "pl":
		_put(_point.sub(get_line_edit().text, ",", true))

func _put(s: String) -> void:
	var line := get_line_edit()
	if line.text != s:
		var at := line.caret_column
		line.text = s
		line.caret_column = at
