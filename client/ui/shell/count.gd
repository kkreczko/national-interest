class_name Count
extends Control

var parts: Array = []
var tall := 26.0
var pace := 0.0
var across := 0
var gap := 4.0
var ghost := false

static func of(list: Array, height := 26.0, step := 0.0, per_row := 0) -> Count:
	var c := Count.new()
	c.parts = list
	c.tall = height
	c.pace = step
	c.across = per_row
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.resized.connect(c._fit)
	c._fit()
	return c

static func exact(list: Array, height: float, step: float) -> Count:
	var c := of(list, height, step)
	c.ghost = true
	c._fit()
	return c

static func rounded(x: float) -> float:
	return maxf(roundf(x * 2.0) * 0.5, 0.5 if x >= 0.12 else 0.0)

func _size(x: float) -> float:
	return roundf(x * 8.0) / 8.0 if ghost else rounded(x)

func _step() -> float:
	return pace if pace > 0.0 else ceilf(Sign.wide(str(parts[0][0]), tall) * 1.08) if not parts.is_empty() else tall

func many() -> int:
	return parts.reduce(func(n: int, p: Array) -> int: return n + int(ceilf(_size(float(p[2])))), 0)

func _row() -> int:
	return across if across > 0 else maxi(1, int(maxf(size.x, 1.0) / _step()))

func _fit() -> void:
	var lines := 1 if size.x < 2.0 and across == 0 else ceili(float(many()) / _row())
	custom_minimum_size = Vector2(_step() * mini(many(), across) if across > 0 else 0.0, maxf(1, lines) * (tall + gap) - gap)
	queue_redraw()

func _draw() -> void:
	var step := _step()
	var row := _row()
	var n := 0
	for p: Array in parts:
		var left := _size(float(p[2]))
		while left > 0.05:
			var at := Vector2((n % row) * step, (n / row) * (tall + gap))
			if ghost and left <= 0.95:
				Sign.put(self, str(p[0]), at, tall, Look.SHEET.lerp(p[1], 0.3))
			Sign.put(self, str(p[0]), at, tall, p[1], 1.0 if left > 0.95 else left)
			left -= 1.0
			n += 1
