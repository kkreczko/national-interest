class_name Bar
extends Control

const UNITS := 10
var value := 0.0:
	set(v):
		value = v
		queue_redraw()
var color := Look.BLUE
var signed := false
var folk := false

func _draw() -> void:
	match Look.form.bars:
		"scale":
			_scaled()
		"solid":
			_solid()
		"units":
			_counted()
		"ticks":
			_ticked()
		_:
			_track()

func _track() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(Look.RULE, 0.38))
	if signed:
		var mid := size.x * 0.5
		var w := clampf(value, -1, 1) * mid
		draw_rect(Rect2(minf(mid, mid + w), 0, absf(w), size.y), color)
		draw_rect(Rect2(mid - 0.5, -1, 1, size.y + 2), Look.TEXT_DIM)
	else:
		draw_rect(Rect2(0, 0, size.x * clampf(value, 0, 1), size.y), color)
		for i in range(1, 4):
			draw_rect(Rect2(size.x * i / 4.0, 0, 1, size.y), Color(Look.SHEET, 0.6))

func _span(top: float, tall: float) -> void:
	var from := size.x * 0.5 if signed else 0.0
	var w := clampf(value, -1.0 if signed else 0.0, 1.0) * (size.x * 0.5 if signed else size.x)
	if absf(value) > 0.0005 and absf(w) < 3.0:
		w = 3.0 * signf(value)
	draw_rect(Rect2(minf(from, from + w), top, absf(w), tall), Look.fill(color))

func _scaled() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.CARD)
	_span(1.0, size.y - 2.0)
	draw_rect(Rect2((roundf(size.x * 0.5) if signed else 0.0) - 0.5, -2, 1, size.y + 4), Look.TEXT)

func _solid() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.NIGHT_RULE)
	_span(0.0, size.y)
	if signed:
		draw_rect(Rect2(size.x * 0.5 - 1.0, -2, 2, size.y + 4), Look.TEXT)

func _ticked() -> void:
	draw_rect(Rect2(0, 0, size.x, size.y - 4.0), Look.NIGHT_RULE)
	_span(0.0, size.y - 4.0)
	for i in 5:
		draw_rect(Rect2(roundf((size.x - 1.0) * i / 4.0), size.y - 3.0, 1, 3), Look.RULE)
	if signed:
		draw_rect(Rect2(roundf(size.x * 0.5) - 1.0, -2, 2, size.y), Look.TEXT)

func _counted() -> void:
	if signed:
		draw_rect(Rect2(0, size.y * 0.5 - 1.0, size.x, 2), Look.RULE)
		_span(1.0, size.y - 2.0)
		draw_rect(Rect2(size.x * 0.5 - 1.5, -2, 3, size.y + 4), Look.TEXT)
		return
	var step := size.x / UNITS
	var full := clampf(value, 0.0, 1.0) * UNITS
	for i in UNITS:
		var part := clampf(full - i, 0.0, 1.0)
		if folk:
			var box := Rect2(i * step + (step - size.y * 0.5) * 0.5, 0, size.y * 0.5, size.y)
			Folk.stand(self, box, i % 2 == 1, Look.RULE, 1.0)
			Folk.stand(self, box, i % 2 == 1, Look.fill(color), part)
		else:
			var box := Rect2(i * step + 1.0, 1.0, step - 2.0, size.y - 2.0)
			draw_rect(box, Look.PAPER_DIM.lerp(Look.RULE, 0.4))
			draw_rect(Rect2(box.position, Vector2(box.size.x * part, box.size.y)), Look.fill(color))
