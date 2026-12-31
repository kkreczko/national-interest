class_name WallOptions
extends PanelContainer

signal closed
signal chosen(spec: Dictionary)
signal moved(to: int)
const WIDE := 420.0
const KINDS := [["figure", "growth"], ["series", "people"], ["map", "globe"], ["news", "paper"], ["person", "man"], ["firm", "factory"], ["region", "pin"], ["country", "state"]]
const ABOUT := ["all", "politics", "economy", "war"]
const SHAPES := ["lines", "ranking", "slope", "each"]
const LOOKS := ["near", "state", "world"]
var spec := {}
var fresh := true
var names: Array = []
var now := 0
var _box := Kit.col(12)

static func create(tile: Dictionary, walls: Array, at: int) -> WallOptions:
	var o := WallOptions.new()
	o.spec = tile.duplicate(true)
	o.fresh = tile.is_empty()
	o.names = walls
	o.now = at
	return o

func _ready() -> void:
	var s := Look.box(Look.CARD, Color.TRANSPARENT, 0, 0)
	s.set_content_margin_all(20)
	s.border_color = Look.TEXT
	s.border_width_top = 3
	add_theme_stylebox_override("panel", s)
	custom_minimum_size.x = WIDE
	add_child(Kit.scroll(_box))
	_draw_up()

func _draw_up() -> void:
	Kit.clear(_box)
	_box.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("wall.add" if fresh else "wall.tile.options"), 22, Look.TEXT, Look.ui_bold)), Kit.cross(closed.emit)]))
	if spec.is_empty():
		_kinds()
		return
	match str(spec.kind):
		"figure": await _figure()
		"series": _series()
		"map": _map()
		"news": _news()
		"entity": _entity()
	if not fresh:
		_named()

func _kinds() -> void:
	for x: Array in KINDS:
		var b := Button.new()
		b.focus_mode = Control.FOCUS_NONE
		b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		b.custom_minimum_size.y = 58
		for st: Array in [["normal", Color.TRANSPARENT], ["hover", Look.NIGHT_RULE], ["pressed", Look.NIGHT_RULE]]:
			b.add_theme_stylebox_override(st[0], Look.box(st[1], Color.TRANSPARENT, 0, 0))
		var words := Kit.col(-2)
		words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		words.add_child(Kit.text(Kit.t("wall.kind." + x[0]), 16, Look.TEXT, Look.ui_bold))
		words.add_child(Kit.text(Kit.t("wall.kind.%s.about" % x[0]), 13, Look.TEXT_DIM))
		var r := Kit.row([Poster.hold(Sign.of(x[1], 28.0), 40), words], 12)
		r.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		r.offset_left = 8
		r.mouse_filter = Control.MOUSE_FILTER_IGNORE
		for c: Node in r.find_children("*", "Control", true, false):
			c.mouse_filter = Control.MOUSE_FILTER_IGNORE
		b.add_child(r)
		b.pressed.connect(func() -> void:
			spec = _first(x[0])
			_draw_up())
		_box.add_child(b)
	_box.add_child(Kit.line())
	_box.add_child(Kit.dim(Kit.t("wall.add.page"), 15))

func _first(kind: String) -> Dictionary:
	match kind:
		"figure": return {"kind": "figure", "topic": "inflation"}
		"series": return {"kind": "series", "figure": "gdp_real", "group": "neighbours", "shape": "lines"}
		"map": return {"kind": "map", "layer": Game.layer if Game.layer != "political" else "unemployment", "look": "near"}
		"news": return {"kind": "news", "own": true, "about": "all"}
	return {"kind": "entity", "of": kind}

func _choice(label: String, list: Array, at: Variant, pick: Callable) -> void:
	_box.add_child(Kit.text(Kit.t(label), 13, Look.TEXT_DIM))
	var o := OptionButton.new()
	o.fit_to_longest_item = false
	o.clip_text = true
	for x: Array in list:
		o.add_item(x[1])
		if x[0] == at:
			o.select(o.item_count - 1)
	o.item_selected.connect(func(i: int) -> void:
		pick.call(list[i][0])
		if not fresh:
			chosen.emit(spec)
		_draw_up())
	_box.add_child(o)

func _place(ok := true) -> void:
	if not fresh:
		return
	var b := Kit.button(Kit.t("wall.add.place"), func() -> void:
		spec.erase("of")
		chosen.emit(spec), true)
	b.disabled = not ok
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_box.add_child(b)

func _figure() -> void:
	var r: Dictionary = await Net.ask("office.figures", {"country": Game.me()})
	if not r.ok or not is_inside_tree():
		return
	var kept := {}
	for f: Dictionary in r.result:
		kept[str(f.id)] = f
	if kept.has(str(spec.topic)):
		var f: Dictionary = kept[str(spec.topic)]
		_choice("wall.figure.of", OfficePage._panels(kept).map(func(k: String) -> Array: return [k, OfficePage._panel(k)]), f.panel, func(k: String) -> void: spec.topic = OfficePage._named(kept.values().filter(func(x: Dictionary) -> bool: return x.panel == k))[0][0])
		_choice("wall.figure", OfficePage._named(kept.values().filter(func(x: Dictionary) -> bool: return x.panel == f.panel)), str(spec.topic), func(k: String) -> void: spec.topic = k)
	_place()

func _series() -> void:
	_choice("wall.figure", Published.FIGURES.map(func(k: String) -> Array: return [k, Published.title(k)]), str(spec.figure), func(k: String) -> void: spec.figure = k)
	_choice("wall.shape", SHAPES.map(func(k: String) -> Array: return [k, Kit.t("wall.shape." + k)]), str(spec.get("shape", "lines")), func(k: String) -> void: spec.shape = k)
	_choice("wall.with", [["neighbours", Kit.t("shell.beside.neighbours")], ["largest", Kit.t("shell.beside.largest")], ["", Kit.t("wall.with.chosen")]], str(spec.get("group", "")), func(k: String) -> void: spec.group = k)
	if str(spec.get("group", "")) == "":
		var list: Array = spec.get_or_add("states", [])
		for iso: String in list:
			var c: int = Game.defs.countries.find_custom(func(x: Dictionary) -> bool: return x.iso3 == iso)
			_box.add_child(Kit.row([Panels.swatch(c, 21), Kit.wide(Kit.text(Game.country_name(c), 15)), Kit.cross(func() -> void: _change(list.filter(func(k: String) -> bool: return k != iso)))], 8))
		var e := EntityPicker.create(["country"])
		e.picked.connect(func(x: Dictionary) -> void:
			var iso: String = Game.defs.countries[int(str(x.id).get_slice(":", 1))].iso3
			if not iso in list:
				_change(list + [iso]))
		_box.add_child(e)
	if str(spec.get("shape", "lines")) == "lines":
		_box.add_child(Kit.dim(Kit.t("wall.shape.most"), 13))
	_place(str(spec.get("group", "")) != "" or not spec.states.is_empty())

func _change(list: Array) -> void:
	spec.states = list
	if not fresh:
		chosen.emit(spec)
	_draw_up()

func _map() -> void:
	var list: Array = Shell.LAYERS.map(func(l: String) -> Array: return [l, Kit.t("climate.layer." + l.trim_prefix("climate_") if l.begins_with("climate_") else "layer." + l)])
	_choice("wall.layer", list, str(spec.layer), func(k: String) -> void:
		spec.layer = k
		spec.args = {"good": Game.defs.goods[0].id} if k in ["price", "stock"] else {})
	if spec.get("args", {}).has("good"):
		var goods: Array = Game.defs.goods.map(func(g: Dictionary) -> Array: return [g.id, I18n.pick(g.name)])
		goods.sort_custom(func(a: Array, b: Array) -> bool: return a[1].naturalnocasecmp_to(b[1]) < 0)
		_choice("wall.good", goods, str(spec.args.good), func(k: String) -> void: spec.args.good = k)
	_choice("wall.look", LOOKS.map(func(k: String) -> Array: return [k, Kit.t("wall.look." + k)]), str(spec.get("look", "near")), func(k: String) -> void: spec.look = k)
	_place()

func _news() -> void:
	_choice("wall.news.whose", [[true, Kit.t("wall.news.own")], [false, Kit.t("wall.news.world")]], bool(spec.get("own", true)), func(k: bool) -> void: spec.own = k)
	_choice("wall.news.about", ABOUT.map(func(k: String) -> Array: return [k, Kit.t("wall.news." + k)]), str(spec.get("about", "all")), func(k: String) -> void: spec.about = k)
	_box.add_child(Kit.dim(Kit.t("wall.news.tape"), 13))
	_place()

func _entity() -> void:
	if not fresh:
		return
	_box.add_child(Kit.text(Kit.t("wall.kind." + str(spec.of)), 16, Look.TEXT, Look.ui_bold))
	var e := EntityPicker.create([str(spec.of)], Game.me() if str(spec.of) in ["person", "firm"] else -1)
	e.picked.connect(func(x: Dictionary) -> void: chosen.emit({"kind": "entity", "entity": str(x.id)}))
	_box.add_child(e)
	e._search()

func _named() -> void:
	_box.add_child(Kit.text(Kit.t("wall.tile.name"), 13, Look.TEXT_DIM))
	var e := LineEdit.new()
	e.text = str(spec.get("name", ""))
	e.placeholder_text = Kit.t("wall.tile.name.own")
	e.max_length = 60
	var take := func() -> void:
		if e.text.strip_edges() != str(spec.get("name", "")):
			spec.name = e.text.strip_edges()
			chosen.emit(spec)
	e.text_submitted.connect(func(_s: String) -> void: take.call())
	e.focus_exited.connect(take)
	_box.add_child(e)
	if names.size() > 1:
		_box.add_child(Kit.text(Kit.t("wall.tile.move"), 13, Look.TEXT_DIM))
		var f := Kit.flow([], 8)
		for i in names.size():
			if i != now:
				f.add_child(Kit.button(names[i], func() -> void: moved.emit(i)))
		_box.add_child(f)
