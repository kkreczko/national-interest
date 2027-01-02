extends Control

const Symbols := preload("res://ui/battle/symbols.gd")
const WORLD := 8192.0

var on := false
var _store: RefCounted
var _rig: Camera3D
var _captions: Control
var _borders := {}
var _fronts: Array = []
var _battles: Array = []
var _spots: Array = []
var _hatch := {}
var _hover := -1
var _serial := 0
var _fade := 0.0

func setup(store: RefCounted, rig: Camera3D, captions: Control) -> void:
	_store = store
	_rig = rig
	_captions = captions
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	set_anchors_preset(Control.PRESET_FULL_RECT)

func refresh() -> void:
	on = Game.layer == "war" and Game.has_game()
	_serial += 1
	var serial := _serial
	if not Game.has_game():
		_fronts = []
		_battles = []
		queue_redraw()
		return
	var b: Dictionary = await Net.ask("military.battles", {})
	if serial != _serial:
		return
	_battles = b.result.filter(func(x: Dictionary) -> bool: return x.active) if b.ok else []
	if on:
		var f: Dictionary = await Net.ask("military.fronts", {})
		if serial != _serial:
			return
		var l: Dictionary = await Net.ask("military.lines", {})
		if serial != _serial:
			return
		_read(f.result if f.ok else [])
		_stay(l.result if l.ok else [])
	else:
		_fronts = []
	_fade = 0.0
	queue_redraw()

func _read(wars: Array) -> void:
	if _borders.is_empty():
		_borders = JSON.parse_string(FileAccess.get_file_as_string(Updater.map_data + "borders.json"))
	_fronts = []
	for w: Dictionary in wars:
		var held := {}
		for g: Dictionary in w.gains:
			held[int(g.region)] = [int(g.side), float(g.share)]
		for s: Dictionary in w.sectors:
			var fight: Variant = null
			for x: Dictionary in _battles:
				if s.battle != null and int(x.id) == int(s.battle):
					fight = x
			_fronts.append({"s": s, "war": w, "fight": fight, "side": w.side, "lines": _trace(s, held), "held": held})

func _stay(lines: Array) -> void:
	for x: Dictionary in lines:
		var held := {int(x.region): [0, float(x.share)]}
		var side: Variant = null
		if Game.mode() == "play":
			side = [int(x.by), int(x.holder)].find(Game.me())
			if side < 0:
				side = null
		for r: float in x.beside:
			var s := {"ends": [r, x.region]}
			_fronts.append({"s": s, "fight": null, "side": side, "lines": _trace(s, held), "held": held, "quiet": true})

func _trace(s: Dictionary, held: Dictionary) -> Array:
	var a := int(s.ends[0])
	var b := int(s.ends[1])
	var out: Array = []
	var parts: Array = _borders.get("%d-%d" % [mini(a, b), maxi(a, b)], [])
	var lost := -1
	for r: int in [a, b]:
		if held.has(r) and held[r][1] > 0.01 and held[r][0] != (0 if r == a else 1):
			lost = r
	var push := 0.0
	var heart := Vector2.ZERO
	if lost >= 0:
		var l: Array = _store.atlas.region_labels[lost]
		heart = Vector2(l[0], l[1])
		push = clampf(held[lost][1], 0.0, 1.0) * 0.8
	for flat: Array in parts:
		var home := PackedVector2Array()
		for i in range(0, flat.size(), 2):
			home.append(Vector2(flat[i], flat[i + 1]))
		if home.size() < 2:
			continue
		var line := PackedVector2Array()
		var n := home.size()
		for i in n:
			var p := home[i]
			if push > 0.0:
				var edge := minf(1.0, minf(i, n - 1 - i) / maxf(n * 0.18, 1.0))
				p = p.lerp(heart, push * (0.25 + 0.75 * edge))
			line.append(p)
		out.append({"home": home, "line": line, "lost": lost, "swing": _swing(home, a, b)})
	return out

func _swing(p: PackedVector2Array, a: int, b: int) -> float:
	var la: Array = _store.atlas.region_labels[a]
	var lb: Array = _store.atlas.region_labels[b]
	var d := p[-1] - p[0]
	var n := Vector2(-d.y, d.x)
	return 1.0 if n.dot(Vector2(lb[0] - la[0], lb[1] - la[1])) >= 0.0 else -1.0

func tone(war_side: Variant, k: int) -> Color:
	if war_side != null and Game.mode() == "play":
		return Look.camp(int(war_side) == k)
	return Look.camp(k != 0)

func step(dt: float, moved: bool) -> void:
	if moved or _fade < 1.0:
		_fade = minf(_fade + dt * 2.5, 1.0)
		queue_redraw()

func hit(at: Vector2) -> int:
	for s: Array in _spots:
		if at.distance_to(s[0]) < s[2]:
			return s[1]
	return -1

func hover(at: Vector2) -> bool:
	var id := hit(at)
	if id != _hover:
		_hover = id
		queue_redraw()
	return id >= 0

func leave() -> void:
	if _hover >= 0:
		_hover = -1
		queue_redraw()

func title(id: int) -> String:
	for x: Dictionary in _battles:
		if int(x.id) == id:
			return "%s: %s – %s" % [x.name, Game.country_name(int(x.lead[int(x.attacker)])), Game.country_name(int(x.lead[1 - int(x.attacker)]))]
	return ""

func _seen(p: Vector2) -> bool:
	var span: float = _rig.span
	var ratio := size.x / maxf(size.y, 1.0)
	return absf(wrapf(p.x - _rig.focus.x, -WORLD * 0.5, WORLD * 0.5)) < span * ratio * 0.8 + 20.0 and absf(p.y - _rig.focus.y) < span * 0.9 + 20.0

func _draw() -> void:
	_spots.clear()
	if _store == null or not Game.has_game():
		return
	if on:
		for f: Dictionary in _fronts:
			_ground(f)
		for f: Dictionary in _fronts:
			_line(f)
		for f: Dictionary in _fronts:
			if not f.has("quiet"):
				_forces(f)
	for x: Dictionary in _battles:
		if on or x.side != null and Game.mode() == "play":
			_battle(x)

func _project(p: PackedVector2Array, limit: int) -> PackedVector2Array:
	var out := PackedVector2Array()
	var n := p.size()
	var skip := maxi(1, n / limit)
	for i in range(0, n, skip):
		out.append(_captions.point(p[i]))
	if (n - 1) % skip != 0:
		out.append(_captions.point(p[n - 1]))
	return out

func _soft(p: PackedVector2Array) -> PackedVector2Array:
	if p.size() < 3:
		return p
	var out := PackedVector2Array([p[0]])
	for i in p.size() - 1:
		out.append(p[i].lerp(p[i + 1], 0.25))
		out.append(p[i].lerp(p[i + 1], 0.75))
	out.append(p[-1])
	return out

func _limit(p: PackedVector2Array) -> int:
	var long := (p[0].distance_to(p[-1]) + 4.0) / maxf(_rig.pixel, 0.001)
	return clampi(int(long / 14.0), 5, 50)

func _ground(f: Dictionary) -> void:
	for l: Dictionary in f.lines:
		if l.lost < 0 or not _seen(l.home[l.home.size() / 2]):
			continue
		var side: int = f.held[l.lost][0]
		var n := _limit(l.home)
		var a := _project(l.home, n)
		var b := _project(l.line, n)
		var points := PackedVector2Array()
		var uvs := PackedVector2Array()
		var index := PackedInt32Array()
		for i in a.size():
			for p: Vector2 in [a[i], b[i]]:
				points.append(p)
				uvs.append(p / 16.0)
			if i > 0:
				var k := i * 2
				index.append_array([k - 2, k - 1, k, k - 1, k + 1, k])
		var c := tone(f.side, side)
		RenderingServer.canvas_item_add_triangle_array(get_canvas_item(), index, points, PackedColorArray([Color(c, 0.8 * _fade)]), uvs, PackedInt32Array(), PackedFloat32Array(), _stripes().get_rid())

func _stripes() -> Texture2D:
	if not _hatch.has(0):
		var im := Image.create_empty(16, 16, false, Image.FORMAT_RGBA8)
		for y in 16:
			for x in 16:
				var d := absf(fposmod(x + y, 8.0) - 3.5)
				im.set_pixel(x, y, Color(1, 1, 1, 0.24 + 0.62 * clampf(2.3 - d, 0.0, 1.0)))
		_hatch[0] = ImageTexture.create_from_image(im)
	return _hatch[0]

func _line(f: Dictionary) -> void:
	for l: Dictionary in f.lines:
		if not _seen(l.home[l.home.size() / 2]):
			continue
		var p := _soft(_soft(_project(l.line, _limit(l.home))))
		if p.size() < 2:
			continue
		var wide := clampf(4.6 - _rig.span / 700.0, 2.0, 4.0)
		draw_polyline(p, Color(Look.PAPER, 0.8 * _fade), wide * 2.0 + 4.0, true)
		draw_polyline(p, Color(Look.INK, _fade), wide * 2.0 + 1.6, true)
		for k in 2:
			var c := tone(f.side, k)
			draw_polyline(_beside(p, (-0.5 if k == 0 else 0.5) * l.swing * wide), Color(c.lightened(0.12), _fade), wide, true)

func _beside(p: PackedVector2Array, by: float) -> PackedVector2Array:
	var out := PackedVector2Array()
	for i in p.size():
		var d := (p[mini(i + 1, p.size() - 1)] - p[maxi(i - 1, 0)]).normalized()
		out.append(p[i] + Vector2(-d.y, d.x) * by)
	return out

func _middle(f: Dictionary) -> Array:
	var best: Dictionary = {}
	for l: Dictionary in f.lines:
		if best.is_empty() or l.line.size() > best.line.size():
			best = l
	var s: Dictionary = f.s
	var la: Array = _store.atlas.region_labels[int(s.ends[0])]
	var lb: Array = _store.atlas.region_labels[int(s.ends[1])]
	var a := Vector2(la[0], la[1])
	var b := Vector2(lb[0], lb[1])
	b.x += WORLD * roundf((a.x - b.x) / WORLD)
	if best.is_empty():
		return [a.lerp(b, 0.5), (b - a).normalized(), a.distance_to(b)]
	var n: int = best.line.size()
	var i := n / 2
	var d: Vector2 = best.line[mini(i + maxi(n / 6, 1), n - 1)] - best.line[maxi(i - maxi(n / 6, 1), 0)]
	return [best.line[i], (Vector2(-d.y, d.x) * best.swing).normalized(), best.home[0].distance_to(best.home[-1])]

func _forces(f: Dictionary) -> void:
	var s: Dictionary = f.s
	var m := _middle(f)
	if not _seen(m[0]):
		return
	var at: Vector2 = _captions.point(m[0])
	var long: float = m[2] / maxf(_rig.pixel, 0.001) * size.y / maxf(get_window().size.y, 1.0)
	var out: Vector2 = (_captions.point(m[0] + m[1] * 2.0) - at).normalized()
	if out == Vector2.ZERO:
		return
	var small := long < 64.0
	for k in 2:
		var c := tone(f.side, k)
		var d := out if k == 1 else -out
		var push: Variant = s.posture[k]
		var opens: bool = f.fight != null and int(f.fight.attacker) == k
		var strike: bool = push == "attack" or opens and not f.fight.limited
		if strike or opens or push == "limited":
			var reach := clampf(long * 0.26, 18.0, 62.0) * (1.0 if strike else 0.6)
			var side := Vector2(-d.y, d.x) * (minf(long * 0.2, 34.0) if not small else 0.0)
			Symbols.arrow(self, at + side + d * reach * 0.5, at + side - d * reach, 11.0 if strike else 7.0, Color(c, 0.85 * _fade), Color(Look.INK, _fade))
		if small or s.men[k] == null or float(s.men[k]) < 500.0:
			continue
		var w := 32.0
		var text := Kit.t("ui.war.thousand", {"n": I18n.num(float(s.men[k]) / 1000.0, 0)})
		var tw := Look.ui_bold.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x
		var gap := 20.0 + absf(d.x) * (w + tw + 6.0) * 0.5 + absf(d.y) * 14.0
		var side := Vector2(-d.y, d.x) * (minf(long * 0.12, 18.0) if strike else 0.0)
		var spot: Vector2 = at + d * gap - side - Vector2((tw + 6.0) * 0.5, 0)
		Symbols.frame(self, spot, w, c, "infantry", _fade)
		var h := w * 0.33
		draw_string(Look.ui_bold, spot + Vector2(-w * 0.5, -h - 3.0), "XXX", HORIZONTAL_ALIGNMENT_CENTER, w, 10, Color(Look.INK, _fade))
		var base := spot + Vector2(w * 0.5 + 6.0, 5.0)
		draw_string_outline(Look.ui_bold, base, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, 6, Color(Look.PAPER, 0.9 * _fade))
		draw_string(Look.ui_bold, base, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Color(c.darkened(0.25), _fade))
		if push == "hold":
			var e := spot - d * (w * 0.33 + 6.0)
			var q := Vector2(-d.y, d.x)
			draw_line(e - q * 10.0, e + q * 10.0, Color(c.darkened(0.2), _fade), 3.0, true)
		if s.supply[k] != null:
			Symbols.bar(self, Rect2(spot.x - w * 0.5, spot.y + h + 2.0, w, 4.0), s.supply[k], Look.BRASS, _fade)

func _where(x: Dictionary) -> Vector2:
	for f: Dictionary in _fronts:
		if f.fight != null and int(f.fight.id) == int(x.id):
			return _middle(f)[0]
	return _store.town(int(x.region))

func _battle(x: Dictionary) -> void:
	var p := _where(x)
	if not _seen(p) or _rig.span > 2300.0:
		return
	var at: Vector2 = _captions.point(p)
	var mine: bool = x.side != null and Game.mode() == "play"
	var r := (15.0 if mine else 13.0) * smoothstep(0.0, 1.0, _fade) * clampf(1.25 - _rig.span / 1600.0, 0.55, 1.0)
	if r < 2.0:
		return
	var hot := int(x.id) == _hover
	draw_circle(at, r + 5.0, Color(Look.BRASS if hot else Look.PAPER, 0.95), true, -1.0, true)
	draw_circle(at, r + 2.5, Look.INK, true, -1.0, true)
	draw_circle(at, r, Look.RED if mine else Look.NIGHT_RULE, true, -1.0, true)
	draw_arc(at, r - 2.5, 0, TAU, 32, Color(Look.IVORY, 0.55), 1.0, true)
	Symbols.swords(self, at, r * 0.45, Look.IVORY, 2.2)
	_spots.append([at, int(x.id), r + 6.0])
	if hot:
		var s := title(int(x.id))
		var fs := 15
		var w := Look.ui_bold.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs).x
		var box := Rect2(clampf(at.x - w * 0.5 - 10.0, 6.0, size.x - w - 26.0), at.y - r - 40.0, w + 20.0, 28.0)
		draw_rect(box, Color(Look.NIGHT, 0.95))
		draw_rect(box, Look.BRASS, false, 1.0)
		draw_string(Look.ui_bold, box.position + Vector2(10, 19), s, HORIZONTAL_ALIGNMENT_LEFT, -1, fs, Look.IVORY)
