class_name Chamber
extends Control

var groups: Array = []
var total := 0
var needed := 0
var _spots: Array = []
var _dot := 5.0
var _people: Array = []
var _over := -1

static func of(voters: Array, seats: int, majority: int) -> Chamber:
	var c := Chamber.new()
	c.groups = voters
	c.total = seats
	c.needed = majority
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	c.custom_minimum_size = Vector2(420, 300)
	return c

static func hall(p: PanelBase, parties: Array, seats: int, majority: int, bill := -1, house := "lower") -> Chamber:
	var list: Array = parties.filter(func(x: Dictionary) -> bool: return int(x.seats) > 0)
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.views[0] < b.views[0])
	var c := of(list, seats, majority)
	p.add(c)
	c.seat(bill, house)
	return c

func seat(bill := -1, house := "lower") -> void:
	var ask := {"chamber": house, "country": Game.me()}
	if bill >= 0:
		ask["bill"] = bill
	var m: Dictionary = await Net.ask("politics.members", ask)
	if not m.ok or not m.result.complete or not is_inside_tree():
		return
	var by := {}
	for x: Dictionary in m.result.members:
		by.get_or_add(int(x.party) if x.party != null else -1, []).append(x)
	_people = []
	var rest: Array = []
	for g: Dictionary in groups:
		var own: Array = by.get(int(g.get("index", g.get("id", -1))), [])
		own.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return (0.0 if a.vote == null else float(a.vote)) > (0.0 if b.vote == null else float(b.vote)))
		for i in int(g.seats):
			_people.append(own[i] if i < own.size() else null)
		by.erase(int(g.get("index", g.get("id", -1))))
	for k: int in by:
		rest.append_array(by[k])
	_people.append_array(rest)
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	queue_redraw()

func _spot(i: int) -> Vector2:
	return Vector2(size.x * 0.5, size.y - 10.0) + Vector2(cos(_spots[i][0]), -sin(_spots[i][0])) * _spots[i][1]

func _gui_input(e: InputEvent) -> void:
	if _people.is_empty():
		return
	if e is InputEventMouseMotion:
		var best := -1
		var near := _dot * 2.0 + 2.0
		for i in mini(_spots.size(), _people.size()):
			var d := _spot(i).distance_to(e.position)
			if d < near and _people[i] != null:
				near = d
				best = i
		if best != _over:
			_over = best
			tooltip_text = "" if best < 0 else str(_people[best].name) + ("" if _people[best].why == null else "\n" + str(_people[best].why))
			queue_redraw()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _over >= 0:
		Game.open_panel.emit("entity", {"id": str(_people[_over].id)})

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
				var who: Variant = _people[at] if at < _people.size() else null
				if who != null and who.vote != null and float(who.vote) <= 0.0 or i >= int(g.get("firm", g.seats)):
					draw_circle(_spot(at), _dot - 0.8, tone, false, 1.6, true)
				else:
					draw_circle(_spot(at), _dot, tone, true, -1, true)
				at += 1
	if _over >= 0 and _over < _spots.size():
		draw_circle(_spot(_over), _dot + 2.5, Look.TEXT, false, 1.5, true)
	if needed > 0 and needed < _spots.size():
		var a: float = (_spots[needed - 1][0] + _spots[needed][0]) * 0.5
		var d := Vector2(cos(a), -sin(a))
		var outer := minf(size.x * 0.5 - 10.0, size.y - 14.0)
		draw_line(hub + d * (outer * 0.34), hub + d * (outer + 9.0), Look.TEXT, 3.0, true)
