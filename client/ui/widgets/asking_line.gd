class_name AskingLine
extends HBoxContainer

var ask: Asking
var _words := Kit.dim("", 15)

static func of(a: Asking) -> AskingLine:
	var l := AskingLine.new()
	l.ask = a
	return l

func _ready() -> void:
	add_theme_constant_override("separation", 12)
	_words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	add_child(_words)
	if ask.of in Asking.HEARD:
		add_child(Cards.skip(Kit.button(Kit.t("asking.stop"), ask.stop)))

func _process(_dt: float) -> void:
	_words.text = ask.line()
