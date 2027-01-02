class_name Ledger
extends VBoxContainer

const ROW := 24.0
const SHOWN := 30
const GAP := 10
var _head := HBoxContainer.new()
var _list := VBoxContainer.new()
var _rows: Array = []
var _columns: Array = []
var _by := 0
var _down := true
var _all := false
var _picked := false

static func of(columns: Array, rows: Array, by := 0, down := true) -> Ledger:
	var l := Ledger.new()
	l._columns = columns
	l._rows = rows
	l._by = by
	l._down = down
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.add_theme_constant_override("separation", 4)
	l._head.add_theme_constant_override("separation", GAP)
	l._list.add_theme_constant_override("separation", 0)
	l._picked = rows.any(func(r: Dictionary) -> bool: return r.has("wrap"))
	l.add_child(l._pad(l._head))
	l.add_child(Kit.line())
	l.add_child(l._list)
	for r: Dictionary in rows:
		if r.has("wrap") and r.cells is Array:
			r.line = l._line(r)
	l._lay()
	return l

func _pad(c: Control) -> Control:
	if not _picked:
		return c
	var m := MarginContainer.new()
	m.add_theme_constant_override("margin_left", Pick.LEFT)
	m.add_theme_constant_override("margin_right", Pick.RIGHT)
	m.add_child(c)
	return m

func _ready() -> void:
	_even()
	_heads()

func _fit(c: Control, i: int) -> Control:
	var wide := float(_columns[i].get("wide", 0.0))
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	c.custom_minimum_size.x = wide if wide > 0.0 else 90.0
	c.size_flags_horizontal = Control.SIZE_FILL if wide > 0.0 else Control.SIZE_EXPAND_FILL
	return c

func _even() -> void:
	var shown := _rows.filter(func(r: Dictionary) -> bool: return r.has("line") and r.line.get_parent() != null)
	for i in _columns.size():
		if float(_columns[i].get("wide", 0.0)) <= 0.0:
			continue
		for r: Dictionary in shown:
			_columns[i].wide = maxf(_columns[i].wide, r.cells[i].get_combined_minimum_size().x)
		for r: Dictionary in shown:
			_fit(r.cells[i], i)

func _line(r: Dictionary) -> Control:
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", GAP)
	h.custom_minimum_size.y = ROW + 6.0
	for i in r.cells.size():
		h.add_child(_fit(r.cells[i], i))
	if r.has("wrap"):
		var x: Control = r.wrap.call(h)
		return x.slim() if x is Pick else _pad(h)
	if not r.get("mine", false):
		return _pad(h)
	var p := PanelContainer.new()
	var box := Look.box(Look.CARD, Book.ink("state"), 0, 0)
	box.set_border_width_all(0)
	p.add_theme_stylebox_override("panel", box)
	p.add_child(h)
	return p

func _heads() -> void:
	Kit.clear(_head)
	for i in _columns.size():
		var x: Dictionary = _columns[i]
		var on := i == _by
		var l := Kit.para(Poster.capital(str(x.name)) + (" ▾" if on and _down else " ▴" if on else ""), 13, Look.TEXT if on else Look.TEXT_DIM)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT if x.get("figure", false) else HORIZONTAL_ALIGNMENT_LEFT
		_fit(l, i)
		l.size_flags_vertical = Control.SIZE_SHRINK_END
		if str(x.get("topic", "")) != "":
			Cards.attach(l, str(x.topic))
		else:
			Cards.skip(l)
		if x.get("sorts", true):
			l.mouse_filter = Control.MOUSE_FILTER_STOP
			l.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
			l.gui_input.connect(func(e: InputEvent) -> void:
				if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
					_down = not _down if i == _by else true
					_by = i
					_lay())
		_head.add_child(l)

func _lay() -> void:
	for x in _list.get_children():
		_list.remove_child(x)
		if not x.has_meta("row"):
			x.queue_free()
	var order := _rows.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.by[_by] > b.by[_by] if _down else a.by[_by] < b.by[_by])
	for i in order.size():
		if i >= SHOWN and not _all and not order[i].get("mine", false):
			continue
		if not order[i].has("line"):
			if order[i].cells is Callable:
				order[i].cells = order[i].cells.call()
			order[i].line = _line(order[i])
		var line: Control = order[i].line
		line.set_meta("row", true)
		_list.add_child(line)
		if i % 5 == 4 and i < order.size() - 1:
			_list.add_child(Kit.line())
	if order.size() > SHOWN and not _all:
		_list.add_child(Cards.skip(Kit.button(Kit.t("shell.table.all", {"n": order.size()}), func() -> void:
			_all = true
			_lay.call_deferred())))
	_even()
	_heads()

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		for r: Dictionary in _rows:
			if not r.has("line"):
				if r.cells is Array:
					for c: Node in r.cells:
						c.free()
			elif is_instance_valid(r.line) and r.line.get_parent() == null:
				r.line.free()
