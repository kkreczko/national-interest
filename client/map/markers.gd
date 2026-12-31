extends Control

const GROUPS := {
	"battle": ["war", "nuke", "front", "battle", "ultimatum", "threat", "invasion"],
	"people": ["strike", "protest", "riot", "unrest", "revolt", "revolution", "coup", "crackdown", "purge"],
	"power": ["election", "government", "coalition", "minister", "law", "bill", "decree", "regime", "ruler", "president", "politics"],
	"deal": ["treaty", "offer", "peace", "sanctions", "relations", "accession", "relief"],
	"nature": ["disaster", "climate", "hurricane", "flood", "drought", "earthquake", "epidemic", "wildfire"],
	"works": ["project", "privatized", "rescue", "bank", "firm", "price", "shortage", "tax"],
}
var _tones := {"battle": Look.RED, "people": Look.BRASS, "power": Look.BLUE, "deal": Look.GREEN, "nature": Look.AMBER, "works": Look.NIGHT_RULE, "other": Look.NIGHT_RULE}

var _store: RefCounted
var _rig: Camera3D
var _captions: Control
const WAYS := [Vector2(0, -1), Vector2(0.8, -0.6), Vector2(-0.8, -0.6), Vector2(0, 1), Vector2(1, 0), Vector2(-1, 0), Vector2(0.8, 0.6), Vector2(-0.8, 0.6)]
var _side := {}
var _choice := 0
var _items: Array = []
var _age := 0.0
var _moved := true

func setup(store: RefCounted, rig: Camera3D, captions: Control) -> void:
	_store = store
	_rig = rig
	_captions = captions
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)

func refresh() -> void:
	var r: Dictionary = await Net.ask("world.events", {"since": Game.date() - 3, "min": RecordPage.NOTED})
	if r.ok:
		feed(r.result)

func feed(events: Array) -> void:
	var by := {}
	for e: Dictionary in events:
		var weight := float(e.get("importance", 0.0))
		var lands: Array = e.get("countries", [])
		if e.get("region") == null and (lands.is_empty() or weight < 45.0):
			continue
		var region: int = int(e.region) if e.get("region") != null else int(_store.capital(int(lands[0])))
		if not by.has(region) or by[region][2] < weight:
			by[region] = [region, _group(str(e.get("key", ""))), weight, str(e.get("title", "")), (by[region][4] if by.has(region) else 0) + 1]
		else:
			by[region][4] += 1
	_items = by.values()
	_items.sort_custom(func(a: Array, b: Array) -> bool: return a[2] > b[2])
	if _items.size() > 60:
		_items.resize(60)
	_age = 0.0
	queue_redraw()

func note(region: int) -> String:
	for i: Array in _items:
		if i[0] == region:
			return i[3]
	return ""

func _group(key: String) -> String:
	for g: String in GROUPS:
		for w: String in GROUPS[g]:
			if key.contains(w):
				return g
	return "other"

func step(dt: float, moved: bool) -> void:
	if moved or _age < 1.0:
		_age = minf(_age + dt * 2.0, 1.0)
		queue_redraw()

func _draw() -> void:
	var span: float = _rig.span
	if span > 2300.0:
		return
	var view := Rect2(Vector2(-30, -30), size + Vector2(60, 60))
	var taken: Array[Vector2] = []
	var covered: Array[Rect2] = []
	for it: Array in _items:
		var p: Vector2 = _store.town(it[0])
		if absf(wrapf(p.x - _rig.focus.x, -4096.0, 4096.0)) > span * 1.6 * _rig.breadth() or absf(p.y - _rig.focus.y) > span:
			continue
		var at: Vector2 = _captions.point(p)
		if not view.has_point(at):
			continue
		var r := 10.0 + clampf((it[2] - 25.0) / 14.0, 0.0, 5.0)
		var pin := _seat(it, at, r, view)
		var hidden := false
		for t in taken:
			hidden = hidden or t.distance_to(pin) < r * 2.1
		if hidden:
			continue
		taken.append(pin)
		covered.append(Rect2(at, Vector2.ZERO).expand(at.lerp(pin, 0.6)).grow(5.0))
		covered.append(Rect2(pin, Vector2.ZERO).grow(r + 3.0))
		_pin(pin, at, r * smoothstep(0.0, 1.0, _age), it[1])
	_captions.blocked = covered

func _seat(it: Array, at: Vector2, r: float, view: Rect2) -> Vector2:
	var best := at - Vector2(0, r * 2.1 + 6.0)
	var least := INF
	for k in WAYS.size():
		var c: Vector2 = at + WAYS[k] * (r * 2.1 + 6.0)
		var body := Rect2(c, Vector2.ZERO).grow(r + 2.0).merge(Rect2(at, Vector2.ZERO))
		var worth := 0.0 if _side.get(it[0], 0) == k else 0.02 + 0.01 * k
		for b: Rect2 in _captions.named:
			worth += b.intersection(body).get_area() / body.get_area()
		if not view.encloses(body):
			worth += 1.0
		if worth < least:
			least = worth
			best = c
			_choice = k
	_side[it[0]] = _choice
	return best

func _pin(c: Vector2, tip: Vector2, r: float, group: String) -> void:
	if r < 1.0:
		return
	var tone: Color = _tones[group]
	var way := (tip - c).normalized()
	var wing := way.orthogonal() * r * 0.55
	draw_colored_polygon(PackedVector2Array([c + way * r * 0.72 - wing, c + way * r * 0.72 + wing, tip]), Look.INK)
	draw_circle(c, r + 2.0, Look.INK, true, -1.0, true)
	draw_circle(c, r, Look.PAPER, true, -1.0, true)
	draw_circle(c, r * 0.8, tone, true, -1.0, true)
	var w := maxf(r * 0.17, 1.6)
	var q := r * 0.45
	match group:
		"battle":
			draw_line(c + Vector2(-q, q), c + Vector2(q, -q), Look.PAPER, w, true)
			draw_line(c + Vector2(q, q), c + Vector2(-q, -q), Look.PAPER, w, true)
			draw_line(c + Vector2(-q, q * 0.35), c + Vector2(-q * 0.35, q), Look.PAPER, w, true)
			draw_line(c + Vector2(q, q * 0.35), c + Vector2(q * 0.35, q), Look.PAPER, w, true)
		"people":
			draw_line(c + Vector2(-q * 0.7, q), c + Vector2(-q * 0.7, -q), Look.PAPER, w, true)
			draw_colored_polygon(PackedVector2Array([c + Vector2(-q * 0.7, -q), c + Vector2(q * 1.1, -q * 0.55), c + Vector2(-q * 0.7, 0)]), Look.PAPER)
		"power":
			draw_rect(Rect2(c + Vector2(-q, q * 0.55), Vector2(q * 2.0, w)), Look.PAPER)
			for i in 3:
				draw_line(c + Vector2((i - 1) * q * 0.7, -q * 0.2), c + Vector2((i - 1) * q * 0.7, q * 0.55), Look.PAPER, w, true)
			draw_colored_polygon(PackedVector2Array([c + Vector2(-q * 1.1, -q * 0.25), c + Vector2(0, -q), c + Vector2(q * 1.1, -q * 0.25)]), Look.PAPER)
		"deal":
			draw_rect(Rect2(c + Vector2(-q * 0.7, -q), Vector2(q * 1.4, q * 2.0)), Look.PAPER)
			for i in 3:
				draw_line(c + Vector2(-q * 0.4, -q * 0.5 + i * q * 0.45), c + Vector2(q * 0.4, -q * 0.5 + i * q * 0.45), tone, maxf(w * 0.6, 1.0), true)
		_:
			draw_arc(c, q * 0.62, 0, TAU, 20, Look.PAPER, w, true)
			for i in 6:
				var d := Vector2.from_angle(TAU * i / 6.0)
				draw_line(c + d * q * 0.7, c + d * q * 1.15, Look.PAPER, w, true)
