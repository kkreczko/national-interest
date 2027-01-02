class_name Newspaper
extends VBoxContainer

const LINKS := Color("a3301a")
var date := 0
var close: Callable
var _head := VBoxContainer.new()
var _body := VBoxContainer.new()
var _page: ScrollContainer
var _asked := 0
var _shown := -1

static func create(d: int, on_close: Callable) -> Newspaper:
	var n := Newspaper.new()
	n.date = d
	n.close = on_close
	return n

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	add_child(_head)
	_body.add_theme_constant_override("separation", 14)
	_page = Kit.scroll(_body)
	add_child(_page)
	Net.pushed.connect(_on_push)
	_load()

func _exit_tree() -> void:
	Net.pushed.disconnect(_on_push)

func _on_push(kind: String, data: Variant) -> void:
	if kind == "press" and str(data.key) == "%d-%d" % [Game.me(), date]:
		_load(true)

static func _dark() -> Color:
	return Look.OVER

static func _sheet() -> Color:
	return Look.TEXT

func _ink(s: String, size: int, font: Font, color := _dark()) -> Label:
	return Kit.para(s, size, color, font)

func _rule(h := 1) -> Control:
	var r := ColorRect.new()
	r.color = _dark()
	r.custom_minimum_size.y = h
	return r

func _turn(step: int) -> void:
	date = mini(date + step, Game.date() - 1)
	_load()

func _tool(s: String, f: Callable) -> Button:
	var b := Kit.link(s, f)
	b.add_theme_color_override("font_color", _dark())
	b.add_theme_color_override("font_hover_color", Look.RED)
	return b

func _stay(at: int) -> void:
	for i in 3:
		await get_tree().process_frame
		if not is_inside_tree():
			return
		_page.scroll_vertical = at

func _load(again := false) -> void:
	_asked += 1
	var mine := _asked
	var day := date
	if not again:
		_wait()
	var r: Dictionary = await Net.ask("press.issue", {"date": day, "country": Game.me()})
	var year: Dictionary = {}
	if r.ok and posmod(day, 12) == 0:
		if not again:
			_print(r.result, day, year)
		year = await Yearbook.read(self, day / 12 - 1)
	if not is_inside_tree() or mine != _asked:
		return
	if r.ok:
		_print(r.result, day, year)
	elif _shown != day:
		_front("", day)
		_body.add_child(_ink(r.error, 18, Look.serif))

func _wait() -> void:
	_shown = -1
	_page.scroll_vertical = 0
	_front("", date)
	_body.add_child(_ink(Kit.t("press.coming"), 18, Look.serif_italic))

func _front(title: String, day: int) -> void:
	Kit.clear(_head)
	Kit.clear(_body)
	_head.add_child(Kit.row([_tool("← " + Kit.t("press.older"), func() -> void: _turn(-1)), Kit.fill(), _tool(Kit.t("press.newer") + " →", func() -> void: _turn(1)), _tool("×", close)]))
	var name := _ink(title if title != "" else Kit.t("panel.press"), 44, Look.serif_bold)
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_head.add_child(name)
	_head.add_child(_rule(3))
	var d := _ink("%s · %s" % [Game.country_name(Game.me()), I18n.date(day)], 14, Look.serif_italic)
	d.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_head.add_child(d)
	_head.add_child(_rule())

func _print(issue: Dictionary, day: int, year: Dictionary) -> void:
	_stay(_page.scroll_vertical if _shown == day else 0)
	_shown = day
	_front(str(issue.get("name", "")), day)
	if issue.get("opening", false):
		_body.add_child(_ink(Kit.t("press.opening"), 13, Look.serif_italic))
	if int(issue.get("writing", 0)) > 0:
		_body.add_child(_ink(Kit.t("press.writing", {"n": I18n.num(float(issue.writing), 0)}), 13, Look.serif_italic))
	if issue.get("note") != null:
		_body.add_child(_ink(Kit.t("press.plain", {"why": I18n.error(str(issue.note))}), 13, Look.serif_italic))
	_yearbook(year)
	var list: Array = issue.articles
	if list.any(func(a: Dictionary) -> bool: return a.get("written_by") != null):
		_body.add_child(_ink(Kit.t("press.written"), 13, Look.serif_italic))
	if list.is_empty():
		_body.add_child(_ink(Kit.t("press.first" if day < int(Game.status.meta.start) * 12 else "press.empty"), 18, Look.serif_italic))
		return
	var rest: Array = list.slice(1).filter(func(a: Dictionary) -> bool: return a.event == null or a.event != list[0].event)
	var told := {str(list[0].get("kind", "")): true}
	var brief: Array = []
	var full: Array = []
	for a: Dictionary in rest:
		var kind := str(a.get("kind", ""))
		if kind != "" and told.has(kind):
			brief.append(a)
		else:
			told[kind] = true
			full.append(a)
	rest = full
	var top := Kit.row([], 26)
	top.add_child(Kit.wide(_lead(list), 2.0))
	var side := Kit.col(14)
	var bare: bool = list[0].get("photo") == null and not list.slice(1).any(func(a: Dictionary) -> bool: return a.event != null and a.event == list[0].event)
	var beside := 1 if bare else 2
	for a in rest.slice(0, beside):
		side.add_child(_article(a, 21, 15))
	if side.get_child_count() > 0:
		top.add_child(Kit.wide(side, 1.0))
	_body.add_child(top)
	if rest.size() > beside:
		_body.add_child(_rule())
		var cols := Kit.row([], 24)
		var heights := [0, 0, 0]
		var boxes: Array = []
		for i in 3:
			var c := Kit.col(16)
			boxes.append(c)
			cols.add_child(c)
		for a in rest.slice(beside, 23):
			var at: int = heights.find(heights.min())
			boxes[at].add_child(_article(a, 19, 15))
			heights[at] += 120 + str(a.body).length()
		_body.add_child(cols)
	if not brief.is_empty():
		_body.add_child(_rule())
		_body.add_child(_ink(Kit.t("press.brief"), 14, Look.caps_bold))
		for a in brief:
			_body.add_child(_ink("%s · %s" % [a.title, a.outlet], 15, Look.serif))

func get_data(method: String, params := {}) -> Variant:
	var r: Dictionary = await Net.ask(method, params.merged({"country": Game.me()}) if method == "world.history" else params)
	return r.result if r.ok and is_inside_tree() else null

func _yearbook(d: Dictionary) -> void:
	if d.is_empty() or d.moves.is_empty():
		return
	_body.add_child(_ink(Kit.t("press.yearbook", {"year": d.year}), 21, Look.serif_bold))
	_body.add_child(_ink(Yearbook.quote(d), 15, Look.serif))
	_body.add_child(Kit.flow([_tool(Kit.t("press.yearbook.open"), func() -> void:
		close.call()
		Game.open_panel.emit("chronicle", {"tab": "yearbook", "year": d.year}))]))
	_body.add_child(_rule())

func _lead(list: Array) -> Control:
	var a: Dictionary = list[0]
	var c := Kit.col(8)
	var other: Array = list.slice(1).filter(func(x: Dictionary) -> bool: return a.event != null and x.event == a.event)
	var line := Kit.row([], 18)
	if a.get("photo") != null:
		var shot := Kit.col(4)
		shot.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		var face := Portrait.of(a.photo, 230, Office.skin if Posts.leads(a.photo) else "", true)
		if face.material == null:
			var ink := ShaderMaterial.new()
			ink.shader = load("res://ui/newsprint.gdshader")
			face.material = ink
		shot.add_child(face)
		var caption := _ink(str(a.photo.name), 13, Look.serif_italic)
		caption.custom_minimum_size.x = 230
		shot.add_child(caption)
		shot.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		if other.is_empty():
			c.add_child(Kit.row([shot, Kit.wide(_article(a, 36, 18))], 24))
			return c
		line.add_child(shot)
	c.add_child(_article(a, 36, 18))
	if not other.is_empty():
		var box := Kit.col(10)
		box.add_child(_ink(Kit.t("press.others"), 14, Look.caps_bold))
		box.add_child(_rule())
		for x in other.slice(0, 2):
			box.add_child(_article(x, 18, 15))
		line.add_child(Kit.wide(box))
	if line.get_child_count() > 0:
		c.add_child(line)
	return c

func _article(a: Dictionary, size: int, text: int) -> Control:
	var c := Kit.col(3)
	c.add_child(_ink("%s · %s" % [a.outlet, Kit.t("section." + str(a.section))], 13, Look.serif_italic, LINKS))
	c.add_child(_ink(a.title, size, Look.serif_bold))
	c.add_child(RichCard.create(str(a.get("rich", a.body)), text, _dark(), Look.serif, LINKS))
	for x: Dictionary in a.get("alike", []):
		if str(x.body) != "" and not str(x.body).begins_with("event."):
			c.add_child(RichCard.create(str(x.body), text, _dark(), Look.serif, LINKS))
	if a.get("opinion") != null:
		c.add_child(_ink(Kit.t("press.opinion", {"text": str(a.opinion)}), text, Look.serif_italic, _dark().lerp(_sheet(), 0.25)))
	var who: Array = a.get("who", [])
	if not who.is_empty():
		c.add_child(RichCard.create(" · ".join(who.map(func(x: Dictionary) -> String: return "[[%s|%s]] – %s" % [x.id, x.name, x.line])), 13, _dark().lerp(_sheet(), 0.35), Look.serif_italic, LINKS))
	if a.get("by_model", false):
		c.add_child(_ink(Kit.t("minds.mark"), 13, Look.serif_italic, _dark().lerp(_sheet(), 0.35)))
	if a.author != null:
		var by := _tool(a.author, func() -> void: Game.open_panel.emit("entity", {"id": a.journalist}))
		by.add_theme_font_override("font", Look.serif_italic)
		by.add_theme_font_size_override("font_size", 14)
		c.add_child(by)
	return c
