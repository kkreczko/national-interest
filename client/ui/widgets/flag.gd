class_name Flag
extends Control

var country := 0
var _image: Texture2D

static func create(c: int, width := 26.0) -> Flag:
	var f := Flag.new()
	f.country = c
	f.custom_minimum_size = Vector2(width, roundf(width * 0.68))
	f.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	f._image = Look.flag(str(Game.defs.countries[c].iso2))
	return f

func _draw() -> void:
	var r := Rect2(Vector2.ZERO, size)
	if _image:
		var s := Vector2(_image.get_size())
		var cut := s.x * size.y / size.x
		draw_texture_rect_region(_image, r, Rect2(0, (s.y - cut) / 2, s.x, cut), Color(0.95, 0.93, 0.88))
	else:
		var base := Color(str(Game.defs.countries[country].color))
		var kind := absi(str(Game.defs.countries[country].iso3).hash())
		var pale := Color(0.95, 0.93, 0.88)
		var dark := base.darkened(0.55)
		var bands: Array = [[base, pale, base], [base, pale, dark], [dark, base, pale], [pale, base, pale]][kind % 4]
		for i in 3:
			draw_rect(Rect2(Vector2(0, size.y * i / 3.0), Vector2(size.x, size.y / 3.0)) if kind / 4 % 2 == 0 else Rect2(Vector2(size.x * i / 3.0, 0), Vector2(size.x / 3.0, size.y)), bands[i])
	draw_rect(r.grow(-0.5), Look.TEXT, false, 1.0)
