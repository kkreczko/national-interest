class_name Ranking
extends VBoxContainer

const PACE := 4.0
const ROW := 27.0
const NAME := 176.0
const HOLD := 0.4
var items: Array = []
var start := 0
var say := Callable()
var at := 0.0
var _rows := Control.new()
var _slide := HSlider.new()
var _date: Label
var _go: Button
var _runs := false
var _low := 0.0
var _high := 0.0

static func of(list: Array, from: int, words: Callable) -> Ranking:
	var r := Ranking.new()
	r.items = list
	r.start = from
	r.say = words
	r.add_theme_constant_override("separation", 10)
	r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r._build()
	r.show_month(r._long())
	return r

func _long() -> float:
	return float(items[0].values.size() - 1)

func _build() -> void:
	for x: Dictionary in items:
		for v: float in x.values:
			_low = minf(_low, v)
			_high = maxf(_high, v)
	_high = maxf(_high, _low + 1e-9)
	_date = Kit.text("", 20, Look.TEXT, Look.ui_bold)
	_date.custom_minimum_size.x = 168
	_go = Cards.skip(Kit.button(Kit.t("shell.ahead.play"), _press))
	_go.custom_minimum_size.x = 104
	_slide.max_value = _long()
	_slide.step = 0.01
	_slide.scrollable = false
	_slide.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_slide.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_slide.focus_mode = Control.FOCUS_NONE
	_slide.value_changed.connect(show_month)
	_slide.drag_started.connect(_stop)
	add_child(Kit.row([Cards.skip(_date), _go, _slide], 14))
	_rows.custom_minimum_size = Vector2(320, items.size() * ROW)
	_rows.mouse_filter = Control.MOUSE_FILTER_PASS
	_rows.draw.connect(_paint)
	add_child(Cards.skip(_rows))
	set_process(false)

func _orders(month: int) -> Dictionary:
	var order: Array = range(items.size())
	order.sort_custom(func(a: int, b: int) -> bool: return items[a].values[month] > items[b].values[month])
	var out := {}
	for i in order.size():
		out[order[i]] = i
	return out

func show_month(v: float) -> void:
	at = clampf(v, 0.0, _long())
	_slide.set_value_no_signal(at)
	_date.text = Poster.capital(I18n.date(start + int(floorf(at + 0.001))))
	_rows.queue_redraw()

func _paint() -> void:
	var a := int(floorf(at + 0.001))
	var b := mini(a + 1, int(_long()))
	var t := clampf(at - a, 0.0, 1.0)
	var from := _orders(a)
	var to := _orders(b)
	var places := 0.0
	var figures := 0.0
	for x: Dictionary in items:
		places = maxf(places, Look.ui_bold.get_string_size(str(int(x.places.max())) + ".", HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 10.0)
		for v: float in [x.values.min(), x.values.max()]:
			figures = maxf(figures, Look.condensed_bold.get_string_size(say.call(v), HORIZONTAL_ALIGNMENT_LEFT, -1, 16).x + 14.0)
	var left := places + NAME
	var wide := _rows.size.x - left - figures
	var zero := left + wide * inverse_lerp(_low, _high, 0.0)
	var layers: Array = range(items.size())
	layers.sort_custom(func(p: int, q: int) -> bool: return to[p] - from[p] > to[q] - from[q])
	for i: int in layers:
		var x: Dictionary = items[i]
		var y := lerpf(from[i], to[i], smoothstep(HOLD, 1.0, t)) * ROW
		if from[i] != to[i]:
			_rows.draw_rect(Rect2(0, y, _rows.size.x, ROW), Look.NIGHT)
		var v := lerpf(x.values[a], x.values[b], t)
		var main: bool = x.main
		var ink := Look.TEXT if main else Look.TEXT_DIM
		var font: Font = Look.ui_bold if main else Look.ui
		Drawn.put(_rows, font, Vector2(0, y + 18.0), str(int(x.places[a])) + ".", HORIZONTAL_ALIGNMENT_RIGHT, places - 10.0, 13, ink)
		Drawn.put(_rows, font, Vector2(places, y + 18.0), x.name, HORIZONTAL_ALIGNMENT_LEFT, NAME - 8.0, 15, ink)
		_rows.draw_rect(Rect2(left, y + 6.0, wide, 14), Look.NIGHT_RULE)
		var end := left + wide * inverse_lerp(_low, _high, v)
		_rows.draw_rect(Rect2(minf(zero, end), y + 6.0, absf(end - zero), 14), Look.TEXT if main else Book.ink("record").darkened(0.35))
		Drawn.put(_rows, Look.condensed_bold, Vector2(left + wide, y + 19.0), say.call(v), HORIZONTAL_ALIGNMENT_RIGHT, figures, 16, ink)
	_rows.draw_rect(Rect2(roundf(zero) - 1.0, 2.0, 2, _rows.size.y - 4.0), Look.TEXT)

func _press() -> void:
	if _runs:
		_stop()
		return
	if at >= _long() - 0.01:
		show_month(0.0)
	_runs = true
	_go.text = Kit.t("shell.ahead.stop")
	set_process(true)

func _stop() -> void:
	_runs = false
	_go.text = Kit.t("shell.ahead.play")
	set_process(false)

func _process(delta: float) -> void:
	show_month(at + delta * maxf(PACE, _long() / 15.0))
	if at >= _long() - 0.001:
		_stop()

func still(on: bool) -> void:
	_go.visible = not on
	_slide.visible = not on

func table() -> Array:
	var out: Array = [[Kit.t("shell.export.month")] + items.map(func(x: Dictionary) -> String: return x.name)]
	for i in int(_long()) + 1:
		out.append([Export.month(start + i)] + items.map(func(x: Dictionary) -> float: return x.values[i]))
	return out
