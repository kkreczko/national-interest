class_name Pick
extends MarginContainer

const LEFT := 14
const RIGHT := 26
var key := ""
var _panel: PanelBase
var _over := false

static func of(p: PanelBase, row: Control, key_of: String) -> Pick:
	var x := Pick.new()
	x.key = key_of
	x._panel = p
	p.marked.connect(x.queue_redraw)
	x.mouse_filter = Control.MOUSE_FILTER_PASS
	x.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	x.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side: Array in [["margin_left", LEFT], ["margin_right", RIGHT], ["margin_top", 7], ["margin_bottom", 7]]:
		x.add_theme_constant_override(side[0], side[1])
	x.add_child(row)
	return x

func slim() -> Pick:
	for side: String in ["margin_top", "margin_bottom"]:
		add_theme_constant_override(side, 0)
	return self

func _draw() -> void:
	var on := _panel.chosen == key
	if on or _over:
		draw_rect(Rect2(Vector2.ZERO, size), Look.CARD)
	draw_rect(Rect2(0, 0, 4, size.y), Look.TEXT if on else Look.NIGHT_RULE)
	Sign.put(self, "onward", Vector2(size.x - 18.0, size.y * 0.5 - 6.0), 12.0, Look.TEXT if on or _over else Look.RULE)

func _under(c: Node) -> bool:
	while c != null and c != self:
		if c is BaseButton or c is Range or c is LineEdit or c is TextEdit or c is Pick:
			return false
		c = c.get_parent()
	return c == self

func _input(e: InputEvent) -> void:
	if not is_visible_in_tree():
		return
	if e is InputEventMouseMotion:
		var now := get_global_rect().has_point(e.position) and _under(get_viewport().gui_get_hovered_control())
		if now != _over:
			_over = now
			queue_redraw()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and get_global_rect().has_point(e.position) and _under(get_viewport().gui_get_hovered_control()):
		Sound.play("ui.press")
		_panel.choose(key)
