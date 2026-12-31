class_name Wall
extends Control

signal closed
const HEAD := 74.0
const EDGE := 24.0
const SLACK := 4.0
const PACE := 14.0
var walls: Walls
var feed := Feed.new()
var hosts := Hosts.new()
var spent := {}
var _head := ColorRect.new()
var _names := HBoxContainer.new()
var _tools := HBoxContainer.new()
var _scroll := ScrollContainer.new()
var _board := Control.new()
var _ghost := ColorRect.new()
var _seam := ColorRect.new()
var _welcome: Control
var _options: WallOptions
var _tiles := {}
var _shown := {}
var _places := {}
var _cols := 0
var _serial := 0
var _stale := true
var _held: Tile
var _part := ""
var _grab := Vector2.ZERO
var _from := Vector2.ZERO
var _over := Vector2.ZERO
var _was := Rect2i()
var _far := false
var _renaming := false
var _tight := 0

func _init(store: Walls) -> void:
	walls = store

func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	clip_contents = true
	add_child(feed)
	add_child(hosts)
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.add_child(_board)
	_board.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_board.mouse_filter = Control.MOUSE_FILTER_PASS
	_ghost.color = Look.CARD
	_ghost.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_ghost.visible = false
	_board.add_child(_ghost)
	add_child(_scroll)
	_head.color = Look.TEXT
	add_child(_head)
	_names.add_theme_constant_override("separation", 26)
	_tools.add_theme_constant_override("separation", 22)
	_head.add_child(_names)
	_head.add_child(_tools)
	_seam.color = Look.PAPER
	_seam.size = Vector2(4, HEAD)
	_head.add_child(_seam)
	hosts.filled.connect(_cut)
	walls.changed.connect(_sync)
	Game.refreshed.connect(refresh)
	resized.connect(_settle)
	visibility_changed.connect(func() -> void:
		if is_visible_in_tree() and _stale:
			refresh())
	_sync()

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.PAPER)

static func _word(s: String, px: int, font: Font, f: Callable) -> Button:
	var b := Button.new()
	b.text = s
	b.focus_mode = Control.FOCUS_NONE
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.add_theme_font_override("font", font)
	b.add_theme_font_size_override("font_size", px)
	for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		b.add_theme_stylebox_override(st, Look.empty())
	for ink in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color"]:
		b.add_theme_color_override(ink, Look.OVER)
	b.pressed.connect(f)
	return b

func _marked(sign: String, about: String, f: Callable) -> Button:
	var b := _word("", 15, Look.ui_medium, f)
	b.custom_minimum_size = Vector2(34, 34)
	b.tooltip_text = Kit.t(about)
	var s := Sign.of(sign, 20.0, Look.OVER)
	s.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	b.add_child(s)
	return b

func _heads(tight := 0) -> void:
	_tight = tight
	Kit.clear(_names)
	Kit.clear(_tools)
	if walls.list.is_empty():
		_names.add_child(Kit.text(Kit.t("shell.domain.wall"), 32, Look.OVER, Look.hero))
	for i in walls.list.size():
		if i == walls.at() and _renaming:
			_names.add_child(_name_field())
			continue
		var w: Dictionary = walls.list[i]
		var on := i == walls.at()
		if not on and tight > 1:
			continue
		var b := _word(Walls.title(w), 32 if on else 18, Look.hero if on else Look.ui_medium, func() -> void:
			if i == walls.at():
				_renaming = true
				_heads()
			else:
				walls.turn(i))
		b.tooltip_text = Kit.t("wall.rename") if on else ""
		b.set_meta("wall", i)
		_names.add_child(b)
	if not walls.list.is_empty():
		if tight > 1:
			var rest := _marked("onward", "wall.others", _others)
			_names.add_child(rest)
			_names.move_child(rest, 0)
		_names.add_child(_marked("plus", "wall.new", func() -> void: walls.start()))
		if tight > 0:
			_tools.add_child(_marked("tools", "wall.tools", _more))
		else:
			_tools.add_child(_word(Kit.t("wall.add"), 15, Look.ui_medium, func() -> void: open_options({})))
			_tools.add_child(_word(Kit.t("wall.ready"), 15, Look.ui_medium, _offer))
			_tools.add_child(_word(Kit.t("wall.drop"), 15, Look.ui_medium, _ask_drop))
	_tools.add_child(_marked("close", "wall.close", closed.emit))
	_put_head.call_deferred()

func _put_head() -> void:
	_names.reset_size()
	_tools.reset_size()
	_names.position = Vector2(28, roundf((HEAD - _names.size.y) * 0.5))
	_tools.position = Vector2(size.x - _tools.size.x - 14.0, roundf((HEAD - _tools.size.y) * 0.5))
	if size.x > 10.0 and _tight < 2 and not _renaming and _names.get_rect().end.x + 24.0 > _tools.position.x:
		_heads(_tight + 1)

func _name_field() -> LineEdit:
	var e := LineEdit.new()
	e.text = Walls.title(walls.wall())
	e.max_length = 40
	e.custom_minimum_size.x = 300
	e.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var done := func(_s := "") -> void:
		if _renaming:
			_renaming = false
			if e.text.strip_edges() != "" and e.text != Walls.title(walls.wall()):
				walls.rename(e.text)
			else:
				_heads.call_deferred()
	e.text_submitted.connect(done)
	e.focus_exited.connect(done)
	e.ready.connect(func() -> void:
		e.grab_focus()
		e.select_all())
	return e

func _menu(at: Control, list: Array) -> void:
	var m := PopupMenu.new()
	m.theme = Look.theme
	add_child(m)
	for x: Array in list:
		m.add_item(x[0])
	m.index_pressed.connect(func(i: int) -> void: list[i][1].call())
	m.popup_hide.connect(func() -> void: m.queue_free.call_deferred())
	m.reset_size()
	var from := at.get_screen_position()
	m.popup(Rect2i(Vector2i(from.x + minf(at.size.x - m.size.x, 0.0) * float(at.get_parent() == _tools), from.y + at.size.y + 6.0), Vector2i.ZERO))

func _others() -> void:
	var list: Array = []
	for i in walls.list.size():
		if i != walls.at():
			list.append([Walls.title(walls.list[i]), func() -> void: walls.turn(i)])
	_menu(_names.get_child(0), list)

func _more() -> void:
	_menu(_tools.get_child(0), [[Kit.t("wall.add"), open_options.bind({})], [Kit.t("wall.ready"), func() -> void: _offer.call_deferred()], [Kit.t("wall.drop"), func() -> void: _ask_drop.call_deferred()]])

func _offer() -> void:
	_menu(_tools.get_child(0 if _tight > 0 else 1), Walls.made().ready.map(func(x: Dictionary) -> Array: return [Kit.t("wall.ready." + x.id), func() -> void: walls.take(x.id)]))

func _ask_drop() -> void:
	_menu(_tools.get_child(0 if _tight > 0 else 2), [[Kit.t("wall.drop.sure", {"name": Walls.title(walls.wall())}), walls.drop]])

func _sync() -> void:
	if walls.wall() != _shown:
		_shown = walls.wall()
		close_options()
		for t: Tile in _tiles.values():
			t.queue_free()
		_tiles = {}
		_scroll.scroll_vertical = 0
	var now := {}
	for s: Dictionary in walls.tiles():
		now[int(s.id)] = s
	for id: int in _tiles.keys():
		if not now.has(id):
			_tiles[id].queue_free()
			_tiles.erase(id)
	var fresh := false
	for id: int in now:
		if not _tiles.has(id):
			var t := Tile.of(now[id])
			t.pressed.connect(_on_tile)
			_tiles[id] = t
			_board.add_child(t)
			fresh = true
	_heads()
	_greet()
	_cols = 0
	_settle()
	for t: Tile in _tiles.values():
		Views.dress(t)
	if fresh:
		refresh()

func _greet() -> void:
	if _welcome:
		_welcome.queue_free()
		_welcome = null
	if not _tiles.is_empty():
		return
	var c := Kit.col(14)
	c.custom_minimum_size.x = 400
	c.add_child(Kit.para(Kit.t("wall.empty"), 32, Look.TEXT, Look.hero))
	var about := Kit.para(Kit.t("wall.empty.about"), 18, Look.TEXT)
	about.size_flags_horizontal = Control.SIZE_FILL
	about.custom_minimum_size.x = minf(width() - 8.0, 1000.0) if size.x > 10.0 else 600.0
	c.add_child(Kit.row([about]))
	if not walls.list.is_empty():
		c.add_child(Kit.row([Kit.button(Kit.t("wall.add"), func() -> void: open_options({}), true)]))
	c.add_child(Kit.gap(12))
	c.add_child(Kit.rule())
	c.add_child(Kit.text(Kit.t("wall.empty.ready"), 18, Look.TEXT, Look.ui_bold))
	var r := Kit.row([], 24)
	for x: Dictionary in Walls.made().ready:
		var one := Kit.col(8)
		var s := Small.of(x.tiles.duplicate(true))
		s.pressed.connect(func() -> void: walls.take(x.id))
		one.add_child(s)
		var b := Kit.button(Kit.t("wall.ready." + x.id), func() -> void: walls.take(x.id))
		b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		one.add_child(b)
		one.add_child(Kit.para(Kit.t("wall.ready.%s.about" % x.id), 15, Look.TEXT_DIM))
		r.add_child(Kit.wide(one))
	c.add_child(r)
	_welcome = c
	_board.add_child(c)
	c.minimum_size_changed.connect(func() -> void:
		if _welcome == c:
			_fit_welcome()
			_put_all(), CONNECT_DEFERRED)

func _fit_welcome() -> void:
	_welcome.position = Vector2(4, 24)
	_welcome.size = Vector2(minf(width(), 2100.0), 0)

func _settle() -> void:
	if _head.size.x != size.x:
		_head.size = Vector2(size.x, HEAD)
		_heads()
	_put_head()
	_seam.visible = position.x > Rail.WIDE + 1.0
	_scroll.position = Vector2(EDGE, HEAD + 16.0)
	_scroll.size = Vector2(maxf(size.x - EDGE - 6.0, 0.0), maxf(size.y - HEAD - 16.0, 0.0))
	if _welcome:
		_fit_welcome()
	if _options:
		_options.position = Vector2(size.x - WallOptions.WIDE - 18.0, HEAD + 16.0)
		_options.size = Vector2(WallOptions.WIDE, size.y - HEAD - 32.0)
	if size.x < 10.0:
		return
	var cols := Pack.columns(width())
	if cols != _cols:
		_cols = cols
		_places = Pack.lay(walls.tiles(), cols)
	_put_all()

func width() -> float:
	return size.x - EDGE - 24.0

func _put_all() -> void:
	for id: int in _tiles:
		if _tiles[id] != _held:
			_put(id)
	_board.custom_minimum_size.y = maxf(Pack.rows(_places) * Pack.ROW + 24.0, _welcome.size.y + 48.0 if _welcome else 0.0)

func _put(id: int) -> void:
	var r := Pack.area(_places[id], width(), _cols)
	_tiles[id].position = r.position
	_tiles[id].size = r.size
	_tiles[id].set_slim(_tiles[id].spec.kind == "news" and _places[id].size.y == 1)

func refresh() -> void:
	if not is_visible_in_tree() or not Game.has_game():
		_stale = true
		return
	_stale = false
	spent = {}
	_serial += 1
	var now := _serial
	var began := Time.get_ticks_usec()
	var specs := walls.tiles().duplicate()
	if not await feed.gather(specs) or now != _serial:
		return
	spent = {"asked": Time.get_ticks_usec() - began, "drawn": 0, "longest": 0, "tiles": specs.size()}
	var slice := Time.get_ticks_usec()
	for s: Dictionary in specs:
		var t: Tile = _tiles.get(int(s.id))
		if t == null or str(s.kind) == "page":
			continue
		var one := Time.get_ticks_usec()
		await Views.fill(t, feed)
		if now != _serial or not is_inside_tree():
			return
		one = Time.get_ticks_usec() - one
		spent.drawn += one
		spent.longest = maxi(spent.longest, one)
		if Time.get_ticks_usec() - slice > 5000:
			await get_tree().process_frame
			slice = Time.get_ticks_usec()
	hosts.want(specs.filter(func(s: Dictionary) -> bool: return str(s.kind) == "page"))
	while hosts._going and now == _serial and is_inside_tree():
		await get_tree().process_frame
	spent.all = Time.get_ticks_usec() - began

func _cut(k: String) -> void:
	var p := hosts.page(k)
	if p == null:
		return
	var here: Array = _tiles.values().filter(func(t: Tile) -> bool: return str(t.spec.kind) == "page" and Hosts.key(t.spec) == k)
	var found := here.map(func(t: Tile) -> Dictionary: return Excerpt.find(p, t.spec.part))
	var charts := here.map(func(t: Tile) -> bool: return int(t.spec.part.chart) >= 0)
	var nodes: Array = []
	for i in here.size():
		nodes.append(Excerpt.nth(found[i], int(here[i].spec.part.chart)) if charts[i] and not found[i].is_empty() else null)
	for i in here.size():
		var t: Tile = here[i]
		var got := Excerpt.lift(p, found[i], nodes[i], charts[i])
		if got.is_empty():
			t.put(Views.empty("wall.gone"))
			continue
		t.say(str(got.name))
		t.put(got.node)

func open_options(spec: Dictionary) -> void:
	close_options()
	_options = WallOptions.create(spec, walls.list.map(Walls.title), walls.at())
	_options.closed.connect(close_options)
	_options.chosen.connect(func(s: Dictionary) -> void:
		if spec.is_empty():
			close_options()
			walls.pin(s)
			show_last()
		else:
			_alter(s))
	_options.moved.connect(func(to: int) -> void:
		close_options()
		walls.move(int(spec.id), to))
	add_child(_options)
	_settle()

func close_options() -> void:
	if _options:
		_options.queue_free()
		_options = null

func show_last() -> void:
	var t: Array = walls.tiles()
	if t.is_empty() or not _tiles.has(int(t.back().id)):
		return
	await get_tree().process_frame
	var at: Tile = _tiles[int(t.back().id)]
	_scroll.ensure_control_visible(at)

func _alter(s: Dictionary) -> void:
	var id := int(s.id)
	for t: Dictionary in walls.tiles():
		if int(t.id) == id:
			var at: Dictionary = t.at
			t.clear()
			t.merge(s)
			t.at = at
	if _tiles.has(id):
		var old: Tile = _tiles[id]
		_tiles.erase(id)
		old.queue_free()
	walls.changed.emit()
	walls.keep()

func _on_tile(t: Tile, e: InputEventMouseButton, part: String) -> void:
	match part:
		"open": follow(t)
		"options": open_options(t.spec)
		"remove": walls.remove(t.id)
		"move", "size":
			if e.pressed:
				_held = t
				_part = part
				_far = false
				_from = t.position + e.position
				_over = _from
				_grab = _from - t.position
				_was = _places[t.id]

func follow(t: Tile) -> void:
	if str(t.spec.kind) == "map":
		Game.show_layer(str(t.spec.layer), t.spec.get("args", {}))
		closed.emit()
	else:
		Views.follow(t.spec)

func _input(e: InputEvent) -> void:
	if _held == null:
		return
	if e is InputEventMouse:
		_over = _board.make_input_local(e).position
	if e is InputEventMouseMotion:
		_drag()
	elif e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT and not e.pressed:
		_release()

func _drag() -> void:
	var at := _over
	if not _far:
		if at.distance_to(_from) < SLACK:
			return
		_far = true
		Cards.hush()
		_held.lifted = true
		_held.z_index = 5
		_ghost.visible = true
	var one := (width() + Pack.GAP) / _cols
	var want := _was
	if _part == "move":
		_held.position = at - _grab
		want.position = Pack.cell(_held.position, width(), _cols)
		want.position.x = clampi(want.position.x, 0, _cols - want.size.x)
	else:
		var least := Vector2i(2, 1 if str(_held.spec.kind) == "news" else 2)
		var full := Pack.area(_was, width(), _cols).size + at - _from
		_held.size = full.max(Vector2(one, Pack.ROW))
		want.size = Vector2i(clampi(roundi((full.x + Pack.GAP) / one), least.x, _cols - want.position.x), maxi(roundi((full.y + Pack.GAP) / Pack.ROW), least.y))
	_held.queue_redraw()
	if want == _places[_held.id]:
		return
	var next := Pack.lay(walls.tiles(), _cols)
	next[_held.id] = want
	_places = Pack.settle(next, _held.id)
	var r := Pack.area(_places[_held.id], width(), _cols)
	_ghost.position = r.position
	_ghost.size = r.size
	_board.custom_minimum_size.y = Pack.rows(_places) * Pack.ROW + 160.0

func _process(dt: float) -> void:
	if _held == null or not _far:
		return
	for id: int in _tiles:
		if _tiles[id] != _held:
			var r := Pack.area(_places[id], width(), _cols)
			_tiles[id].position = _tiles[id].position.lerp(r.position, minf(dt * PACE, 1.0))
	var y := _over.y - _scroll.scroll_vertical
	if y >= 0.0 and y < 40.0 or y > _scroll.size.y - 40.0:
		var was := _scroll.scroll_vertical
		_scroll.scroll_vertical += int(signf(y - 40.0) * 900.0 * dt)
		if _scroll.scroll_vertical != was:
			_over.y += _scroll.scroll_vertical - was
			_drag()

func _release() -> void:
	var t := _held
	_held = null
	t.lifted = false
	t.z_index = 0
	_ghost.visible = false
	if not _far:
		if _part == "move":
			follow(t)
		return
	for b: Control in _names.get_children():
		if b.has_meta("wall") and b.get_global_rect().has_point(_board.get_global_transform() * _over) and int(b.get_meta("wall")) != walls.at():
			_places = Pack.lay(walls.tiles(), _cols)
			walls.move(t.id, int(b.get_meta("wall")))
			return
	walls.place(_places, _cols)
	_put_all()
	if str(t.spec.kind) != "page":
		Views.fill(t, feed)
