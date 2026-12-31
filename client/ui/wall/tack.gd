class_name Tack
extends Button

const TALL := 28.0
var page: Callable
var _spec := {}
var _spot := Vector2.INF
var _by: Control
var _whole := false

func _init(from: Callable) -> void:
	page = from
	focus_mode = Control.FOCUS_NONE
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	visible = false
	text = Kit.t("wall.pin")
	tooltip_text = Kit.t("wall.pin.about")
	add_theme_font_override("font", Look.ui_medium)
	add_theme_font_size_override("font_size", 13)
	for st: Array in [["normal", Look.TEXT], ["hover", Color("fdf8ee")], ["pressed", Color("fdf8ee")]]:
		var box := Look.box(st[1], Color.TRANSPARENT, 0, 0)
		box.content_margin_left = 30
		box.content_margin_right = 10
		add_theme_stylebox_override(st[0], box)
	for k in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
		add_theme_color_override(k, Look.OVER)
	var s := Sign.of("wall", 16.0, Look.OVER)
	s.position = Vector2(8, 6)
	add_child(s)
	pressed.connect(func() -> void:
		visible = false
		if not _spec.is_empty():
			Game.pinned.emit(_spec))

func _process(_dt: float) -> void:
	var p: Page = page.call()
	var n := get_viewport().gui_get_hovered_control()
	if n == self:
		return
	if p == null or n == null or not p.panel.whole or not p.is_ancestor_of(n):
		visible = false
		_spot = Vector2.INF
		return
	var at := get_global_mouse_position()
	if at != _spot:
		_spot = at
		_aim(p, n, at)
	if visible:
		_place(p)

func _aim(p: Page, n: Control, at: Vector2) -> void:
	if not Excerpt.allowed(p.panel):
		visible = false
		return
	var x: Node = n
	while x != p and x != p.panel.body:
		if x.has_meta("pin"):
			_show(x, false, func() -> Dictionary: return x.get_meta("pin"))
			return
		x = x.get_parent()
	var all := Excerpt.sections(p.panel)
	for i in all.size():
		var s: Dictionary = all[i]
		if s.items.is_empty():
			continue
		var first: Control = s.head if s.head else s.items[0]
		if at.y < first.global_position.y or at.y > s.items.back().get_global_rect().end.y or at.x > p.panel.body.get_global_rect().end.x:
			continue
		var k := 0
		var chart := Excerpt.nth(s, k)
		while chart != null and not chart.get_global_rect().has_point(at):
			k += 1
			chart = Excerpt.nth(s, k)
		if chart:
			_show(chart, false, func() -> Dictionary: return Excerpt.spec(p.panel, i, k, str(chart.get_meta("called", s.name))))
		else:
			_show(first, true, func() -> Dictionary: return Excerpt.spec(p.panel, i))
		return
	visible = false

func _show(by: Control, whole: bool, what: Callable) -> void:
	visible = true
	if by != _by or _spec.is_empty():
		_by = by
		_whole = whole
		_spec = what.call()

func _place(p: Page) -> void:
	if not is_instance_valid(_by) or not _by.is_visible_in_tree():
		visible = false
		return
	size = Vector2(0, TALL)
	var r := _by.get_global_rect()
	var room := p.get_global_rect()
	var top := r.position.y if _whole else r.position.y - TALL + 2.0
	global_position = Vector2(minf(r.end.x, room.end.x - 28.0) - size.x, clampf(top, room.position.y + 6.0, room.end.y - TALL - 6.0)).round()
