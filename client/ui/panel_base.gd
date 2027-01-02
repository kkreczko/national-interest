class_name PanelBase
extends VBoxContainer

signal done
signal turned
signal marked

const SPELL := 1000000 / 120

var tab := ""
var args := {}
var bare := false
var aside := false
var body := VBoxContainer.new()
var whole := false
var sole := false
var offers: Array = []
var picks: Array = []
var chosen := ""
var _offers: Array = []
var _picks: Array = []
var _kept: Array = []
var _serial := 0
var _frame := -1
var _from := 0

func title() -> String:
	return ""

func tabs() -> Array:
	return []

func fill(_t: String) -> void:
	pass

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	var all := tabs()
	if tab == "" and not all.is_empty():
		tab = all[0]
	if bare:
		pass
	elif aside and all.size() > 1:
		_side_tabs(all)
		return
	elif all.size() > 1:
		add_child(TabRow.create(all, tab, func(t: String) -> void:
			tab = t
			reload()))
	body.add_theme_constant_override("separation", 12)
	add_child(Kit.scroll(body))
	reload()

func _side_tabs(all: Array) -> void:
	var list := Kit.col(2)
	list.custom_minimum_size.x = 212
	list.size_flags_horizontal = Control.SIZE_FILL
	var group := ButtonGroup.new()
	for t: String in all:
		var b := Button.new()
		b.text = Kit.t("tab." + t)
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = t == tab
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		b.custom_minimum_size = Vector2(212, 36)
		b.add_theme_font_override("font", Look.ui_medium)
		b.add_theme_font_size_override("font_size", 15)
		for s: Array in [["normal", Color.TRANSPARENT], ["hover", Look.NIGHT_RULE], ["pressed", Look.CARD], ["hover_pressed", Look.CARD], ["focus", Color.TRANSPARENT]]:
			var box := Look.box(s[1], Color.TRANSPARENT, 0, 7)
			box.content_margin_left = 14
			box.border_color = Look.TEXT
			box.border_width_left = 4 if s[0] in ["pressed", "hover_pressed"] else 0
			b.add_theme_stylebox_override(s[0], box)
		for k: String in ["font_color", "font_hover_color", "font_pressed_color", "font_hover_pressed_color"]:
			b.add_theme_color_override(k, Look.TEXT)
		b.pressed.connect(func() -> void:
			tab = t
			reload())
		list.add_child(b)
	body.add_theme_constant_override("separation", 12)
	var both := Kit.row([list, Kit.wide(Kit.scroll(body))], 28)
	both.size_flags_vertical = Control.SIZE_EXPAND_FILL
	list.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	add_child(both)
	reload()

func reload() -> void:
	_serial += 1
	whole = false
	sole = false
	_offers = []
	_picks = []
	var now := _serial
	var old := body.get_children()
	for c in old:
		c.set_meta("old", true)
	if not await Pages.fill(self, tab):
		await fill(tab)
	if now != _serial and is_inside_tree():
		return
	for c in body.get_children():
		if c.has_meta("old"):
			body.remove_child(c)
			c.queue_free()
	whole = true
	offers = _offers
	picks = _picks
	_aim()
	done.emit()

func offer(items: Array, head := "", first := false) -> void:
	var list := items.filter(func(x: Variant) -> bool: return x != null).map(_entry)
	if list.is_empty():
		return
	if first:
		_offers.push_front({"head": head, "items": list})
	else:
		_offers.append({"head": head, "items": list})
	if whole:
		turned.emit.call_deferred()

func withdraw(head: String) -> void:
	var left := _offers.filter(func(x: Dictionary) -> bool: return x.head != head)
	_offers = left
	if whole:
		offers = left
		turned.emit.call_deferred()

func pick(row: Control, key: String, name: String, items: Array) -> Control:
	var list := items.filter(func(x: Variant) -> bool: return x != null).map(_entry)
	if list.is_empty():
		return row
	_note(key, name, list)
	return Pick.of(self, row, key)

func pick_rows(grid: GridContainer, rows: Array) -> Control:
	var out: Array = []
	for i in rows.size():
		var list: Array = rows[i].items.filter(func(x: Variant) -> bool: return x != null).map(_entry)
		if list.is_empty():
			continue
		_note(rows[i].key, rows[i].name, list)
		out.append({"key": rows[i].key, "cells": grid.get_children().slice((i + 1) * grid.columns, (i + 2) * grid.columns)})
	if not out.is_empty():
		RowPicks.of(self, grid, out)
	return grid

func _note(key: String, name: String, list: Array) -> void:
	for x: Dictionary in _picks:
		if x.key == key:
			x.items = list
			return
	_picks.append({"key": key, "name": name, "items": list})

func choose(key: String) -> void:
	chosen = key
	if whole:
		turned.emit()
	marked.emit()

func aimed() -> Dictionary:
	for x: Dictionary in picks:
		if x.key == chosen:
			return x
	return {}

func _entry(x: Variant) -> Dictionary:
	var e := Deed.entry(x)
	if e.has("control"):
		_kept.append(e.control)
	return e

func _aim() -> void:
	var asked := str(args.get("item", ""))
	if asked != "" and picks.any(func(x: Dictionary) -> bool: return x.key == asked):
		chosen = asked
		args.erase("item")
		_reveal.call_deferred()
	elif aimed().is_empty():
		var first := body.find_children("*", "Pick", true, false).filter(func(x: Pick) -> bool: return not x.get_parent().has_meta("old"))
		chosen = first[0].key if not first.is_empty() else picks[0].key if not picks.is_empty() else ""
	marked.emit()

func _reveal() -> void:
	for x: Pick in body.find_children("*", "Pick", true, false):
		if x.key == chosen:
			show_at(x)
			return

func show_at(c: Control) -> void:
	for i in 3:
		await get_tree().process_frame
	var up: Node = body
	while up != null and not up is ScrollContainer:
		up = up.get_parent()
	if up != null and is_instance_valid(c) and c.is_inside_tree():
		up.scroll_vertical = int(c.global_position.y - body.global_position.y - 8.0)

func unpick(start: String) -> void:
	for i in range(_picks.size() - 1, -1, -1):
		if str(_picks[i].key).begins_with(start):
			_picks.remove_at(i)

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		for c: Variant in _kept:
			if is_instance_valid(c) and not c.is_inside_tree():
				c.free()

func serial() -> int:
	return _serial

func get_data(method: String, params := {}) -> Variant:
	var now := _serial
	var q := params.duplicate()
	if not q.has("country"):
		q.country = Game.me()
	var r: Dictionary = await Net.ask(method, q)
	if _frame != Engine.get_process_frames():
		_frame = Engine.get_process_frames()
		_from = Time.get_ticks_usec()
	if not is_inside_tree() or now != _serial:
		return null
	if not r.ok:
		add(Kit.para(r.error, 15, Look.AMBER))
		return null
	return r.result

func breathe() -> bool:
	var now := _serial
	if _frame != Engine.get_process_frames():
		_frame = Engine.get_process_frames()
		_from = Time.get_ticks_usec()
	elif Time.get_ticks_usec() - _from > SPELL:
		await get_tree().process_frame
		_frame = Engine.get_process_frames()
		_from = Time.get_ticks_usec()
	return is_inside_tree() and now == _serial

func add(c: Control) -> Control:
	body.add_child(c)
	return c

func section(s: String, topic := "") -> void:
	var first := body.get_children().all(func(c: Node) -> bool: return c.has_meta("old"))
	if not first:
		add(Kit.gap(2))
		add(Kit.rule())
	add(Kit.heading(s, topic))
