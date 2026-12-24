class_name LineChart
extends Control

var series := {}
var start := 0
var percent := false
var zero := false
const COLORS := [Color("284f6b"), Color("a8701a"), Color("3f6b36"), Color("9e3524"), Color("6b4f86")]
var _mouse := -1.0
var spark := false

func _init() -> void:
	custom_minimum_size = Vector2(200, 170)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func show_series(data: Dictionary, first_month: int, as_percent := false, from_zero := false) -> void:
	series = data
	start = first_month
	percent = as_percent
	zero = from_zero
	queue_redraw()

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		_mouse = e.position.x
		queue_redraw()

func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT:
		_mouse = -1.0
		queue_redraw()

func _label(v: float) -> String:
	if percent:
		return I18n.percent(v, 1)
	return I18n.num(v, 2 if absf(v) < 10 else 0)

func _draw() -> void:
	var lo := INF
	var hi := -INF
	var n := 0
	for k in series:
		for v in series[k]:
			lo = minf(lo, v)
			hi = maxf(hi, v)
		n = maxi(n, series[k].size())
	if n == 0:
		return
	if zero:
		lo = minf(lo, 0)
	if hi - lo < 1e-6:
		hi += 0.005 if percent else 1.0
		lo -= 0.005 if percent else 1.0
	if spark:
		_spark(series.values()[0], lo, hi)
		return
	var pad := (hi - lo) * 0.08
	lo -= pad
	hi += pad
	var top := 8.0
	if series.size() > 1:
		var x := 4.0
		var c := 0
		for k in series:
			draw_line(Vector2(x, 9), Vector2(x + 14, 9), COLORS[c % COLORS.size()], 3.0)
			draw_string(Look.condensed, Vector2(x + 19, 14), str(k), HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Look.TEXT_DIM)
			x += 34 + Look.condensed.get_string_size(str(k), HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x
			c += 1
		top = 26.0
	var area := Rect2(4, top, size.x - 66, size.y - 22 - top)
	var f := Look.condensed
	for i in 4:
		var y := area.position.y + area.size.y * i / 3.0
		draw_line(Vector2(area.position.x, y), Vector2(area.end.x, y), Color(Look.RULE, 0.6), 1)
		draw_string(f, Vector2(area.end.x + 8, y + 5), _label(hi - (hi - lo) * i / 3.0), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.TEXT_DIM)
	if lo < 0 and hi > 0:
		var y0 := area.end.y - area.size.y * (0 - lo) / (hi - lo)
		draw_line(Vector2(area.position.x, y0), Vector2(area.end.x, y0), Look.TEXT_DIM, 1)
	var step := area.size.x / maxf(n - 1, 1)
	var every := maxi(1, int(ceil(n / 12.0 / maxf(area.size.x / 60.0, 1.0)))) * 12
	for i in n:
		if (start + i) % every == 0:
			draw_string(f, Vector2(area.position.x + i * step, size.y - 4), str((start + i) / 12), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.TEXT_DIM)
	var c := 0
	for k in series:
		var pts := PackedVector2Array()
		var vals: Array = series[k]
		for i in vals.size():
			pts.append(Vector2(area.position.x + i * step, area.end.y - area.size.y * (vals[i] - lo) / (hi - lo)))
		if pts.size() > 1:
			draw_polyline(pts, COLORS[c % COLORS.size()], 2.0, true)
		elif pts.size() == 1:
			draw_circle(pts[0], 3, COLORS[c % COLORS.size()])
		c += 1
	if _mouse >= area.position.x and _mouse <= area.end.x:
		var i := clampi(roundi((_mouse - area.position.x) / step), 0, n - 1)
		var x := area.position.x + i * step
		draw_line(Vector2(x, area.position.y), Vector2(x, area.end.y), Look.TEXT_DIM, 1)
		var lines: Array[String] = [I18n.date(start + i)]
		for k in series:
			if i < series[k].size():
				lines.append((_name(str(k)) + ": " if series.size() > 1 else "") + _label(series[k][i]))
		var w := 0.0
		for l in lines:
			w = maxf(w, f.get_string_size(l, HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x)
		var at := Vector2(minf(x + 10, size.x - w - 20), area.position.y + 4)
		draw_rect(Rect2(at, Vector2(w + 16, lines.size() * 18 + 8)), Color(Look.CARD, 0.95))
		for j in lines.size():
			draw_string(f, at + Vector2(8, 18 + j * 18), lines[j], HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Look.TEXT if j == 0 else COLORS[(j - 1) % COLORS.size()])

func _name(k: String) -> String:
	return Kit.t("metric." + k) if I18n.has("metric." + k) else k

func _spark(vals: Array, lo: float, hi: float) -> void:
	var area := Rect2(1, 4, size.x - 2, size.y - 8)
	var pts := PackedVector2Array()
	for i in vals.size():
		pts.append(Vector2(area.position.x + area.size.x * i / maxf(vals.size() - 1, 1), area.end.y - area.size.y * (vals[i] - lo) / (hi - lo)))
	draw_line(Vector2(area.position.x, size.y - 1), Vector2(area.end.x, size.y - 1), Color(Look.RULE, 0.6), 1)
	draw_polyline(pts, COLORS[0], 1.5, true)
	draw_circle(pts[-1], 3, COLORS[0])
