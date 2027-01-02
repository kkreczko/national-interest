class_name RowPicks
extends Node

var _panel: PanelBase
var _grid: GridContainer
var _rows: Array = []
var _over := ""

static func of(p: PanelBase, grid: GridContainer, rows: Array) -> RowPicks:
	var x := RowPicks.new()
	x._panel = p
	x._grid = grid
	x._rows = rows
	grid.add_child(x)
	grid.draw.connect(x._mark)
	p.marked.connect(grid.queue_redraw)
	for r: Dictionary in rows:
		for c: Control in r.cells:
			if c.mouse_filter == Control.MOUSE_FILTER_IGNORE:
				c.mouse_filter = Control.MOUSE_FILTER_PASS
	return x

func _band(r: Dictionary) -> Rect2:
	var top := INF
	var low := -INF
	for c: Control in r.cells:
		top = minf(top, c.position.y)
		low = maxf(low, c.position.y + c.size.y)
	return Rect2(0, top - 2.0, _grid.size.x, low - top + 4.0)

func _mark() -> void:
	for r: Dictionary in _rows:
		var on: bool = r.key == _panel.chosen
		if on or r.key == _over:
			_grid.draw_rect(_band(r), Look.CARD)
		if on:
			_grid.draw_rect(Rect2(_band(r).position, Vector2(3, _band(r).size.y)), Look.TEXT)

func _at(to: Vector2) -> String:
	if not _grid.get_global_rect().has_point(to):
		return ""
	var hovered: Node = _grid.get_viewport().gui_get_hovered_control()
	if hovered == null or hovered != _grid and not _grid.is_ancestor_of(hovered) or hovered is BaseButton:
		return ""
	var here := _grid.get_global_transform().affine_inverse() * to
	for r: Dictionary in _rows:
		if _band(r).has_point(here):
			return r.key
	return ""

func _input(e: InputEvent) -> void:
	if not _grid.is_visible_in_tree():
		return
	if e is InputEventMouseMotion:
		var now := _at(e.position)
		if now != _over:
			_over = now
			_grid.queue_redraw()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		var hit := _at(e.position)
		if hit != "":
			Sound.play("ui.press")
			_panel.choose(hit)
