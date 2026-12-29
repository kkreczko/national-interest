class_name Stands
extends Control

const TALL := 34.0
const FOOT := 20.0
var items: Array = []
var policy := NAN
var reach := 1.0
var low := ""
var high := ""

static func of(list: Array, axis: String, state := NAN, most := 1.0) -> Stands:
	var s := Stands.new()
	s.items = list
	s.policy = state
	s.reach = most
	s.low = I18n.t("axis.%s.low" % axis)
	s.high = I18n.t("axis.%s.high" % axis)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.mouse_filter = Control.MOUSE_FILTER_PASS
	s.resized.connect(s._fit)
	s.custom_minimum_size = Vector2(240, TALL * 2.0 + FOOT)
	return s

func _wide(x: Dictionary) -> float:
	return Sign.wide(str(x.sign), TALL - 2.0) if x.has("sign") else Look.ui_bold.get_string_size(str(x.words), HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x

func _places() -> Array:
	var ends: Array = []
	var out: Array = []
	var order := items.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) < float(b.value))
	for x: Dictionary in order:
		var w := _wide(x)
		var left := clampf(size.x * (0.5 + 0.5 * clampf(float(x.value) / reach, -1.0, 1.0)) - w * 0.5, 0.0, maxf(size.x - w, 0.0))
		var row := ends.find_custom(func(e: float) -> bool: return e <= left)
		if row < 0:
			row = ends.size()
			ends.append(0.0)
		ends[row] = left + w + (2.0 if x.has("sign") else 8.0)
		out.append([x, left, row])
	return out

func _rows() -> int:
	return _places().reduce(func(n: int, p: Array) -> int: return maxi(n, int(p[2]) + 1), 1)

func _fit() -> void:
	custom_minimum_size.y = _rows() * TALL + FOOT
	queue_redraw()

func _draw() -> void:
	var base := size.y - FOOT
	if not is_nan(policy):
		var at := roundf(size.x * (0.5 + 0.5 * clampf(policy / reach, -1.0, 1.0)))
		draw_rect(Rect2(at - 9.0, 0, 18, base), Look.NIGHT_RULE)
	for p: Array in _places():
		var y: float = base - (int(p[2]) + 1) * TALL
		if p[0].has("sign"):
			Sign.put(self, str(p[0].sign), Vector2(p[1], y), TALL - 2.0, p[0].tone)
		else:
			draw_string(Look.ui_bold, Vector2(p[1], y + 18.0), str(p[0].words), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, p[0].tone)
	draw_rect(Rect2(0, base, size.x, 2), Look.RULE)
	draw_rect(Rect2(roundf(size.x * 0.5) - 1.0, base, 2, 6), Look.TEXT)
	Drawn.put(self, Look.ui, Vector2(0, size.y - 3.0), low, HORIZONTAL_ALIGNMENT_LEFT, size.x * 0.5, 13, Look.TEXT_DIM)
	Drawn.put(self, Look.ui, Vector2(size.x * 0.5, size.y - 3.0), high, HORIZONTAL_ALIGNMENT_RIGHT, size.x * 0.5, 13, Look.TEXT_DIM)
