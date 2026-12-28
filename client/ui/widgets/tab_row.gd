class_name TabRow
extends Container

const GAP := {"a": 16.0, "b": 2.0, "c": 0.0, "d": 6.0}
const TALL := {"a": 34.0, "b": 36.0, "c": 38.0, "d": 38.0}
var _tabs: Array[Button] = []
var _names: Array = []
var _more := MenuButton.new()
var _pick: Callable
var _tone := Look.TAB
var _words := Look.OVER
var _away: Array[int] = []

static func create(names: Array, now: String, pick: Callable, room: String) -> TabRow:
	var r := TabRow.new()
	r._pick = pick
	r._names = names
	if Look.look == "c":
		r._tone = Look.domain(room)[0]
		r._words = Look.domain(room)[1]
	var group := ButtonGroup.new()
	for t: String in names:
		var b := Button.new()
		b.text = Kit.t("tab." + t)
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = t == now
		b.pressed.connect(func() -> void: r._choose(t))
		r._dress(b)
		r._tabs.append(b)
		r.add_child(b)
	r._more.flat = false
	r._dress(r._more)
	r._more.get_popup().id_pressed.connect(func(i: int) -> void:
		r._tabs[i].button_pressed = true
		r._choose(r._names[i]))
	Cards.skip(r._more)
	r.add_child(r._more)
	r.custom_minimum_size.y = TALL[Look.look]
	r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return r

func _choose(t: String) -> void:
	queue_sort()
	queue_redraw()
	_pick.call(t)

func _dress(b: Button) -> void:
	var c := Look.look == "c"
	var dark := Look.look == "b"
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_override("font", Look.condensed_bold if dark else Look.ui_medium if c or Look.look == "d" else Look.ui)
	b.add_theme_font_size_override("font_size", Look.scale("tab", 18))
	var side := 0.0 if Look.look == "a" else 10.0
	for st in ["normal", "hover", "pressed", "hover_pressed"]:
		var on: bool = st.ends_with("pressed")
		var s := Look.box(Color.TRANSPARENT, Color.TRANSPARENT, 0, 0)
		s.content_margin_left = side
		s.content_margin_right = side
		if on and c:
			s.bg_color = _tone
		elif on and dark:
			s.bg_color = Look.NIGHT_RULE
		elif on:
			s.border_color = Look.TEXT if Look.look == "d" else Look.TAB
			s.border_width_bottom = 4
		elif st == "hover" and Look.look != "a":
			s.bg_color = Look.CARD
		b.add_theme_stylebox_override(st, s)
	for k in ["font_color", "font_focus_color"]:
		b.add_theme_color_override(k, Look.TEXT if c else Look.TEXT_DIM)
	b.add_theme_color_override("font_hover_color", Look.HOT if not c else Look.TEXT)
	for k in ["font_pressed_color", "font_hover_pressed_color"]:
		b.add_theme_color_override(k, _words if c else Look.TEXT)

func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN:
		_place()

func _get_minimum_size() -> Vector2:
	return Vector2(60, TALL[Look.look])

func _place() -> void:
	if _tabs.is_empty():
		return
	var gap: float = GAP[Look.look]
	var wide := _tabs.map(func(b: Button) -> float: return ceilf(b.get_combined_minimum_size().x))
	var now := _tabs.find_custom(func(b: Button) -> bool: return b.button_pressed)
	var shown: Array = range(_tabs.size())
	var need := func() -> float: return shown.reduce(func(sum: float, i: int) -> float: return sum + wide[i] + gap, -gap)
	var spare := 0.0
	while shown.size() > 1 and need.call() + spare > size.x:
		spare = 52.0
		shown.remove_at(shown.size() - 1 if shown[-1] != now else shown.size() - 2)
	var away: Array[int] = []
	for i in _tabs.size():
		if not shown.has(i):
			away.append(i)
	if away != _away:
		_away = away
		_more.text = "+%d" % away.size()
		var list := _more.get_popup()
		list.clear()
		for i in away:
			list.add_item(_tabs[i].text, i)
	var x := 0.0
	for i in _tabs.size():
		_tabs[i].visible = shown.has(i)
		if shown.has(i):
			fit_child_in_rect(_tabs[i], Rect2(x, 0, wide[i], size.y))
			x += wide[i] + gap
	_more.visible = not away.is_empty()
	if _more.visible:
		fit_child_in_rect(_more, Rect2(size.x - 46.0, 0, 46, size.y))

func _draw() -> void:
	if Look.look == "a":
		draw_rect(Rect2(0, size.y - 1.0, size.x, 1), Look.RULE)
