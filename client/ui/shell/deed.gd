class_name Deed
extends Button

const PAD := 12.0
var _pad := MarginContainer.new()

static func of(x: Dictionary) -> Deed:
	var d := Deed.new()
	var blocked: bool = x.get("blocked") != null and str(x.blocked) != ""
	d.disabled = blocked
	d.focus_mode = Control.FOCUS_NONE
	d.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if not blocked:
		d.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	for st: Array in [["normal", Look.CARD], ["hover", Look.NIGHT_RULE], ["pressed", Look.NIGHT_RULE], ["disabled", Look.SHEET]]:
		var box := Look.box(st[1], Look.NIGHT_RULE if blocked else Color.TRANSPARENT, 0, 0)
		box.set_border_width_all(2 if blocked else 0)
		d.add_theme_stylebox_override(st[0], box)
	d.pressed.connect(func() -> void: Way.go(x))
	var words := Kit.col(2)
	words.add_child(Kit.para(Poster.capital(RichCard.plain(str(x.title))), 15, Look.TEXT_DIM if blocked else Look.TEXT, Look.ui_bold))
	var text := RichCard.plain(str(x.get("text", "")))
	if text != "":
		var said := Kit.para(text, 13, Look.TEXT_DIM)
		said.max_lines_visible = 3
		said.text_overrun_behavior = TextServer.OVERRUN_TRIM_WORD_ELLIPSIS
		words.add_child(said)
	if blocked:
		words.add_child(Kit.row([Poster.top(Sign.of("minus", 13, Look.TEXT)), Kit.para(I18n.error(str(x.blocked)), 13, Look.TEXT)], 7))
	for side: String in ["margin_left", "margin_right"]:
		d._pad.add_theme_constant_override(side, int(PAD))
	for side: String in ["margin_top", "margin_bottom"]:
		d._pad.add_theme_constant_override(side, 9)
	d._pad.add_child(Kit.row([Kit.wide(words)] if blocked else [Kit.wide(words), Sign.of("onward", 12, Look.TEXT_DIM)], 8))
	d._pad.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	for c: Control in d._pad.find_children("*", "Control", true, false) + [d._pad]:
		c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	d.add_child(d._pad)
	d._pad.minimum_size_changed.connect(d._fit)
	d._pad.resized.connect(d._fit)
	d._fit()
	if x.get("order") is Dictionary:
		Cards.attach(d, "action." + str(x.order.get("action", x.id)), "", x.order.get("params", {}))
	else:
		Cards.skip(d)
	return d

func _fit() -> void:
	custom_minimum_size.y = _pad.get_combined_minimum_size().y

static func sorted(list: Array) -> Array:
	return list.filter(func(x: Dictionary) -> bool: return x.get("blocked") == null) + list.filter(func(x: Dictionary) -> bool: return x.get("blocked") != null)
