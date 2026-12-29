class_name Contents
extends PanelContainer

signal chosen(panel: String, tab: String)
const WIDE := 252.0
const LINE := 30.0
const TALL := 42.0
var domain := {}
var _at := ""
var _area := ""
var _list := VBoxContainer.new()
var _tabs := {}
var _data := {}
var _serial := 0

class Line extends Button:
	var words := ""
	var under := ""
	var value := ""
	var way := 0
	var good := 0
	var ink := Look.TEXT
	var on := false
	var heading := false
	var opens := false

	func _init() -> void:
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		focus_mode = Control.FOCUS_NONE
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for st in ["normal", "hover", "pressed"]:
			add_theme_stylebox_override(st, Look.empty())

	func _draw() -> void:
		if on:
			draw_rect(Rect2(Vector2.ZERO, size), Look.CARD)
			draw_rect(Rect2(0, 0, 6, size.y), ink)
		elif is_hovered():
			draw_rect(Rect2(Vector2.ZERO, size), Look.CARD)
		var base := roundf(size.y * 0.5 + 5.5)
		var end := size.x - 34.0
		var wide := Look.ui_bold.get_string_size(value, HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x if value != "" else 0.0
		draw_string(Look.ui_bold, Vector2(end - wide, base + 1.0), value, HORIZONTAL_ALIGNMENT_LEFT, -1, 18, Look.TEXT)
		var top := base - 8.0 if under != "" else base
		var face: Font = Look.ui_bold if on or heading else Look.ui_medium
		var px := 18 if heading else 15
		while px > 13 and face.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x > end - wide - 26.0:
			px -= 1
		Drawn.put(self, face, Vector2(20, top), words, HORIZONTAL_ALIGNMENT_LEFT, end - wide - 26.0, px, Look.TEXT)
		if under != "":
			Drawn.put(self, Look.ui, Vector2(20, top + 16.0), under, HORIZONTAL_ALIGNMENT_LEFT, end - wide - 26.0, 13, Look.TEXT_DIM)
		if opens:
			Sign.put(self, "onward", Vector2(end - 11.0, size.y * 0.5 - 6.0), 12.0, Look.TEXT_DIM if on or is_hovered() else Look.RULE)
		if way != 0:
			Sign.put(self, "up" if way > 0 else "down", Vector2(size.x - 27.0, base - 10.0), 11.0, Look.TEXT_DIM if good == 0 else Look.GREEN if way == good else Look.fill(Look.RED))

func _ready() -> void:
	var s := Look.box(Look.SHEET, Color.TRANSPARENT, 0, 0)
	s.content_margin_top = 10
	add_theme_stylebox_override("panel", s)
	_list.add_theme_constant_override("separation", 0)
	add_child(_list)
	resized.connect(_draw_lines)

func show_domain(d: Dictionary, area: String, panel: String, tab: String) -> void:
	var fresh: bool = domain.get("id", "") != d.id
	domain = d
	_area = area
	_at = "%s/%s" % [panel, tab]
	if fresh:
		_tabs = {}
		for a: Dictionary in d.areas:
			var open := Book.open_tabs(a.of)
			_tabs[a.id] = a.tabs.filter(func(t: String) -> bool: return t in open)
	_draw_lines()

static func collect(keys: Array) -> Dictionary:
	var out := {}
	for k: String in keys:
		var r: Dictionary = await Net.ask(Book.SOURCES[k], {"country": Game.me()})
		out[k] = r.result if r.ok else null
	return out

func _head(key: String) -> Array:
	return Book.headline(key, _data.get(Book.HEADLINES.get(key, "")))

func _wanted(d: Dictionary) -> Array:
	var out := []
	for a: Dictionary in d.get("areas", []):
		for t: String in a.tabs:
			var k: String = Book.HEADLINES.get("%s/%s" % [a.of, t], "")
			if k != "" and k not in out:
				out.append(k)
	return out

func refresh() -> void:
	_serial += 1
	var now := _serial
	var first := _wanted(domain)
	for keys: Array in [first, Book.SOURCES.keys().filter(func(k: String) -> bool: return k not in first)]:
		var got: Dictionary = await collect(keys)
		if now != _serial or not is_inside_tree():
			return
		_data.merge(got, true)
		_take()

func _take() -> void:
	for key: String in Book.HEADLINES:
		var h := _head(key)
		if h.size() > 1:
			Trend.note(key, h[1])
	_draw_lines()

func _draw_lines() -> void:
	if domain.is_empty():
		return
	Kit.clear(_list)
	var need := 0.0
	for a: Dictionary in domain.areas:
		need += 52.0
		for t: String in _tabs[a.id]:
			need += TALL if I18n.has("shell.head.%s/%s" % [a.of, t]) and not _head("%s/%s" % [a.of, t]).is_empty() else LINE
	var whole := need < size.y - 12.0
	for i in domain.areas.size():
		var a: Dictionary = domain.areas[i]
		if i > 0:
			_list.add_child(Kit.gap(9))
		var rule := ColorRect.new()
		rule.color = Look.TEXT
		rule.custom_minimum_size.y = 3
		var pad := MarginContainer.new()
		pad.add_theme_constant_override("margin_left", 20)
		pad.add_theme_constant_override("margin_right", 20)
		pad.add_child(rule)
		_list.add_child(pad)
		var folded: bool = not whole and a.id != _area
		var top := _line(Kit.t("shell.area." + a.id), 38.0)
		top.heading = true
		if folded or a.tabs.is_empty():
			top.opens = true
			top.pressed.connect(func() -> void: chosen.emit(a.of, "" if a.tabs.is_empty() else _tabs[a.id][0]))
		else:
			top.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_list.add_child(top)
		if folded:
			continue
		for t: String in _tabs[a.id]:
			var key := "%s/%s" % [a.of, t]
			var l := _line(Kit.t("tab." + t), LINE)
			l.on = key == _at
			var h := _head(key)
			if not h.is_empty():
				l.value = h[0]
				if I18n.has("shell.head." + key):
					l.under = Kit.t("shell.head." + key)
					l.custom_minimum_size.y = TALL
				l.good = h[2]
				l.way = Trend.way(key, h[4] if h.size() > 4 else 0.0005)
				Cards.attach(l, h[3])
			l.opens = l.value == ""
			l.pressed.connect(func() -> void: chosen.emit(a.of, t))
			_list.add_child(l)

func _line(words: String, tall: float) -> Line:
	var l := Line.new()
	l.words = words
	l.ink = Book.ink(domain.id)
	l.custom_minimum_size.y = tall
	return l
