class_name Web
extends Control

const ROW := 58.0
const HEAD := 26.0
const FACE := 40.0
const SHARES := [0.0, 0.19, 0.34, 0.76]
const REACH := 0.3
const ROOT := 150.0
const THIN := 1.5
const WIDE := 9.0
const PARTS := 24
var root := ""
var bands: Array = []
var people: Array = []
var papers: Array = []
var _labels: Array = []

static func of(what: String, versions: Array, who: Array, press: Array) -> Web:
	var w := Web.new()
	w.root = what
	w.bands = versions
	w.people = who
	w.papers = press
	w.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	w.mouse_filter = Control.MOUSE_FILTER_IGNORE
	w.custom_minimum_size = Vector2(640.0, HEAD + ROW * maxi(1, maxi(who.size(), press.size())))
	w._build()
	w.resized.connect(w._lay)
	return w

func _build() -> void:
	_hold(Cards.skip(Kit.para(root, 15, Look.TEXT, Look.ui_bold)), 0, 0.5, ROOT)
	for i in people.size():
		var x: Dictionary = people[i]
		var words := Kit.col(-1)
		words.add_child(Kit.entity(x.ref, str(x.name), 15))
		var line := Kit.text(str(x.about), 12, Look.RED if x.hot else Look.TEXT_DIM)
		line.clip_text = true
		line.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		words.add_child(Cards.skip(line))
		words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		_hold(Kit.row([Posts.token(x.who, FACE), Kit.wide(words)], 8), 2, _row(i, people.size()), 0.0)
	for i in papers.size():
		var x: Dictionary = papers[i]
		var words := Kit.col(-1)
		words.add_child(Kit.entity(x.ref, str(x.name), 15))
		if str(x.by) != "":
			words.add_child(Kit.entity(x.by, str(x.by_name), 12))
		_hold(words, 3, _row(i, papers.size()), 0.0)

func _hold(c: Control, column: int, row: float, wide: float) -> void:
	add_child(c)
	_labels.append([c, column, row, wide])
	c.minimum_size_changed.connect(func() -> void: _lay.call_deferred())

func _row(i: int, n: int) -> float:
	return (i + 0.5) / maxf(n, 1.0)

func _tall() -> float:
	return size.y - HEAD

func _x(column: int) -> float:
	return size.x * float(SHARES[column])

func _lay() -> void:
	for l: Array in _labels:
		var c: Control = l[0]
		var column: int = l[1]
		var wide := (_x(2) - _x(0)) * 0.5 if column == 0 else size.x * REACH if column == 2 else size.x - _x(3)
		c.size = Vector2(minf(wide, l[3]) if l[3] > 0.0 else wide, c.get_combined_minimum_size().y)
		c.position = Vector2(_x(column), HEAD + _tall() * float(l[2]) - c.size.y * 0.5)
	queue_redraw()

func _band(b: int) -> float:
	var at: Array = range(people.size()).filter(func(i: int) -> bool: return int(people[i].band) == b)
	return HEAD + _tall() * (at.reduce(func(n: float, i: int) -> float: return n + _row(i, people.size()), 0.0) / maxf(at.size(), 1.0))

func _strand(from: Vector2, to: Vector2, wide: float, ink: Color, dashed := false) -> void:
	var line := PackedVector2Array()
	for k in PARTS + 1:
		var t := float(k) / PARTS
		line.append(Vector2(lerpf(from.x, to.x, t), lerpf(from.y, to.y, t * t * (3.0 - 2.0 * t))))
	if not dashed:
		draw_polyline(line, ink, wide, true)
		return
	for k in range(0, PARTS, 2):
		draw_line(line[k], line[k + 1], ink, wide, true)

func _draw() -> void:
	var red: Color = Look.fill(Look.RED)
	var titles := [Kit.t("shell.web.matter"), Kit.t("shell.web.version") if bands.size() > 1 else "", Kit.t("shell.web.knew"), Kit.t("shell.web.press") if not papers.is_empty() else ""]
	for i in 4:
		draw_string(Look.ui, Vector2(_x(i), 13.0), titles[i], HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
	var start := Vector2(minf(ROOT, (_x(2) - _x(0)) * 0.5) + 6.0, HEAD + _tall() * 0.5)
	for b in bands.size():
		var knot := Vector2(_x(1) + 34.0, _band(b))
		var out: bool = bands[b].out
		_strand(start, knot, 3.0 if out else THIN, red if out else Look.RULE)
		for i in people.size():
			if int(people[i].band) == b:
				_strand(knot, Vector2(_x(2) - 5.0, HEAD + _tall() * _row(i, people.size())), 3.0 if out else THIN, red if out else Look.RULE)
		if bands.size() > 1:
			draw_circle(knot, 11.0, red if out else Look.SHEET)
			draw_circle(knot, 11.0, red if out else Look.TEXT_DIM, false, 1.5, true)
			var letter := str(bands[b].letter)
			draw_string(Look.ui_bold, knot + Vector2(-11.0, 5.0), letter, HORIZONTAL_ALIGNMENT_CENTER, 22.0, 13, Look.SHEET if out else Look.TEXT)
	for i in people.size():
		for l: Dictionary in people[i].to:
			var to := Vector2(_x(3) - 6.0, HEAD + _tall() * _row(int(l.paper), papers.size()))
			var from := Vector2(_x(2) + size.x * REACH + 8.0, HEAD + _tall() * _row(i, people.size()))
			_strand(from, to, THIN + WIDE * float(l.doubt) if l.leak else THIN, red if l.leak else Look.TEXT_DIM, not l.leak)

func table() -> Array:
	var out: Array = [[Kit.t("shell.web.knew"), Kit.t("shell.web.version"), Kit.t("shell.web.press"), Kit.t("ui.suspicion")]]
	for x: Dictionary in people:
		var letter: String = str(bands[int(x.band)].letter) if bands.size() > 1 else ""
		if x.to.is_empty():
			out.append([str(x.name), letter, "", x.get("doubt", "")])
		for l: Dictionary in x.to:
			out.append([str(x.name), letter, str(papers[int(l.paper)].name), float(l.doubt) if l.leak else ""])
	return out
