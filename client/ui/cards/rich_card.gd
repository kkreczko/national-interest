class_name RichCard
extends Control

var hot := ""
var words: Array = []
var _size := 16
var _color := Look.TEXT
var _font: Font = null
var _link_color := Look.BLUE
var _hot_at := -1
var _laid := -1.0
static var _link: RegEx

static func create(s: String, size := 16, color := Look.TEXT, font: Font = null, link := Look.BLUE) -> RichCard:
	var r := RichCard.new()
	r._size = size
	r._color = color
	r._font = font
	r._link_color = link
	r.mouse_filter = Control.MOUSE_FILTER_PASS
	r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r._split(s)
	return r

static func _links() -> RegEx:
	if _link == null:
		_link = RegEx.create_from_string("\\[\\[([^|\\]]+)\\|([^\\]]+)\\]\\]")
	return _link

static func plain(s: String) -> String:
	return _links().sub(s, "$2", true)

static func topics(s: String) -> Array:
	return _links().search_all(s).map(func(m: RegExMatch) -> String: return m.get_string(1))

func spot(topic: String) -> Vector2:
	for w in words:
		if w.topic == topic or topic == "" and w.topic != "":
			return global_position + w.rect.get_center()
	return Vector2.ZERO

func _split(s: String) -> void:
	var at := 0
	var id := 0
	for m in _links().search_all(s):
		_add(s.substr(at, m.get_start() - at), "", -1)
		_add(m.get_string(2), m.get_string(1), id)
		id += 1
		at = m.get_end()
	_add(s.substr(at), "", -1)

func _add(s: String, topic: String, id: int) -> void:
	var glued := not words.is_empty()
	for line in s.split("\n"):
		if not glued and not words.is_empty():
			words.append({"text": "\n", "topic": "", "id": -1, "space": false, "rect": Rect2()})
		for i in line.split(" ").size():
			var w: String = line.split(" ")[i]
			if i > 0 and not words.is_empty():
				words[-1].space = true
			if w != "":
				words.append({"text": w, "topic": topic, "id": id, "space": false, "rect": Rect2()})
		glued = false

func _layout() -> void:
	var font: Font = _font if _font != null else Look.ui
	var high := font.get_height(_size)
	var gap := font.get_string_size(" ", HORIZONTAL_ALIGNMENT_LEFT, -1, _size).x
	var x := 0.0
	var y := 0.0
	var i := 0
	while i < words.size():
		if words[i].text == "\n":
			x = 0.0
			y += high + 2.0
			i += 1
			continue
		var last := i
		var wide := 0.0
		while true:
			words[last].wide = font.get_string_size(words[last].text, HORIZONTAL_ALIGNMENT_LEFT, -1, _size).x
			wide += words[last].wide
			if words[last].space or last + 1 >= words.size() or words[last + 1].text == "\n":
				break
			last += 1
		if x > 0.0 and x + wide > size.x:
			x = 0.0
			y += high
		for k in range(i, last + 1):
			words[k].rect = Rect2(x, y, words[k].wide, high)
			x += words[k].wide
		x += gap if words[last].space else 0.0
		i = last + 1
	_laid = size.x
	custom_minimum_size.y = ceilf(y + high)

func _notification(what: int) -> void:
	if what == NOTIFICATION_RESIZED and not is_equal_approx(size.x, _laid) and size.x > 1.0:
		_layout()
		queue_redraw()
	elif what == NOTIFICATION_MOUSE_EXIT:
		_touch(-1)

func _touch(i: int) -> void:
	var id: int = words[i].id if i >= 0 else -1
	if id == _hot_at:
		return
	_hot_at = id
	hot = words[i].topic if id >= 0 else ""
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if id >= 0 else Control.CURSOR_ARROW
	queue_redraw()

func look(at: Vector2) -> void:
	for i in words.size():
		var w: Dictionary = words[i]
		var r: Rect2 = w.rect
		if w.id >= 0 and i + 1 < words.size() and words[i + 1].id == w.id and words[i + 1].rect.position.y == r.position.y:
			r.end.x = words[i + 1].rect.position.x
		if w.id >= 0 and r.has_point(at):
			_touch(i)
			return
	_touch(-1)

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		look(e.position)
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and hot != "":
		if _in_card():
			Cards.jump(hot, self)
		elif hot.get_slice(":", 0) in ["person", "firm", "party", "media", "gang", "country", "region"]:
			Game.open_panel.emit("entity", {"id": hot})
		accept_event()

func _in_card() -> bool:
	var n: Node = get_parent()
	while n:
		if n is CardView:
			return true
		n = n.get_parent()
	return false

func _draw() -> void:
	var font: Font = _font if _font != null else Look.ui
	var up := font.get_ascent(_size)
	for i in words.size():
		var w: Dictionary = words[i]
		if w.text == "\n":
			continue
		var on: bool = w.id >= 0 and w.id == _hot_at
		var c: Color = _color if w.id < 0 else (Look.RED if on else _link_color)
		draw_string(font, w.rect.position + Vector2(0, up), w.text, HORIZONTAL_ALIGNMENT_LEFT, -1, _size, c)
		if on:
			var to: float = w.rect.end.x
			if i + 1 < words.size() and words[i + 1].id == w.id and words[i + 1].rect.position.y == w.rect.position.y:
				to = words[i + 1].rect.position.x
			var y: float = w.rect.position.y + up + 2.0
			draw_line(Vector2(w.rect.position.x, y), Vector2(to, y), c, 1.0)
