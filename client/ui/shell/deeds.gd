class_name Deeds
extends PanelContainer

signal turned
const WIDE := 300.0
var on := false
var _at := ""
var _serial := 0
var _list := Kit.col(6)

func _ready() -> void:
	var s := Look.box(Look.PAPER, Color.TRANSPARENT, 0, 0)
	s.content_margin_left = 16
	s.content_margin_right = 2
	s.content_margin_top = 20
	s.content_margin_bottom = 14
	add_theme_stylebox_override("panel", s)
	var c := Kit.col(10)
	var head := Kit.text(Kit.t("deeds.title"), 18, Look.TEXT, Look.ui_bold)
	c.add_child(_in(Kit.rule()))
	c.add_child(_in(head))
	c.add_child(Kit.scroll(_list))
	c.add_child(_in(Cards.skip(Kit.link(Kit.t("deeds.all"), func() -> void: Game.open_panel.emit("decisions", {}), 15))))
	add_child(c)

static func _in(c: Control) -> Control:
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_right", 14)
	pad.add_child(c)
	return pad

func show_page(key: String, args := {}) -> void:
	_serial += 1
	var now := _serial
	if key != _at:
		Kit.clear(_list)
	_at = key
	var got := [false, []] if Game.mode() != "play" or key.begins_with("decisions") else await Way.actions(key, args)
	if now != _serial or not is_inside_tree():
		return
	Kit.clear(_list)
	for x: Dictionary in Deed.sorted(got[1]):
		_list.add_child(Deed.of(x))
	if got[0] and got[1].is_empty():
		_list.add_child(Cards.skip(Kit.para(Kit.t("deeds.read"), 15, Look.TEXT_DIM)))
		for to: String in Book.decided(key):
			_list.add_child(Cards.skip(Kit.link(Kit.t("tab." + to.get_slice("/", 1)), func() -> void: Way.to({"page": to}), 15)))
	if on != got[0]:
		on = got[0]
		turned.emit()
