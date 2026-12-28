class_name Chamber
extends Control

var groups: Array = []
var total := 0
var needed := 0
var _spots: Array = []
var _dot := 5.0

static func of(voters: Array, seats: int, majority: int) -> Chamber:
	var c := Chamber.new()
	c.groups = voters
	c.total = seats
	c.needed = majority
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.custom_minimum_size = Vector2(420, 300)
	return c

func _place() -> void:
	var outer := minf(size.x * 0.5 - 10.0, size.y - 14.0)
	var rows := clampi(roundi(sqrt(total / 4.8)), 2, 13)
	var inner := outer * 0.44
	var weight := 0.0
	for r in rows:
		weight += lerpf(inner, outer, float(r) / maxf(rows - 1, 1))
	_spots = []
	var left := total
	for r in rows:
		var radius := lerpf(inner, outer, float(r) / maxf(rows - 1, 1))
		var n := left if r == rows - 1 else mini(left, roundi(total * radius / weight))
		left -= n
		for i in n:
			_spots.append([PI - PI * i / maxf(n - 1, 1), radius])
	_spots.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0] if a[0] != b[0] else a[1] < b[1])
	_dot = minf((outer - inner) / maxf(rows - 1, 1) * 0.41, PI * outer / maxf(total * outer / weight, 1.0) * 0.41)

func _draw() -> void:
	if total <= 0:
		return
	_place()
	var hub := Vector2(size.x * 0.5, size.y - 10.0)
	var at := 0
	for g: Dictionary in groups:
		var tone := Look.lift(Color(str(g.color)), Look.SHEET)
		for i in int(g.seats):
			if at < _spots.size():
				draw_circle(hub + Vector2(cos(_spots[at][0]), -sin(_spots[at][0])) * _spots[at][1], _dot, tone, true, -1, true)
				at += 1
	if needed > 0 and needed < _spots.size():
		var a: float = (_spots[needed - 1][0] + _spots[needed][0]) * 0.5
		var d := Vector2(cos(a), -sin(a))
		var outer := minf(size.x * 0.5 - 10.0, size.y - 14.0)
		draw_line(hub + d * (outer * 0.34), hub + d * (outer + 9.0), Look.TEXT, 3.0, true)
