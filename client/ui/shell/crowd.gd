class_name Crowd
extends Control

const BANDS := 9
const LABEL := 62.0
var ages: Array = []
var sexes: Array = []
var median := 0.0
var unit := 200.0
var tall := 32.0
var gap := 4.0

static func of(p: Dictionary) -> Crowd:
	var c := Crowd.new()
	c.ages = p.ages
	c.sexes = p.pyramid
	c.median = float(p.median)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.custom_minimum_size = Vector2(420, BANDS * (c.tall + c.gap) + 4)
	return c

func _ready() -> void:
	resized.connect(_measure)
	_measure()

func _band(k: int, sex: int) -> Array:
	var out := [0.0, 0.0, 0.0]
	for i in ([k * 2, k * 2 + 1] if k < BANDS - 1 else range(k * 2, ages.size())):
		if i < ages.size():
			var all := maxf(float(sexes[i][0]) + float(sexes[i][1]), 1e-9)
			for e in 3:
				out[e] += float(ages[i][e]) * float(sexes[i][sex]) / all
	return out

func _measure() -> void:
	var most := 0.0
	for k in BANDS:
		for s in 2:
			var b := _band(k, s)
			most = maxf(most, b[0] + b[1] + b[2])
	var half := (size.x - LABEL) * 0.5
	var pace := _pace()
	unit = _round(most / maxf(floorf(half / pace), 1.0))
	queue_redraw()

func _pace() -> float:
	return roundf(Sign.wide("man", tall) * 0.94)

func _round(x: float) -> float:
	var ten := pow(10.0, floorf(log(maxf(x, 1e-9)) / log(10.0)))
	for k: float in [1.0, 2.0, 2.5, 5.0]:
		if k * ten >= x:
			return k * ten
	return ten * 10.0

func _who(k: int, sex: int) -> String:
	return "child" if k == 0 else "pensioner" if k >= 7 else ["man", "woman"][sex]

func _draw() -> void:
	var tones := Look.colours(Looks.STEPS)
	var pace := _pace()
	var mid := size.x * 0.5
	for k in BANDS:
		var y := (BANDS - 1 - k) * (tall + gap)
		var words := "%d–%d" % [k * 10, k * 10 + 9] if k < BANDS - 1 else "%d+" % (k * 10)
		var half := k == mini(int(median / 10.0), BANDS - 1)
		if half:
			draw_rect(Rect2(roundf(mid - LABEL * 0.5) + 3.0, y + tall * 0.5 - 12.0, LABEL - 6.0, 24), Look.TEXT)
		Drawn.put(self, Look.ui_bold, Vector2(mid - LABEL * 0.5, y + tall * 0.5 + 5.5), words, HORIZONTAL_ALIGNMENT_CENTER, LABEL, 15, Look.OVER if half else Look.TEXT)
		for s in 2:
			var b := _band(k, s)
			var many: float = (b[0] + b[1] + b[2]) / unit
			for n in roundi(many):
				var at := (n + 0.5) * unit
				var e := 2 if at < b[2] else 1 if at < b[2] + b[1] else 0
				var x := mid + LABEL * 0.5 + n * pace if s == 1 else mid - LABEL * 0.5 - (n + 1) * pace
				Sign.put(self, _who(k, s), Vector2(x, y), tall, tones[e])

func table() -> Array:
	return [[Kit.t("shell.export.age"), Kit.t("shell.export.men"), Kit.t("shell.export.women")]] + range(sexes.size()).map(func(k: int) -> Array: return ["%d–%d" % [k * 5, k * 5 + 4] if k < sexes.size() - 1 else "%d+" % (k * 5), float(sexes[k][0]), float(sexes[k][1])])
