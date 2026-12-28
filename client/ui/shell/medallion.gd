class_name Medallion
extends Control

var side := 48.0
var _image: Texture2D
var _ground := Look.NIGHT_RULE
var _part := Rect2()

static func state(c: int, wide := 48.0) -> Medallion:
	var m := _new(wide)
	m._image = Look.flag(str(Game.defs.countries[c].iso2))
	if m._image:
		var h := float(m._image.get_height())
		m._part = Rect2((m._image.get_width() - h) * 0.5, 0, h, h)
	return m

static func _new(wide: float) -> Medallion:
	var m := Medallion.new()
	m.side = wide
	m.custom_minimum_size = Vector2(wide, wide)
	m.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	m.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	m.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return m

func _draw() -> void:
	var c := Vector2(side, side) * 0.5
	draw_circle(c, side * 0.5, _ground, true, -1, true)
	if _image == null:
		return
	var points := PackedVector2Array()
	var uvs := PackedVector2Array()
	var full := Vector2(_image.get_size())
	for i in 64:
		var d := Vector2.from_angle(TAU * i / 64.0)
		points.append(c + d * side * 0.5)
		var u := d * 0.5 + Vector2(0.5, 0.5)
		uvs.append((_part.position + _part.size * u) / full)
	draw_colored_polygon(points, Color.WHITE, uvs, _image)
	draw_arc(c, side * 0.5 - 0.5, 0, TAU, 64, _ground, 1.5, true)
