class_name Hemicycle
extends Control

var parties: Array = []
var total := 1
var _people: Array = []
var _spots: Array = []
var _dot := 3.0
var _over := -1

func _init() -> void:
	custom_minimum_size = Vector2(320, 175)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func show_parties(list: Array) -> void:
	_people = []
	parties = list.filter(func(p: Dictionary) -> bool: return int(p.seats) > 0)
	parties.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.views[0] < b.views[0])
	total = 0
	for p in parties:
		total += int(p.seats)
	queue_redraw()

func show_members(list: Array, known: Array) -> void:
	var colors := {}
	var order := {}
	for i in known.size():
		var p: Variant = known[i]
		if p != null:
			var k := int(p.index if p.has("index") else p.id)
			colors[k] = Color(str(p.color))
			order[k] = p.views[0] if p.has("views") else float(i)
	_people = list.map(func(m: Dictionary) -> Dictionary: return {"id": m.id, "name": m.name, "color": colors.get(int(m.party) if m.party != null else -1, Look.TEXT_DIM), "order": order.get(int(m.party) if m.party != null else -1, 0.0), "party": m.party, "vote": m.get("vote"), "why": m.get("why")})
	_people.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.order < b.order or a.order == b.order and str(a.party) + str(a.id) < str(b.party) + str(b.id))
	total = _people.size()
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	queue_redraw()

func _place() -> void:
	_spots = []
	var outer := minf(size.x / 2 - 6, size.y - 18)
	var rows := clampi(int(sqrt(total / 6.0)) + 1, 2, 12)
	var inner := outer * 0.42
	var weight := 0.0
	for r in rows:
		weight += inner + (outer - inner) * r / maxf(rows - 1, 1)
	var shown := total if not _people.is_empty() else mini(total, 520)
	var left := shown
	for r in rows:
		var radius := inner + (outer - inner) * r / maxf(rows - 1, 1)
		var n := maxi(2, roundi(shown * radius / weight))
		if not _people.is_empty():
			n = left if r == rows - 1 else mini(n, left)
			left -= n
		for i in n:
			_spots.append([PI - PI * i / maxi(n - 1, 1), radius])
	_spots.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0])
	_dot = maxf(minf((outer - inner) / rows * 0.4, PI * inner / maxf(shown * inner / weight, 1) * 0.42), 1.5)

func _at(i: int) -> Vector2:
	return Vector2(size.x / 2, size.y - 10) + Vector2(cos(_spots[i][0]), -sin(_spots[i][0])) * _spots[i][1]

func _draw() -> void:
	if total <= 0:
		return
	_place()
	var at := 0
	var seats := 0
	for i in _spots.size():
		if not _people.is_empty():
			if i < _people.size():
				var m: Dictionary = _people[i]
				var c: Color = m.color
				if m.vote != null:
					draw_circle(_at(i), _dot + 1.0, Look.GREEN if m.vote > 0 else Look.RED, true, -1, true)
					draw_circle(_at(i), _dot * 0.62, c, true, -1, true)
				else:
					draw_circle(_at(i), _dot, c, true, -1, true)
				if i == _over:
					draw_circle(_at(i), _dot + 2.5, Look.TEXT, false, 1.5, true)
			continue
		while at < parties.size() - 1 and float(i) / _spots.size() >= float(seats + int(parties[at].seats)) / total:
			seats += int(parties[at].seats)
			at += 1
		draw_circle(_at(i), _dot, Color(parties[at].color), true, -1, true)
	draw_string(Look.condensed_bold, Vector2(size.x / 2 - 60, size.y - 14), str(total), HORIZONTAL_ALIGNMENT_CENTER, 120, 26, Look.TEXT)

func _gui_input(e: InputEvent) -> void:
	if _people.is_empty():
		return
	if e is InputEventMouseMotion:
		var best := -1
		var near := _dot * 2.2 + 2.0
		for i in mini(_spots.size(), _people.size()):
			var d := _at(i).distance_to(e.position)
			if d < near:
				near = d
				best = i
		if best != _over:
			_over = best
			tooltip_text = "" if best < 0 else str(_people[best].name) + ("" if _people[best].why == null else "\n" + str(_people[best].why))
			queue_redraw()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and _over >= 0:
		Game.open_panel.emit("entity", {"id": str(_people[_over].id)})
