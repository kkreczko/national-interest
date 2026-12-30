class_name Web
extends Control

const ROW := 58.0
const HEAD := 26.0
const FACE := 40.0
const SHARES := [0.0, 0.19, 0.34, 0.76]
const REACH := 0.27
const ROOT := 150.0
const THIN := 1.5
const WIDE := 9.0
const PARTS := 24
const GAP := 5.0
const BEND := 10.0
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
	w._order()
	w.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	w.mouse_filter = Control.MOUSE_FILTER_IGNORE
	w.custom_minimum_size = Vector2(640.0, HEAD + ROW * maxi(1, maxi(who.size(), press.size())))
	w._build()
	w.resized.connect(w._lay)
	return w

func _order() -> void:
	var weight := {}
	for i in people.size():
		for l: Dictionary in people[i].to:
			var a: Array = weight.get_or_add(int(l.paper), [0.0, 0])
			a[0] += i
			a[1] += 1
	var line: Array = range(papers.size())
	line.sort_custom(func(a: int, b: int) -> bool:
		var x: float = weight[a][0] / weight[a][1] if weight.has(a) else INF
		var y: float = weight[b][0] / weight[b][1] if weight.has(b) else INF
		return x < y if x != y else a < b)
	papers = line.map(func(i: int) -> Dictionary: return papers[i])
	for x: Dictionary in people:
		for l: Dictionary in x.to:
			l.paper = line.find(int(l.paper))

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

func _strand(from: Vector2, to: Vector2, wide: float, ink: Color) -> void:
	var line := PackedVector2Array()
	for k in PARTS + 1:
		var t := float(k) / PARTS
		line.append(Vector2(lerpf(from.x, to.x, t), lerpf(from.y, to.y, t * t * (3.0 - 2.0 * t))))
	draw_polyline(line, ink, wide, true)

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
	for t: Dictionary in _threads():
		_thread(t)

func _ports(list: Array, side: String, other: String, rows: int) -> void:
	for row in rows:
		var here: Array = list.filter(func(t: Dictionary) -> bool: return t[side] == row)
		here.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a[other] < b[other])
		var sum: float = here.reduce(func(n: float, t: Dictionary) -> float: return n + t.wide, 0.0)
		var gap := minf(GAP, maxf(ROW - 14.0 - sum, 0.0) / maxf(here.size() - 1, 1))
		var squeeze := minf(1.0, (ROW - 14.0) / maxf(sum, 1.0))
		var y := HEAD + _tall() * _row(row, rows) - (sum * squeeze + gap * (here.size() - 1)) * 0.5
		for t: Dictionary in here:
			t[side + "_y"] = y + t.wide * squeeze * 0.5
			y += t.wide * squeeze + gap

func _threads() -> Array:
	var list: Array = []
	for i in people.size():
		for l: Dictionary in people[i].to:
			list.append({"man": i, "paper": int(l.paper), "leak": l.leak, "wide": THIN + WIDE * float(l.doubt) if l.leak else THIN})
	_ports(list, "man", "paper", people.size())
	_ports(list, "paper", "man", papers.size())
	var turning: Array = list.filter(func(t: Dictionary) -> bool: return absf(t.man_y - t.paper_y) > 1.0)
	turning.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		var down: bool = a.paper_y > a.man_y
		if down != (b.paper_y > b.man_y):
			return not down
		return a.man_y > b.man_y if down else a.man_y < b.man_y)
	var from := _x(2) + size.x * REACH + 14.0
	var room := _x(3) - 20.0 - from
	var sum: float = turning.reduce(func(n: float, t: Dictionary) -> float: return n + t.wide, 0.0)
	var gap := maxf(room - sum, 0.0) / maxf(turning.size() + 1, 1)
	var squeeze := minf(1.0, room / maxf(sum, 1.0))
	var x := from + gap
	for t: Dictionary in turning:
		t.lane = x + t.wide * squeeze * 0.5
		x += t.wide * squeeze + gap
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return not a.leak and b.leak)
	return list

func _thread(t: Dictionary) -> void:
	var a := Vector2(_x(2) + size.x * REACH + 4.0, t.man_y)
	var b := Vector2(_x(3) - 6.0, t.paper_y)
	var line := PackedVector2Array([a])
	if t.has("lane"):
		var way := signf(b.y - a.y)
		var bow := minf(BEND, absf(b.y - a.y) * 0.5)
		for turn: Array in [[Vector2(t.lane, a.y), Vector2(-1.0, 0.0), Vector2(0.0, way)], [Vector2(t.lane, b.y), Vector2(0.0, -way), Vector2(1.0, 0.0)]]:
			var p: Vector2 = turn[0] + turn[1] * bow
			var q: Vector2 = turn[0] + turn[2] * bow
			for k in 7:
				line.append(p.lerp(turn[0], k / 6.0).lerp(turn[0].lerp(q, k / 6.0), k / 6.0))
	line.append(b)
	if t.leak:
		draw_polyline(line, Look.SHEET, t.wide + 4.0, true)
		draw_polyline(line, Look.fill(Look.RED), t.wide, true)
		return
	for k in line.size() - 1:
		if line[k].distance_to(line[k + 1]) > 0.1:
			draw_dashed_line(line[k], line[k + 1], Look.TEXT_DIM, t.wide, 4.0, true, true)

func table() -> Array:
	var out: Array = [[Kit.t("shell.web.knew"), Kit.t("shell.web.version"), Kit.t("shell.web.press"), Kit.t("ui.suspicion")]]
	for x: Dictionary in people:
		var letter: String = str(bands[int(x.band)].letter) if bands.size() > 1 else ""
		if x.to.is_empty():
			out.append([str(x.name), letter, "", x.get("doubt", "")])
		for l: Dictionary in x.to:
			out.append([str(x.name), letter, str(papers[int(l.paper)].name), float(l.doubt) if l.leak else ""])
	return out
