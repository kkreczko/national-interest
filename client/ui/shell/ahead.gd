class_name Ahead
extends VBoxContainer

const PACE := 5.0
var list: Array = []
var tones: Array = []
var at := 0.0
var _chart: Ages
var _slide := HSlider.new()
var _go: Button
var _year: Label
var _said: Array = []
var _bar: ScaleBar
var _runs := false

static func of(forecast: Array, ink: Color, from := 0.0) -> Ahead:
	var a := Ahead.new()
	a.list = forecast
	a.tones = [Look.TEXT, ink, Look.TEXT_DIM]
	a.add_theme_constant_override("separation", 10)
	a.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	a._build()
	a.show_year(from)
	return a

static func fits(forecast: Array) -> bool:
	return forecast.size() > 1 and forecast.all(func(x: Dictionary) -> bool: return x.get("pyramid") is Array)

func _long() -> float:
	return float(int(list.back().year) - int(list[0].year))

func _build() -> void:
	var top := 0.0
	for x: Dictionary in list:
		for b: Array in x.pyramid:
			top = maxf(top, maxf(b[0], b[1]))
	_year = Kit.text("", Look.scale("lead", 36), Look.TEXT, Look.hero)
	_year.custom_minimum_size.x = 104
	_go = Cards.skip(Kit.button(Kit.t("shell.ahead.play"), _press))
	_go.custom_minimum_size.x = 104
	_go.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_slide.max_value = _long()
	_slide.step = 0.01
	_slide.scrollable = false
	_slide.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_slide.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_slide.focus_mode = Control.FOCUS_NONE
	_slide.value_changed.connect(func(v: float) -> void: show_year(v))
	_slide.drag_started.connect(_stop)
	add_child(Kit.row([Cards.attach(_year, "age_forecast"), _go, _slide], 14))
	var legend := Kit.flow([], 18)
	for k in 3:
		var box := ColorRect.new()
		box.color = tones[k]
		box.custom_minimum_size = Vector2(12, 12)
		box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var words := Kit.text("", 14)
		_said.append(words)
		legend.add_child(Cards.attach(Kit.row([box, words], 7), "age_forecast"))
	_bar = ScaleBar.of([], 1.0, [], 14.0)
	add_child(Cards.attach(_bar, "age_forecast"))
	add_child(legend)
	add_child(Kit.row([Kit.wide(Kit.text(Kit.t("shell.ahead.men"), 14, Look.TEXT, Look.ui_bold)), Kit.text(Kit.t("shell.ahead.women"), 14, Look.TEXT, Look.ui_bold)]))
	_chart = Ages.of(list[0].pyramid, top, tones)
	add_child(Cards.attach(_chart, "age_forecast"))
	var facts: Array = []
	for k: String in ["people", "median", "old"]:
		var f := Kit.text("", 22, Look.TEXT, Look.ui_bold)
		_said.append(f)
		var c := Kit.col(-1)
		c.add_child(f)
		c.add_child(Kit.para(Kit.t("shell.ahead." + k), 13, Look.TEXT_DIM))
		facts.append(Cards.attach(c, "age_forecast"))
	add_child(Poster.facts(facts, 3))
	set_process(false)

func show_year(v: float) -> void:
	at = clampf(v, 0.0, _long())
	_slide.set_value_no_signal(at)
	var i := 0
	while i < list.size() - 2 and float(list[i + 1].year) - float(list[0].year) <= at:
		i += 1
	var a: Dictionary = list[i]
	var b: Dictionary = list[i + 1]
	var t := (at + float(list[0].year) - float(a.year)) / maxf(float(b.year) - float(a.year), 1.0)
	var bands := Ages.between(a.pyramid, b.pyramid, t)
	_chart.turn(bands)
	var part := [0.0, 0.0, 0.0]
	for k in bands.size():
		part[Ages.group(k)] += bands[k][0] + bands[k][1]
	var all: float = maxf(part[0] + part[1] + part[2], 1e-9)
	_year.text = str(int(list[0].year) + int(floorf(at + 0.001)))
	_bar.parts = range(3).map(func(k: int) -> Array: return [part[k] / all, tones[k]])
	_bar.queue_redraw()
	for k in 3:
		_said[k].text = "%s: %s" % [Kit.t("shell.ahead.part.%d" % k), I18n.percent(part[k] / all, 0)]
	_said[3].text = Poster.short(lerpf(a.people, b.people, t))
	_said[4].text = I18n.num(lerpf(a.median, b.median, t), 1)
	_said[5].text = I18n.num(part[2] / maxf(part[1], 1e-9) * 100.0, 0)

func _press() -> void:
	if _runs:
		_stop()
		return
	if at >= _long() - 0.01:
		show_year(0.0)
	_runs = true
	_go.text = Kit.t("shell.ahead.stop")
	set_process(true)

func _stop() -> void:
	_runs = false
	_go.text = Kit.t("shell.ahead.play")
	set_process(false)

func _process(delta: float) -> void:
	show_year(at + delta * PACE)
	if at >= _long() - 0.001:
		_stop()
