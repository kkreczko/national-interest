extends RefCounted

const PALE_BLUE := Color("b9cdd6")
const PALE_RED := Color("e3bdae")

static func pale(tone: Color) -> Color:
	return PALE_BLUE if tone.b > tone.r else PALE_RED

static func frame(on: CanvasItem, c: Vector2, w: float, tone: Color, arm: String, alpha := 1.0, vague := false) -> void:
	var h := w * 0.66
	var r := Rect2(c - Vector2(w, h) * 0.5, Vector2(w, h))
	on.draw_rect(Rect2(r.position + Vector2(1.5, 2.0), r.size), Color(Look.INK, 0.35 * alpha))
	on.draw_rect(r, Color(pale(tone), (0.72 if vague else 0.97) * alpha))
	var ink := Color(tone.darkened(0.45), alpha)
	if vague:
		dashed(on, r, ink)
	else:
		on.draw_rect(r, ink, false, 1.6)
	if arm != "":
		glyph(on, r, arm, ink)

static func dashed(on: CanvasItem, r: Rect2, ink: Color) -> void:
	var corners := [r.position, Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y)]
	for i in 4:
		on.draw_dashed_line(corners[i], corners[(i + 1) % 4], ink, 1.5, 4.0)

static func glyph(on: CanvasItem, r: Rect2, arm: String, ink: Color) -> void:
	var c := r.get_center()
	var h := r.size.y
	var thick := clampf(h * 0.08, 1.1, 2.4)
	match arm:
		"infantry", "mechanized", "airborne", "marine":
			on.draw_line(r.position, r.end, ink, thick, true)
			on.draw_line(Vector2(r.end.x, r.position.y), Vector2(r.position.x, r.end.y), ink, thick, true)
			if arm == "mechanized":
				oval(on, c, r.size * Vector2(0.33, 0.27), ink, thick)
			elif arm == "airborne":
				var y := r.end.y - h * 0.12
				on.draw_arc(Vector2(c.x - h * 0.14, y), h * 0.14, PI, TAU, 8, ink, thick, true)
				on.draw_arc(Vector2(c.x + h * 0.14, y), h * 0.14, PI, TAU, 8, ink, thick, true)
			elif arm == "marine":
				on.draw_line(c - Vector2(0, h * 0.34), c + Vector2(0, h * 0.34), ink, thick, true)
				on.draw_arc(c + Vector2(0, h * 0.12), h * 0.22, 0.0, PI, 10, ink, thick, true)
		"armored":
			oval(on, c, r.size * Vector2(0.34, 0.28), ink, thick)
		"artillery":
			on.draw_circle(c, h * 0.2, ink, true, -1.0, true)
		"air_defense":
			var arc := PackedVector2Array()
			for i in 13:
				var t := PI + PI * i / 12.0
				arc.append(Vector2(c.x, r.end.y) + Vector2(cos(t) * r.size.x * 0.5, sin(t) * h * 0.6))
			on.draw_polyline(arc, ink, thick, true)
		"special":
			var fs := int(h * 0.62)
			on.draw_string(Look.ui_bold, Vector2(r.position.x, c.y + fs * 0.33), "SF", HORIZONTAL_ALIGNMENT_CENTER, r.size.x, fs, ink)
		"engineer":
			var w := r.size.x * 0.26
			on.draw_line(c + Vector2(-w, -h * 0.14), c + Vector2(w, -h * 0.14), ink, thick)
			for i in 3:
				on.draw_line(c + Vector2((i - 1) * w, -h * 0.14), c + Vector2((i - 1) * w, h * 0.2), ink, thick)
		"logistics":
			on.draw_line(Vector2(r.position.x, r.end.y - h * 0.26), Vector2(r.end.x, r.end.y - h * 0.26), ink, thick)

static func oval(on: CanvasItem, c: Vector2, half: Vector2, ink: Color, thick: float) -> void:
	var p := PackedVector2Array()
	for i in 21:
		p.append(c + Vector2.from_angle(TAU * i / 20.0) * half)
	on.draw_polyline(p, ink, thick, true)

static func bar(on: CanvasItem, r: Rect2, value: float, color: Color, alpha := 1.0) -> void:
	on.draw_rect(r, Color(Look.INK, 0.75 * alpha))
	on.draw_rect(Rect2(r.position + Vector2(0.5, 0.5), Vector2((r.size.x - 1.0) * clampf(value, 0.0, 1.0), r.size.y - 1.0)), Color(color, alpha))

static func arrow(on: CanvasItem, from: Vector2, to: Vector2, wide: float, color: Color, rim: Color) -> void:
	var d := to - from
	var long := d.length()
	if long < 4.0:
		return
	d /= long
	var n := Vector2(-d.y, d.x)
	var head := minf(wide * 1.5, long * 0.5)
	var neck := to - d * head
	var p := PackedVector2Array([from + n * wide * 0.34, from + d * minf(wide * 0.3, long * 0.2), from - n * wide * 0.34, neck - n * wide * 0.5, neck - n * wide, to, neck + n * wide, neck + n * wide * 0.5])
	on.draw_colored_polygon(p, color)
	p.append(p[0])
	on.draw_polyline(p, rim, 1.6, true)

static func swords(on: CanvasItem, c: Vector2, q: float, ink: Color, w: float) -> void:
	on.draw_line(c + Vector2(-q, q), c + Vector2(q, -q), ink, w, true)
	on.draw_line(c + Vector2(q, q), c + Vector2(-q, -q), ink, w, true)
	on.draw_line(c + Vector2(-q, q * 0.3), c + Vector2(-q * 0.3, q), ink, w, true)
	on.draw_line(c + Vector2(q, q * 0.3), c + Vector2(q * 0.3, q), ink, w, true)
