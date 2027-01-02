extends Control

const Ways := preload("res://map/ways.gd")
const WIDE := 1500.0
const WORLD := 8192.0
const MOST := 22.0
const LEAST := 0.012
const NAMED := 9
const HOME := 9.0
const EDGE := 7
const PARTS := 28
const BOW := 0.16

var _store: RefCounted
var _rig: Camera3D
var _captions: Control
var _f := {}
var _top := 1.0
var _fade := 0.0
var _hover := -1
var _round := -1
var _at := Vector2.ZERO
var _ways: Ways
var _who := {}

func setup(store: RefCounted, rig: Camera3D, captions: Control) -> void:
	_store = store
	_rig = rig
	_captions = captions
	_ways = Ways.new(store, captions)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)

func show_flows(f: Dictionary) -> void:
	if f.is_empty() and _f.is_empty():
		return
	_f = f
	_top = 1e-9
	for x: Dictionary in f.get("list", []):
		_top = maxf(_top, maxf(float(x.out), float(x.in)))
	_ways.take(f.get("edges", []))
	_who = {}
	for x: Dictionary in f.get("who", []):
		_who[int(x.country)] = x
	_fade = 0.0
	queue_redraw()

func step(dt: float, moved: bool) -> void:
	if not _f.is_empty() and (moved or _fade < 1.0 or _round != _captions.round):
		_round = _captions.round
		_fade = minf(_fade + dt * 2.5, 1.0)
		queue_redraw()

func hover(country: int, at: Vector2) -> void:
	if _f.is_empty():
		return
	var now := country if _who.has(country) or _f.list.any(func(x: Dictionary) -> bool: return int(x.country) == country) else -1
	if now != _hover or now >= 0:
		_hover = now
		_at = at
		queue_redraw()

func leave() -> void:
	if _hover >= 0:
		_hover = -1
		queue_redraw()

func worth(v: float) -> String:
	return I18n.money(v, "USD") if _f.unit == "usd" else Poster.people(v)

func _inward() -> Color:
	return Look.GREEN if _f.kind == "good" else Look.BLUE

func _town(c: int) -> Vector2:
	return _store.town(_store.capital(c))

func _draw() -> void:
	if _f.is_empty() or not Game.has_game():
		return
	var home := _town(int(_f.country))
	var order: Array = _f.list.duplicate()
	order.reverse()
	var routed: bool = not _f.get("edges", []).is_empty()
	if routed:
		_ways.draw(self, _rig.span, _fade)
	for x: Dictionary in order:
		if routed:
			break
		for way: String in ["in", "out"]:
			if float(x[way]) >= _top * LEAST or int(x.country) == _hover:
				_stream(home, _town(int(x.country)), float(x[way]), way == "out", int(x.country))
	var centre: Vector2 = _captions.point(home)
	draw_circle(centre, HOME + 2.5, Color(Look.SHEET, _fade), true, -1.0, true)
	draw_circle(centre, HOME, Color(Look.fill(Look.RED), _fade), true, -1.0, true)
	var tags: Array = _f.list.slice(0, NAMED).filter(func(x: Dictionary) -> bool: return maxf(float(x.out), float(x.in)) >= _top * LEAST)
	var named: Array = _captions.states()
	var tagged := {}
	for x: Dictionary in tags:
		tagged[int(x.country)] = true
	var words: Array = named.filter(func(n: Array) -> bool: return not tagged.has(n[0])).map(_reach)
	var taken: Array = []
	var placed: Array = []
	for x: Dictionary in tags:
		var tag := _tag(x, taken, words)
		if tag.is_empty():
			tagged.erase(int(x.country))
		else:
			placed.append(tag)
	for n: Array in named:
		if not tagged.has(n[0]):
			_name(n)
	for t: Array in placed:
		_label(t)
	if _who.has(_hover):
		_depend(_who[_hover])
		return
	for x: Dictionary in _f.list:
		if int(x.country) == _hover:
			_tell(x)

func _stream(home: Vector2, other: Vector2, value: float, out: bool, id: int) -> void:
	other.x = home.x + wrapf(other.x - home.x, -WORLD * 0.5, WORLD * 0.5)
	var a := home if out else other
	var b := other if out else home
	var bend := a.lerp(b, 0.5) + (b - a).orthogonal() * BOW
	var line := PackedVector2Array()
	for k in PARTS + 1:
		var p := a.lerp(bend, float(k) / PARTS).lerp(bend.lerp(b, float(k) / PARTS), float(k) / PARTS)
		var shown: Vector2 = _captions.point(p)
		if line.is_empty() or line[-1].distance_to(shown) > 0.5:
			line.append(shown)
	if line.size() < 3:
		return
	var wide := maxf(MOST * value / _top, 1.0)
	var ink: Color = Look.fill(Look.RED) if out else _inward()
	var strong := 0.86 if _hover < 0 or _hover == id else 0.22
	var head := clampf(wide * 1.1 + 5.0, 6.0, 26.0)
	var tip := line[-1]
	while line.size() > 2 and line[-1].distance_to(tip) < head:
		line.remove_at(line.size() - 1)
	var way := (tip - line[-1]).normalized()
	line.append(tip - way * head)
	draw_polyline(line, Color(ink, strong * _fade), wide, true)
	var side := way.orthogonal() * (wide * 0.5 + 4.0)
	draw_colored_polygon(PackedVector2Array([tip, tip - way * head + side, tip - way * head - side]), Color(ink, strong * _fade))

func _wide(n: Array) -> float:
	return Look.ui_bold.get_string_size(n[1], HORIZONTAL_ALIGNMENT_LEFT, -1, n[4]).x

func _reach(n: Array) -> Rect2:
	var half := Vector2(_wide(n), n[4] * 0.8) * 0.5
	var c := absf(cos(n[3]))
	var s := absf(sin(n[3]))
	var box := Vector2(half.x * c + half.y * s, half.x * s + half.y * c)
	return Rect2(n[2] - box, box * 2.0)

func _name(n: Array) -> void:
	draw_set_transform(n[2], n[3])
	var from := Vector2(-_wide(n) * 0.5, n[4] * 0.34)
	draw_string_outline(Look.ui_bold, from, n[1], HORIZONTAL_ALIGNMENT_LEFT, -1, n[4], EDGE, Color(Look.SHEET, _fade))
	draw_string(Look.ui_bold, from, n[1], HORIZONTAL_ALIGNMENT_LEFT, -1, n[4], Color(Look.TEXT, _fade))
	draw_set_transform(Vector2.ZERO)

func _tag(x: Dictionary, taken: Array, words: Array) -> Array:
	var at: Vector2 = _captions.point(_town(int(x.country)))
	var name := Game.country_name(int(x.country))
	var sum := worth(float(x.out) + float(x.in))
	var w := maxf(Look.ui_bold.get_string_size(name, HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x, Look.ui.get_string_size(sum, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x)
	for off: Array in [taken + words, taken]:
		for place: Vector2 in [Vector2(12, -10), Vector2(-12 - w, -10), Vector2(-w * 0.5, 22), Vector2(-w * 0.5, -36), Vector2(12, 22), Vector2(-12 - w, 22), Vector2(12, -36), Vector2(-12 - w, -36)]:
			var box := Rect2(at + place - Vector2(4, 13), Vector2(w + 8, 34))
			if not off.any(func(r: Rect2) -> bool: return r.intersects(box)):
				taken.append(box)
				return [box, name, sum]
	return []

func _label(t: Array) -> void:
	var from: Vector2 = t[0].position + Vector2(4, 13)
	draw_rect(t[0], Color(Look.SHEET, 0.84 * _fade))
	draw_string(Look.ui_bold, from, t[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Color(Look.TEXT, _fade))
	draw_string(Look.ui, from + Vector2(0, 16), t[2], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color(Look.TEXT_DIM, _fade))

func _tell(x: Dictionary) -> void:
	var key := "map.flow." + str(_f.kind)
	var lines := [Game.country_name(int(x.country)), I18n.t(key + ".to", {"n": worth(float(x.out))}), I18n.t(key + ".from", {"n": worth(float(x.in))})]
	_plate(lines, [Look.TEXT, Look.fill(Look.RED), Look.BLUE])

func _depend(x: Dictionary) -> void:
	var lines := [Game.country_name(int(x.country)), I18n.t("map.flow.good.used", {"used": worth(float(x.used)), "made": worth(float(x.made))})]
	var inks := [Look.TEXT, Look.TEXT_DIM]
	if x.supplier != null and float(x.abroad) >= 0.005:
		lines.append(I18n.t("map.flow.good.abroad", {"n": I18n.percent(x.abroad, 0), "name": Game.country_name(int(x.supplier.country)), "share": I18n.percent(x.supplier.share, 0)}))
		inks.append(Look.TEXT)
	if x.buyer != null:
		lines.append(I18n.t("map.flow.good.sells", {"n": worth(float(x.out)), "name": Game.country_name(int(x.buyer.country)), "share": I18n.percent(x.buyer.share, 0)}))
		inks.append(Look.TEXT)
	for y: Dictionary in _f.list:
		if int(y.country) == int(x.country):
			lines.append_array([I18n.t("map.flow.good.to", {"n": worth(float(y.out))}), I18n.t("map.flow.good.from", {"n": worth(float(y.in))})])
			inks.append_array([Look.fill(Look.RED), _inward()])
	_plate(lines, inks)

func _plate(lines: Array, inks: Array) -> void:
	var w := 0.0
	for i in lines.size():
		w = maxf(w, (Look.ui_bold if i == 0 else Look.ui).get_string_size(lines[i], HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x)
	var box := Rect2(clampf(_at.x + 18.0, 6.0, size.x - w - 30.0), clampf(_at.y + 18.0, 6.0, size.y - 17.0 - 19.0 * lines.size()), w + 24.0, 11.0 + 19.0 * lines.size())
	draw_rect(box, Look.SHEET)
	for i in lines.size():
		draw_string(Look.ui_bold if i == 0 else Look.ui, box.position + Vector2(12, 21 + i * 19), lines[i], HORIZONTAL_ALIGNMENT_LEFT, -1, 14, inks[i])
