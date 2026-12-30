class_name Areas
extends Control

const GAP := 2.0
const PAD := 7.0
const LEAST := Vector2(44, 34)
const NAMED := 2600.0
const USUAL := 740.0
var items: Array = []
var tone := Look.TEXT
var say := Callable()

static func of(list: Array, ink: Color, words: Callable, tall := 260.0) -> Areas:
	var a := Areas.new()
	a.items = _folded(list.filter(func(x: Dictionary) -> bool: return float(x.value) > 0.0), USUAL * tall)
	a.tone = ink
	a.say = words
	a.custom_minimum_size = Vector2(320, tall)
	a.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	a.mouse_filter = Control.MOUSE_FILTER_PASS
	a.items.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.value) > float(y.value))
	for x: Dictionary in a.items:
		var f := Field.new()
		f.item = x
		f.of = a
		a.add_child(Cards.attach(f, str(x.topic)) if str(x.get("topic", "")) != "" else Cards.skip(f))
	a.resized.connect(a._lay)
	return a

static func _folded(list: Array, room: float) -> Array:
	var whole: float = list.reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)
	var rest := list.filter(func(x: Dictionary) -> bool: return x.get("rest", false))
	if rest.is_empty():
		return list
	var out := list.filter(func(x: Dictionary) -> bool: return not x.get("rest", false) and float(x.value) / whole * room >= NAMED)
	var last: Dictionary = rest[0].duplicate()
	last.value = whole - out.reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)
	return out + [last]

func _lay() -> void:
	var whole: float = items.reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)
	if whole <= 0.0 or size.x < 1.0:
		return
	var room := Rect2(Vector2.ZERO, size)
	var per := size.x * size.y / whole
	var at := 0
	while at < items.size():
		var side := minf(room.size.x, room.size.y)
		var n := 1
		while at + n < items.size() and _worst(at, n + 1, per, side) <= _worst(at, n, per, side):
			n += 1
		var sum := 0.0
		for i in n:
			sum += float(items[at + i].value) * per
		var deep := sum / maxf(side, 1e-6)
		var along := 0.0
		for i in n:
			var long := float(items[at + i].value) * per / maxf(deep, 1e-6)
			var r := Rect2(room.position + Vector2(0, along), Vector2(deep, long)) if room.size.x >= room.size.y else Rect2(room.position + Vector2(along, 0), Vector2(long, deep))
			var c: Control = get_child(at + i)
			c.position = r.position.round()
			c.size = (r.end.round() - c.position - Vector2(GAP, GAP)).max(Vector2.ONE)
			c.queue_redraw()
			along += long
		if room.size.x >= room.size.y:
			room = Rect2(room.position + Vector2(deep, 0), room.size - Vector2(deep, 0))
		else:
			room = Rect2(room.position + Vector2(0, deep), room.size - Vector2(0, deep))
		at += n

func _worst(at: int, n: int, per: float, side: float) -> float:
	var sum := 0.0
	for i in n:
		sum += float(items[at + i].value) * per
	var most := float(items[at].value) * per
	var least := float(items[at + n - 1].value) * per
	return maxf(side * side * most / (sum * sum), sum * sum / (side * side * maxf(least, 1e-9)))

func table() -> Array:
	return [[Kit.t("shell.export.name"), Export.value(self), Kit.t("shell.export.shown")]] + items.map(func(x: Dictionary) -> Array: return [str(x.name), float(x.value), str(say.call(float(x.value)))])

class Field extends Control:
	var item := {}
	var of: Areas

	func _ready() -> void:
		mouse_filter = Control.MOUSE_FILTER_PASS
		mouse_entered.connect(queue_redraw)
		mouse_exited.connect(queue_redraw)

	func _draw() -> void:
		var ground: Color = Look.RULE if item.get("rest", false) else of.tone
		if get_global_rect().has_point(get_global_mouse_position()):
			ground = ground.lightened(0.12)
		draw_rect(Rect2(Vector2.ZERO, size), ground)
		if size.x < LEAST.x or size.y < LEAST.y:
			return
		var ink := Look.TEXT if item.get("rest", false) else Look.OVER
		var room := size.x - PAD * 2.0
		for tall: int in [13, 11]:
			var step := tall + 3.0
			var words := _wrap(str(item.name), room, int((size.y - PAD * 2.0) / step) - 1, tall)
			if words.is_empty():
				continue
			var y := PAD + tall - 1.0
			for w: String in words:
				draw_string(Look.ui_medium, Vector2(PAD, y), w, HORIZONTAL_ALIGNMENT_LEFT, -1, tall, ink)
				y += step
			var sum: String = of.say.call(float(item.value))
			if Look.condensed_bold.get_string_size(sum, HORIZONTAL_ALIGNMENT_LEFT, -1, tall + 3).x <= room:
				draw_string(Look.condensed_bold, Vector2(PAD, y + 1.0), sum, HORIZONTAL_ALIGNMENT_LEFT, -1, tall + 3, ink)
			return

	func _wrap(name: String, room: float, most: int, tall: int) -> PackedStringArray:
		var out := PackedStringArray()
		for w: String in name.split(" ", false):
			var longer: String = w if out.is_empty() else out[-1] + " " + w
			if _long(longer, tall) <= room and not out.is_empty():
				out[-1] = longer
			elif _long(w, tall) <= room:
				out.append(w)
			else:
				return PackedStringArray()
		return out if out.size() <= most else PackedStringArray()

	func _long(s: String, tall: int) -> float:
		return Look.ui_medium.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, tall).x
