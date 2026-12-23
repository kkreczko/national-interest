class_name Newspaper
extends VBoxContainer

var date := 0
var close: Callable
var _head := VBoxContainer.new()
var _body := VBoxContainer.new()

static func create(d: int, on_close: Callable) -> Newspaper:
	var n := Newspaper.new()
	n.date = d
	n.close = on_close
	return n

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	add_child(_head)
	_body.add_theme_constant_override("separation", 14)
	add_child(Kit.scroll(_body))
	Net.pushed.connect(_on_push)
	_load()

func _exit_tree() -> void:
	Net.pushed.disconnect(_on_push)

func _on_push(kind: String, data: Variant) -> void:
	if kind == "press" and str(data.key) == "%d-%d" % [Game.me(), date]:
		_load()

func _ink(s: String, size: int, font: Font, color := Look.INK) -> Label:
	return Kit.para(s, size, color, font)

func _rule(h := 1) -> Control:
	var r := ColorRect.new()
	r.color = Look.INK
	r.custom_minimum_size.y = h
	return r

func _turn(step: int) -> void:
	date = mini(date + step, Game.date() - 1)
	_load()

func _tool(s: String, f: Callable) -> Button:
	var b := Kit.link(s, f)
	b.add_theme_color_override("font_color", Look.INK)
	b.add_theme_color_override("font_hover_color", Look.CINNABAR)
	return b

func _load() -> void:
	var r: Dictionary = await Net.ask("press.issue", {"date": date, "country": Game.me()})
	if not is_inside_tree():
		return
	Kit.clear(_head)
	Kit.clear(_body)
	_head.add_child(Kit.row([_tool("← " + Kit.t("press.older"), func() -> void: _turn(-1)), Kit.fill(), _tool(Kit.t("press.newer") + " →", func() -> void: _turn(1)), _tool("×", close)]))
	if not r.ok:
		_body.add_child(_ink(r.error, 18, Look.serif))
		return
	var issue: Dictionary = r.result
	var name := _ink(str(issue.get("name", "")), 44, Look.serif_bold)
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_head.add_child(name)
	_head.add_child(_rule(3))
	var d := _ink("%s · %s" % [Game.country_name(Game.me()), I18n.date(date)], 14, Look.serif_italic)
	d.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_head.add_child(d)
	_head.add_child(_rule())
	var list: Array = issue.articles
	if list.is_empty():
		_body.add_child(_ink(Kit.t("press.empty"), 18, Look.serif_italic))
		return
	var top := Kit.row([], 26)
	top.add_child(Kit.wide(_article(list[0], 34, 17), 2.0))
	var side := Kit.col(14)
	for a in list.slice(1, 3):
		side.add_child(_article(a, 21, 15))
	if side.get_child_count() > 0:
		top.add_child(Kit.wide(side, 1.0))
	_body.add_child(top)
	if list.size() > 3:
		_body.add_child(_rule())
		var cols := Kit.row([], 24)
		var heights := [0, 0, 0]
		var boxes: Array = []
		for i in 3:
			var c := Kit.col(16)
			boxes.append(c)
			cols.add_child(c)
		for a in list.slice(3, 24):
			var at: int = heights.find(heights.min())
			boxes[at].add_child(_article(a, 19, 15))
			heights[at] += 120 + str(a.body).length()
		_body.add_child(cols)

func _article(a: Dictionary, size: int, text: int) -> Control:
	var c := Kit.col(3)
	c.add_child(_ink("%s · %s" % [a.outlet, Kit.t("section." + str(a.section))], 13, Look.serif_italic, Look.STEEL.darkened(0.25)))
	c.add_child(_ink(a.title, size, Look.serif_bold))
	c.add_child(_ink(a.body, text, Look.serif))
	if a.author != null:
		var by := _tool(a.author, func() -> void: Game.open_panel.emit("entity", {"id": a.journalist}))
		by.add_theme_font_override("font", Look.serif_italic)
		by.add_theme_font_size_override("font_size", 14)
		c.add_child(by)
	return c
