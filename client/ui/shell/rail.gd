class_name Rail
extends VBoxContainer

signal chosen(id: String)
const WIDE := 92.0
const CELL := 142.0
var _cells := {}

class Cell extends Button:
	var id := ""
	var mark := ""
	var on := false

	func _init() -> void:
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		focus_mode = Control.FOCUS_NONE
		for st in ["normal", "hover", "pressed"]:
			add_theme_stylebox_override(st, Look.empty())

	func _draw() -> void:
		var ink := Book.ink(id)
		draw_rect(Rect2(Vector2.ZERO, size), ink if on else Look.CARD if is_hovered() else Look.PAPER)
		var words := Kit.t("shell.domain." + id)
		var lines := [words] if Look.ui_medium.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x <= size.x - 4.0 or not words.contains(" ") else [words.left(words.rfind(" ")), words.substr(words.rfind(" ") + 1)]
		var more := (lines.size() - 1) * 14.0
		var tall := minf(54.0, size.y - 46.0 - more)
		var top := (size.y - tall - 24.0 - more) * 0.5
		Sign.put(self, mark, Vector2((size.x - Sign.wide(mark, tall)) * 0.5, top), tall, Look.OVER if on else ink)
		for i in lines.size():
			Drawn.put(self, Look.ui_medium, Vector2(0, top + tall + 20.0 + i * 14.0), lines[i], HORIZONTAL_ALIGNMENT_CENTER, size.x, 13, Look.OVER if on else Look.TEXT)

func _ready() -> void:
	add_theme_constant_override("separation", 0)
	mouse_filter = Control.MOUSE_FILTER_STOP
	for d: Dictionary in Book.DOMAINS:
		var c := Cell.new()
		c.id = d.id
		c.mark = d.sign
		c.pressed.connect(func() -> void: chosen.emit(c.id))
		_cells[c.id] = c
		add_child(c)
	var gap := Control.new()
	gap.size_flags_vertical = Control.SIZE_EXPAND_FILL
	gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(gap)
	var w := Cell.new()
	w.id = "wall"
	w.mark = "wall"
	w.pressed.connect(func() -> void: chosen.emit(w.id))
	_cells[w.id] = w
	add_child(w)
	resized.connect(_fit)
	_fit()

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.PAPER)

func _fit() -> void:
	for c: Cell in _cells.values():
		c.custom_minimum_size = Vector2(WIDE, clampf(floorf(size.y / _cells.size()), 60.0, CELL))

func mark(id: String, also := "") -> void:
	for k: String in _cells:
		_cells[k].on = k == id or k == also
		_cells[k].queue_redraw()

func cell(id: String) -> Button:
	return _cells[id]
