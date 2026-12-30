class_name Ages
extends Control

const LABEL := 58.0
const ROW := 15.0
const GAP := 2.0
const FOOT := 20.0
var now: Array = []
var bands: Array = []
var tones: Array = []
var most := 1.0

static func of(first: Array, top: float, colours: Array) -> Ages:
	var a := Ages.new()
	a.now = first
	a.bands = first
	a.most = maxf(top, 1e-9)
	a.tones = colours
	a.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	a.mouse_filter = Control.MOUSE_FILTER_PASS
	a.custom_minimum_size = Vector2(360, first.size() * (ROW + GAP) + FOOT)
	return a

static func between(a: Array, b: Array, t: float) -> Array:
	return range(a.size()).map(func(k: int) -> Array: return [lerpf(a[k][0], b[k][0], t), lerpf(a[k][1], b[k][1], t)])

static func group(k: int) -> int:
	return 0 if k < 3 else 1 if k < 13 else 2

func turn(list: Array) -> void:
	bands = list
	queue_redraw()

func _side(k: int, sex: int, v: float) -> Rect2:
	var half := (size.x - LABEL) * 0.5
	var w := half * clampf(v / most, 0.0, 1.0)
	var y := (bands.size() - 1 - k) * (ROW + GAP)
	return Rect2(half - w if sex == 0 else half + LABEL, y, w, ROW)

func _draw() -> void:
	var half := (size.x - LABEL) * 0.5
	var foot := bands.size() * (ROW + GAP)
	var step := Lines.round_step(most, 3)
	var v := step
	while v <= most:
		for x: float in [half - half * v / most, half + LABEL + half * v / most]:
			draw_rect(Rect2(roundf(x), 0, 1, foot), Look.RULE)
			Drawn.put(self, Look.ui, Vector2(clampf(x - 40.0, -16.0, size.x - 64.0), foot + 15.0), Poster.short(v), HORIZONTAL_ALIGNMENT_CENTER, 80, 12, Look.TEXT_DIM)
		v += step
	for k in bands.size():
		var r := _side(k, 0, 0.0)
		if k % 2 == 0:
			Drawn.put(self, Look.ui, Vector2(half, r.position.y + ROW * 0.5 + 4.5), "%d–%d" % [k * 5, k * 5 + 4] if k < bands.size() - 1 else "%d+" % (k * 5), HORIZONTAL_ALIGNMENT_CENTER, LABEL, 12, Look.TEXT_DIM)
		for s in 2:
			draw_rect(_side(k, s, float(bands[k][s])), tones[group(k)])
	for s in 2:
		var line := PackedVector2Array()
		for k in now.size():
			var b := _side(k, s, float(now[k][s]))
			var x := b.position.x if s == 0 else b.end.x
			line.append(Vector2(x, b.end.y + GAP * 0.5))
			line.append(Vector2(x, b.position.y - GAP * 0.5))
		draw_polyline(line, Look.TEXT, 1.5)

func table() -> Array:
	return [[Kit.t("shell.export.age"), Kit.t("shell.export.men"), Kit.t("shell.export.women")]] + range(bands.size()).map(func(k: int) -> Array: return ["%d–%d" % [k * 5, k * 5 + 4] if k < bands.size() - 1 else "%d+" % (k * 5), float(bands[k][0]), float(bands[k][1])])
