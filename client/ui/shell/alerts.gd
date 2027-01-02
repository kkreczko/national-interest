class_name Alerts
extends HBoxContainer

const CELL := 46.0
const SIGNS := {"budget": "coins", "economy": "growth", "exchange": "growth", "tech": "tube", "society": "people", "climate": "flood", "foreign": "globe", "intel": "eye", "military": "shield", "cabinet": "state", "law": "ballot", "powers": "scales", "people": "man", "inbox": "envelope", "country": "globe", "region": "house"}
var list: Array = []
var room := 0.0
var _serial := 0

class Cell extends Button:
	var mark := ""
	var ink := Look.TEXT
	var weight := 0.0
	var more := 0

	func _init() -> void:
		focus_mode = Control.FOCUS_NONE
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		custom_minimum_size = Vector2(CELL - 4.0, CELL - 4.0)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		for st in ["normal", "hover", "pressed"]:
			add_theme_stylebox_override(st, Look.empty())

	func _draw() -> void:
		draw_rect(Rect2(Vector2.ZERO, size), Look.NIGHT_RULE if is_hovered() else Look.CARD)
		if more > 0:
			draw_string(Look.ui_bold, Vector2(0, size.y * 0.5 + 6.0), "+%d" % more, HORIZONTAL_ALIGNMENT_CENTER, size.x, 18, Look.TEXT)
			return
		var tall := 26.0
		Sign.put(self, mark, Vector2((size.x - Sign.wide(mark, tall)) * 0.5, 6.0), tall, ink)
		draw_rect(Rect2(0, size.y - 4.0, size.x * clampf(weight, 0.0, 1.0), 4.0), Look.fill(Look.RED))

func _ready() -> void:
	add_theme_constant_override("separation", 4)
	Game.refreshed.connect(check)
	check()

func check() -> void:
	_serial += 1
	var now := _serial
	var got: Array = await Way.alerts() if Game.has_game() and Game.mode() == "play" else [false, []]
	if now != _serial or not is_inside_tree():
		return
	list = got[1]
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.weight) > float(b.weight))
	_fill()

static func _mark(x: Dictionary) -> String:
	return str(x.kind) if Sign.shapes().has(str(x.kind)) else str(SIGNS.get(str(x.open.page).get_slice("/", 0) if x.get("open") is Dictionary else "", "siren"))

static func _ink(x: Dictionary) -> Color:
	var page := str(x.open.page) if x.get("open") is Dictionary else ""
	var at := Book.find(page.get_slice("/", 0), page.get_slice("/", 1) if page.contains("/") else "") if page != "" else []
	return Look.TEXT if at.is_empty() else Book.ink(at[0].id)

static func sign_of(x: Dictionary, tall: float) -> Control:
	return Sign.of(_mark(x), tall, _ink(x))

func fit(wide: float) -> void:
	if not is_equal_approx(room, wide):
		room = wide
		_fill()

func _fill() -> void:
	Kit.clear(self)
	var fits := maxi(1, floori((room + 4.0) / CELL))
	var shown := list.size() if list.size() <= fits else fits - 1
	for x: Dictionary in list.slice(0, shown):
		var c := Cell.new()
		c.mark = _mark(x)
		c.ink = _ink(x)
		c.weight = float(x.weight)
		c.pressed.connect(func() -> void: Way.go(x))
		add_child(Cards.tell(c, "own.alert." + str(x.id), {"kind": "term", "name": str(x.title), "about": str(x.text)}))
	if shown < list.size():
		var rest := list.slice(shown)
		var c := Cell.new()
		c.more = rest.size()
		c.pressed.connect(func() -> void: Game.open_panel.emit("decisions", {}))
		add_child(Cards.tell(c, "own.alert.more", {"kind": "term", "name": Kit.t("alerts.more"), "about": "\n".join(rest.map(func(x: Dictionary) -> String: return str(x.title)))}))
	visible = not list.is_empty()
