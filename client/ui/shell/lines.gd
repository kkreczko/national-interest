class_name Lines
extends Control

const FOOT := 20.0
const BAND := 22.0
const APART := 16.0
const TALL := 180.0
const SMALL := 64.0
var series: Array = []
var start := 0
var zero := true
var small := false
var say := Callable()
var events: Array = []
var _low := 0.0
var _high := 1.0
var _right := 60.0
var _left := 0.0
var _at := -1

static func of(list: Array, from: int, words: Callable, from_zero := true, tall := TALL, marks: Array = []) -> Lines:
	var l := Lines.new()
	l.series = list
	l.start = from
	l.say = words
	l.zero = from_zero
	l.small = tall < 100.0
	l.events = marks
	l.custom_minimum_size = Vector2(200, tall)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	l._range()
	l.mouse_exited.connect(func() -> void:
		l._at = -1
		l.queue_redraw())
	return l

func _long() -> int:
	return series.reduce(func(n: int, s: Dictionary) -> int: return maxi(n, s.values.size()), 0)

func _range() -> void:
	var low := INF
	var high := -INF
	for s: Dictionary in series:
		for v: Variant in s.values:
			if v != null:
				low = minf(low, float(v))
				high = maxf(high, float(v))
	if low > high:
		return
	if zero:
		low = minf(low, 0.0)
		high = maxf(high, 0.0)
	var room := maxf(high - low, maxf(absf(high), 1e-6) * 0.04)
	_low = low if zero and low == 0.0 else low - room * 0.08
	_high = high + room * 0.08

func within(low: float, high: float) -> void:
	var room := maxf(high - low, 1e-6)
	_low = (minf(low, 0.0) if zero else low) - room * 0.04
	_high = (maxf(high, 0.0) if zero else high) + room * 0.04

func _end(s: Dictionary) -> String:
	if s.get("mute", false):
		return ""
	var v: Variant = s.values.back()
	return ("" if str(s.get("name", "")) == "" else str(s.name) + " ") + (say.call(v) if v != null else "")

func _band() -> float:
	return 0.0 if events.is_empty() else BAND

func _y(v: float) -> float:
	return lerpf(size.y - (0.0 if small else FOOT) - 3.0 - _band(), 4.0, (v - _low) / maxf(_high - _low, 1e-9))

func _x(i: int) -> float:
	return lerpf(_left, size.x - _right, float(i) / maxf(_long() - 1, 1))

static func round_step(room: float, most: int) -> float:
	var x := room / most
	var ten := pow(10.0, floorf(log(maxf(x, 1e-12)) / log(10.0)))
	for k: float in [1.0, 2.0, 5.0, 10.0]:
		if k * ten >= x:
			return k * ten
	return ten * 10.0

func _draw() -> void:
	var long := _long()
	if long < 2:
		return
	_right = 14.0
	for s: Dictionary in series:
		_right = maxf(_right, Look.ui_bold.get_string_size(_end(s), HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 14.0)
	_right = minf(_right, size.x * 0.4) if series.any(func(s: Dictionary) -> bool: return not s.get("mute", false)) else 12.0
	var floor_y := size.y - (0.0 if small else FOOT) - 3.0
	_left = 0.0
	if not small:
		var step := round_step(_high - _low, 4)
		var t := ceilf(_low / step) * step
		while t <= _high:
			_left = maxf(_left, Look.ui.get_string_size(say.call(t), HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x + 10.0)
			t += step
		var v := ceilf(_low / step) * step
		var told := ""
		while v <= _high:
			if say.call(v) == told:
				v += step
				continue
			told = say.call(v)
			var y := roundf(_y(v))
			if absf(v) > step * 0.01:
				draw_rect(Rect2(_left, y, size.x - _right - _left, 1), Look.NIGHT_RULE)
			Drawn.put(self, Look.ui, Vector2(0, y + 4.5), say.call(v), HORIZONTAL_ALIGNMENT_RIGHT, _left - 8.0, 12, Look.TEXT_DIM)
			v += step
		var apart := 12 if long <= 120 else 60
		if not range(start, start + long).any(func(m: int) -> bool: return m % apart == 0):
			draw_string(Look.ui, Vector2(_left, size.y - 3.0), I18n.date(start), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
		for i in long:
			var date := start + i
			var year := date % 12 == 0
			if year or long <= 36:
				draw_rect(Rect2(roundf(_x(i)), floor_y + 1.0, 1, 6 if year else 3), Look.TEXT_DIM)
			if date % apart == 0:
				var words := str(date / 12)
				var most := size.x - Look.ui.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x
				draw_string(Look.ui, Vector2(minf(_x(i) + 3.0, most), size.y - 3.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Look.TEXT_DIM)
	draw_rect(Rect2(_left, roundf(_y(clampf(0.0, _low, _high))) if _low <= 0.0 and _high >= 0.0 else floor_y - _band(), size.x - _right - _left, 1.5 if small else 2.0), Look.RULE if small else Look.TEXT)
	for e: Dictionary in events:
		var i := int(e.date) - start
		if i >= 0 and i < long:
			draw_rect(Rect2(roundf(_x(i)), 4.0, 1, floor_y - BAND - 4.0), Look.RULE)
			Sign.put(self, str(e.sign), Vector2(_x(i) - 8.0, floor_y - 18.0), 16.0, Look.TEXT)
	var order := series.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return not a.get("main", false) and b.get("main", false))
	for s: Dictionary in order:
		var main: bool = s.get("main", false)
		var run := PackedVector2Array()
		for i in s.values.size() + 1:
			if i < s.values.size() and s.values[i] != null:
				run.append(Vector2(_x(i), _y(float(s.values[i]))))
			else:
				if run.size() > 1:
					draw_polyline(run, s.tone, 3.0 if main else 1.5, true)
				run = PackedVector2Array()
	_names()
	if _at >= 0:
		_tell(long)

func _names() -> void:
	var ends: Array = []
	for s: Dictionary in series:
		var last: Variant = s.values.back()
		if last != null and not s.get("mute", false):
			ends.append([_y(float(last)), _end(s), s.tone, s.get("main", false)])
	ends.sort_custom(func(a: Array, b: Array) -> bool: return a[0] < b[0])
	var y := -INF
	var places: Array = []
	for e: Array in ends:
		y = maxf(e[0], y + APART)
		places.append(y)
	var over: float = maxf(0.0, y - (size.y - (0.0 if small else FOOT) - 2.0)) if not places.is_empty() else 0.0
	for k in ends.size():
		var e: Array = ends[k]
		var at: float = places[k] - over
		var x := size.x - _right
		if absf(at - e[0]) > 1.0:
			draw_line(Vector2(x + 1.0, e[0]), Vector2(x + 9.0, at), Look.RULE, 1.0, true)
		Drawn.put(self, Look.ui_bold if e[3] else Look.ui, Vector2(x + 11.0, at + 4.5), e[1], HORIZONTAL_ALIGNMENT_LEFT, _right - 11.0, 13, e[2])

func _tell(long: int) -> void:
	var x := roundf(_x(_at))
	draw_rect(Rect2(x, 0, 1, size.y - (0.0 if small else FOOT)), Look.TEXT)
	var words := PackedStringArray([I18n.date(start + _at)])
	for s: Dictionary in series:
		if _at < s.values.size() and s.values[_at] != null:
			words.append((str(s.name) + " " if str(s.get("name", "")) != "" else "") + str(say.call(s.values[_at])))
	var line := "   ".join(words)
	var w := Look.ui_medium.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 16.0
	var left := clampf(x - w * 0.5, 0.0, maxf(size.x - w, 0.0))
	draw_rect(Rect2(left, 0, w, 22), Look.TEXT)
	draw_string(Look.ui_medium, Vector2(left + 8.0, 16), line, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.OVER)

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var i := clampi(roundi((e.position.x - _left) / maxf(size.x - _right - _left, 1.0) * (_long() - 1)), 0, _long() - 1)
		if i != _at:
			_at = i
			queue_redraw()

func table() -> Array:
	var out: Array = [[Kit.t("shell.export.month")] + series.map(func(s: Dictionary) -> String: return str(s.get("name", Kit.t("shell.export.value"))))]
	var one := series.size() == 1
	if one:
		out[0].append(Kit.t("shell.export.shown"))
	for i in _long():
		var row: Array = [Export.month(start + i)] + series.map(func(s: Dictionary) -> Variant: return s.values[i] if i < s.values.size() else null)
		if one:
			row.append(str(say.call(row[1])) if row[1] != null else null)
		out.append(row)
	return out
