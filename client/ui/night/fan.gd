class_name NightFan
extends Control

const FOOT := 40.0
const LEFT := 46.0
const RIGHT := 96.0
const APART := 17.0
const CLEAR := 9.0
var night: NightBook
var at := 0.0
var shown: Array = []
var _top := 1.0
var _foot := 0.0
var _over := -1.0

static func make(book: NightBook, tall := 320.0, whole := false) -> NightFan:
	var f := NightFan.new()
	f.night = book
	f.at = book.last() if whole else 0.0
	f.custom_minimum_size = Vector2(300, tall)
	f.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	f.mouse_filter = Control.MOUSE_FILTER_PASS
	f._range()
	f.mouse_exited.connect(func() -> void:
		f._over = -1.0
		f.queue_redraw())
	return f

func _value(ahead: Dictionary, i: int) -> Array:
	return ahead.votes[i] if night.chief else ahead.seats[i]

func _range() -> void:
	shown = []
	var most := 0.0
	var least := 1.0
	for i: int in night.order:
		var high := 0.0
		var low := 1.0
		for f: Dictionary in night.frames:
			if f.ahead != null:
				high = maxf(high, _value(f.ahead, i)[2])
				low = minf(low, _value(f.ahead, i)[0])
		if high >= (0.04 if night.chief else maxf(2.0, float(night.g.seats_total) * 0.012)):
			shown.append(i)
			most = maxf(most, high)
			least = minf(least, low)
	_top = maxf(most, 0.5 if night.chief else float(night.g.majority)) * 1.06
	if night.chief:
		_top = ceilf(maxf(most, 0.5) * 20.0) / 20.0
		_foot = floorf(minf(least, 0.5) * 20.0) / 20.0

func _x(share: float) -> float:
	return lerpf(LEFT, size.x - RIGHT, clampf(share, 0.0, 1.0))

func _y(v: float) -> float:
	return lerpf(size.y - FOOT, 8.0, (v - _foot) / (_top - _foot))

func _say(v: float) -> String:
	return I18n.percent(v, 1) if night.chief else I18n.num(roundf(v), 0)

func _draw() -> void:
	var step := Lines.round_step(_top - _foot, 5)
	var v := _foot
	while v <= _top + 1e-6:
		draw_rect(Rect2(LEFT, roundf(_y(v)), size.x - RIGHT - LEFT, 2.0 if v == _foot else 1.0), Look.TEXT if v == _foot else Look.NIGHT_RULE)
		Drawn.put(self, Look.ui, Vector2(0, _y(v) + 4.5), I18n.percent(v, 0) if night.chief else I18n.num(v, 0), HORIZONTAL_ALIGNMENT_RIGHT, LEFT - 8.0, 13, Look.TEXT_DIM)
		v += step
	for i in 5:
		var q := i / 4.0
		draw_rect(Rect2(roundf(_x(q)), size.y - FOOT + 1.0, 1, 5), Look.TEXT_DIM)
		var t := _moment(q)
		Drawn.put(self, Look.ui_medium, Vector2(_x(q) - 60.0, size.y - FOOT + 20.0), I18n.percent(q, 0), HORIZONTAL_ALIGNMENT_CENTER, 120, 13, Look.TEXT)
		Drawn.put(self, Look.ui, Vector2(_x(q) - 60.0, size.y - FOOT + 35.0), NightBook.clock(night.hour(t)), HORIZONTAL_ALIGNMENT_CENTER, 120, 13, Look.TEXT_DIM)
	var ends: Array = []
	for i: int in shown:
		var tone := night.tone(i)
		var high := PackedVector2Array()
		var low := PackedVector2Array()
		var mid := PackedVector2Array()
		for k in night.frames.size():
			if k > at:
				break
			var f: Dictionary = night.frames[k]
			if f.ahead != null:
				_put(high, low, mid, float(f.counted), _value(f.ahead, i))
		var now := night.ahead(at)
		if now.is_empty():
			continue
		if at < night.last():
			_put(high, low, mid, night.counted(at), _value(now, i))
		if mid.size() > 1 and mid[-1].x - mid[0].x > 1.0:
			for k in mid.size() - 1:
				if mid[k + 1].x - mid[k].x > 0.05:
					draw_colored_polygon(PackedVector2Array([high[k], high[k + 1] + Vector2(0, 0.01), low[k + 1] + Vector2(0, 0.6), low[k] + Vector2(0, 0.6)]), Color(tone, 0.26))
			draw_polyline(mid, tone, 3.0, true)
		elif not mid.is_empty():
			draw_line(high[-1], low[-1] + Vector2(0, 1), Color(tone, 0.5), 7.0)
		if not mid.is_empty():
			draw_circle(mid[-1], 5.0, tone, true, -1, true)
			ends.append([mid[-1].y, mid[-1].x, "%s %s" % [night.short(i), _say(_value(now, i)[1])], tone])
	var goal := 0.5 if night.chief else float(night.g.majority)
	var y := roundf(_y(goal))
	var x := LEFT
	while x < size.x - RIGHT:
		draw_rect(Rect2(x, y - 1.0, 9, 2), Look.TEXT)
		x += 15.0
	var say := NightBook.words("line.half" if night.chief else "line.majority", {"n": int(night.g.majority)})
	draw_string_outline(Look.ui_medium, Vector2(LEFT + 8.0, y - 7.0), say, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, 5, Look.SHEET)
	draw_string(Look.ui_medium, Vector2(LEFT + 8.0, y - 7.0), say, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.TEXT)
	ends.sort_custom(func(a: Array, b: Array) -> bool: return a[0] < b[0])
	var next := -INF
	for e: Array in ends:
		next = maxf(e[0], next + APART)
		e.append(next)
	var room := size.y - FOOT - CLEAR
	for i in range(ends.size() - 1, -1, -1):
		ends[i][4] = minf(ends[i][4], room)
		room = ends[i][4] - APART
	for e: Array in ends:
		var spot := Vector2(e[1] + 11.0, e[4] + 5.0)
		draw_string_outline(Look.ui_bold, spot, e[2], HORIZONTAL_ALIGNMENT_LEFT, size.x - e[1] - 11.0, 15, 6, Look.SHEET)
		Drawn.put(self, Look.ui_bold, spot, e[2], HORIZONTAL_ALIGNMENT_LEFT, size.x - e[1] - 11.0, 15, e[3])
	if _over >= 0.0:
		_tell()

func _put(high: PackedVector2Array, low: PackedVector2Array, mid: PackedVector2Array, share: float, v: Array) -> void:
	high.append(Vector2(_x(share), _y(v[2])))
	mid.append(Vector2(_x(share), _y(v[1])))
	low.append(Vector2(_x(share), _y(v[0])))

func _moment(share: float) -> float:
	for i in night.frames.size() - 1:
		var a := float(night.frames[i].counted)
		var b := float(night.frames[i + 1].counted)
		if share <= b and b > a:
			return i + (share - a) / (b - a) if share >= a else float(i)
	return night.last()

func _tell() -> void:
	var t := minf(_moment(_over), at)
	var a := night.ahead(t)
	if a.is_empty():
		return
	var x := _x(night.counted(t))
	draw_rect(Rect2(x, 0, 1, size.y - FOOT), Look.TEXT)
	var rows: Array = [["%s, %s" % [NightBook.words("counted", {"n": I18n.percent(night.counted(t), 0)}), NightBook.clock(night.hour(t))], Look.TEXT]]
	for i: int in shown:
		var v := _value(a, i)
		rows.append(["%s  %s  (%s–%s)" % [night.short(i), _say(v[1]), _say(v[0]), _say(v[2])], night.tone(i)])
	var wide: float = rows.reduce(func(n: float, r: Array) -> float: return maxf(n, Look.ui_medium.get_string_size(r[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x), 0.0) + 20.0
	var box := Rect2(clampf(x + 10.0 if x + wide + 12.0 < size.x else x - wide - 10.0, 0.0, size.x - wide), 6.0, wide, rows.size() * 18.0 + 12.0)
	draw_rect(box, Look.PAPER)
	draw_rect(box, Look.RULE, false, 1.0)
	for i in rows.size():
		draw_string(Look.ui_medium, box.position + Vector2(10, 19 + i * 18), rows[i][0], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, rows[i][1])

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		_over = clampf((e.position.x - LEFT) / maxf(size.x - LEFT - RIGHT, 1.0), 0.0, 1.0)
		queue_redraw()

func table() -> Array:
	var out: Array = [[NightBook.words("table.counted"), NightBook.words("table.hour")]]
	for i: int in shown:
		for k: String in ["low", "middle", "high"]:
			out[0].append("%s, %s" % [night.parties[i].party.name, NightBook.words("table." + k)])
	for f: Dictionary in night.frames:
		if f.ahead == null:
			continue
		var row: Array = [float(f.counted), float(f.hour)]
		for i: int in shown:
			row.append_array(_value(f.ahead, i))
		out.append(row)
	return out
