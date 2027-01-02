class_name Deeds
extends PanelContainer

signal turned
const WIDE := 300.0
var on := false
var _at := ""
var _serial := 0
var _panel: PanelBase
var _known: Array = []
var _found := false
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

func show_page(key: String, p: PanelBase) -> void:
	_serial += 1
	var now := _serial
	if key != _at or p != _panel:
		_known = []
		_found = false
	_at = key
	_panel = p
	if not p.turned.is_connected(_draw_list):
		p.turned.connect(_draw_list)
	_draw_list()
	if Game.mode() != "play" or key.begins_with("decisions"):
		return
	var got: Array = await Way.actions(key, p.args)
	if now != _serial or not is_inside_tree():
		return
	_found = got[0]
	_known = got[1]
	_draw_list()

func _drop() -> void:
	for c in _list.get_children():
		_list.remove_child(c)
		if not c.has_meta("kept"):
			c.queue_free()

func _put(x: Dictionary, shut: Dictionary) -> void:
	if x.has("control"):
		if x.control.get_parent():
			x.control.get_parent().remove_child(x.control)
		x.control.set_meta("kept", true)
		_list.add_child(x.control)
		return
	var aimed: bool = x.get("order") is Dictionary and not x.order.get("params", {}).is_empty()
	_list.add_child(Deed.of(x.merged({"blocked": shut[x.id]}) if not aimed and shut.get(x.get("id", "")) != null else x))

func _draw_list() -> void:
	if not is_instance_valid(_panel):
		return
	_drop()
	var aim := _panel.aimed()
	var shut := {}
	for x: Dictionary in _known:
		shut[str(x.id)] = x.get("blocked")
	var given := {}
	if not aim.is_empty():
		_list.add_child(Kit.para(Poster.capital(aim.name), 15, Look.TEXT, Look.ui_bold))
		for x: Dictionary in aim.items:
			_put(x, shut)
			given[x.get("id", "")] = true
		if _panel.picks.size() > 1:
			_list.add_child(Kit.para(Kit.t("deeds.pick"), 13, Look.TEXT_DIM))
		_list.add_child(Kit.gap(6))
	for o: Dictionary in _panel.offers:
		if o.head != "":
			_list.add_child(Kit.para(o.head, 15, Look.TEXT, Look.ui_bold))
		for x: Dictionary in o.items:
			_put(x, shut)
			given[x.get("id", "")] = true
	for x: Dictionary in Deed.sorted(_known.filter(func(k: Dictionary) -> bool: return not _panel.sole and not given.has(str(k.id)))):
		_list.add_child(Deed.of(x))
	if _found and _list.get_child_count() == 0:
		_list.add_child(Kit.para(Kit.t("deeds.read"), 15, Look.TEXT_DIM))
		for to: String in Book.decided(_at):
			_list.add_child(Kit.link(Kit.t("tab." + to.get_slice("/", 1)), func() -> void: Way.to({"page": to}), 15))
	for c in _list.get_children():
		if not c is Deed and not c.has_meta("card"):
			Cards.skip(c)
	var wanted := not _at.begins_with("decisions") and (Game.mode() == "play" or _list.get_child_count() > 0)
	if on != wanted:
		on = wanted
		turned.emit()
	_price()

func _price() -> void:
	for d in _list.get_children():
		if d is Deed and d.complete():
			d.price()
