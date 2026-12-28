class_name Stage
extends Control

const BOOK := 2.0
const FIELD := 16.0 / 9.0
var _limit := BOOK
var _back: Texture2D
var _room := Control.new()

static func around(view: Control, limit := BOOK) -> Stage:
	var s := Stage.new()
	s._limit = limit
	s.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	s.mouse_filter = Control.MOUSE_FILTER_STOP
	s._room.add_child(view)
	view.tree_exited.connect(s.queue_free)
	return s

func _ready() -> void:
	texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	_room.clip_contents = true
	_room.add_to_group(Toasts.STAGE)
	add_child(_room)
	Screen.frame(_room, _limit)
	_dress()
	Look.dressed.connect(_dress)
	Screen.changed.connect(queue_redraw)
	resized.connect(queue_redraw)

func _dress() -> void:
	_back = Look.art("rail")
	queue_redraw()

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.DESK_DEEP)
	var z := Screen.zone(_limit)
	if z.position.x < 1.0:
		return
	_wing(Rect2(0, 0, z.position.x, size.y), z.position.x, -1.0)
	_wing(Rect2(z.end.x, 0, size.x - z.end.x, size.y), z.end.x, 1.0)

func _wing(r: Rect2, inner: float, way: float) -> void:
	draw_texture_rect(_back, r, true)
	if Look.plain:
		return
	var pale := Color(Look.BRASS, 0.16)
	var pole := Vector2(r.get_center().x, -r.size.y * 0.55)
	for i in range(1, 12):
		_arc(pole, r.size.y * (0.55 + i * 0.092), r, pale)
	for i in range(-7, 8):
		_ray(pole, Vector2.DOWN.rotated(i * 0.075), r, pale)
	_rose(r.get_center(), minf(r.size.x * 0.34, 150.0))
	for i in 7:
		var x := inner + way * (float(i) * 2.0 + 1.0)
		draw_line(Vector2(x, 0), Vector2(x, size.y), Color(0, 0, 0, 0.34 - i * 0.045), 2.0)
	draw_line(Vector2(inner + way, 0), Vector2(inner + way, size.y), Look.BRASS, 2.0)
	draw_line(Vector2(inner + way * 6.0, 0), Vector2(inner + way * 6.0, size.y), Color(Look.BRASS, 0.45), 1.0)

func _arc(pole: Vector2, radius: float, r: Rect2, tone: Color) -> void:
	var half := asin(clampf(r.size.x * 0.5 / radius, 0.0, 1.0))
	draw_arc(pole, radius, PI * 0.5 - half, PI * 0.5 + half, 40, tone, 1.0, true)

func _ray(pole: Vector2, d: Vector2, r: Rect2, tone: Color) -> void:
	var from := pole + d * (-pole.y / d.y)
	var far := pole + d * ((r.end.y - pole.y) / d.y)
	if from.x <= r.position.x or from.x >= r.end.x:
		return
	if far.x < r.position.x or far.x > r.end.x:
		var side := r.position.x if far.x < r.position.x else r.end.x
		far = pole + d * ((side - pole.x) / d.x)
	draw_line(from, far, tone, 1.0, true)

func _rose(c: Vector2, radius: float) -> void:
	if radius < 34.0:
		return
	var brass := Color(Look.BRASS, 0.5)
	draw_circle(c, radius * 1.12, Color(Look.NIGHT, 0.75), true, -1.0, true)
	for k: float in [1.12, 1.05, 0.7]:
		draw_arc(c, radius * k, 0, TAU, 96, brass, 1.2, true)
	for i in 72:
		var d := Vector2.UP.rotated(TAU * i / 72.0)
		draw_line(c + d * radius * (1.05 if i % 6 else 1.0), c + d * radius * 1.12, brass, 1.0, true)
	for ring: Array in [[8, 0.5, 0.11, PI / 8.0], [4, 0.72, 0.15, PI / 4.0], [4, 1.0, 0.18, 0.0]]:
		for i: int in ring[0]:
			var d := Vector2.UP.rotated(TAU * i / ring[0] + ring[3])
			var side: Vector2 = d.orthogonal() * radius * ring[2]
			var tip: Vector2 = c + d * radius * ring[1]
			var knee: Vector2 = c + d * radius * ring[2]
			draw_colored_polygon(PackedVector2Array([c, knee + side, tip]), Color(Look.BRASS, 0.42))
			draw_colored_polygon(PackedVector2Array([c, tip, knee - side]), Color(Look.BRASS, 0.16))
	draw_circle(c, radius * 0.06, Look.BRASS, true, -1.0, true)
