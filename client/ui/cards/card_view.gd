class_name CardView
extends PanelContainer

const WIDTH := 430.0

var topic := ""
var subject := ""
var params := {}
var key := ""
var pinned := 0
var moored := false
var rested := 0.0
var away := 0.0
var far := INF
var near_since := -1000
var place: Callable
var data := {}
var _settle := 0
var _scroll := ScrollContainer.new()
var _box := VBoxContainer.new()
var _spot := Vector2(-6000, -6000)

func _init() -> void:
	custom_minimum_size.x = WIDTH
	position = _spot
	var plate: StyleBox = Look.plate("card", 17, 13)
	add_theme_stylebox_override("panel", plate)
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_box.add_theme_constant_override("separation", 7)
	_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.add_child(_box)
	add_child(_scroll)

func moor() -> void:
	moored = true
	pinned = 1
	custom_minimum_size.x = Cards.dock.size.x
	var s := Look.box(Look.SHEET, Color.TRANSPARENT, 0, 0)
	s.content_margin_left = 20
	s.content_margin_right = 20
	s.content_margin_top = 14
	add_theme_stylebox_override("panel", s)

func _draw() -> void:
	if moored:
		return
	var r := Rect2(Vector2.ZERO, size)
	draw_rect(r.grow(1), Color(Look.INK, 0.75), false, 1.0)
	if pinned > 0:
		draw_rect(r.grow(-2), Look.BRASS, false, 3.0)
		draw_rect(r.grow(-5), Color(Look.INK, 0.4), false, 1.0)

func holds(at: Vector2) -> bool:
	return _settle == 0 and get_global_rect().grow(10).has_point(at)

func fill(d: Dictionary) -> void:
	data = d
	Kit.clear(_box)
	var home := "country:%d" % Game.me()
	set_meta("card_subject", str(d.get("home", subject if subject != "" else home)))
	CardBody.build(_box, d, topic, subject)
	var spec := _pin(d)
	var foot := Kit.flow([], 6)
	if d.get("why", false):
		foot.add_child(_foot("why.open", func() -> void: Game.open_panel.emit("chronicle", {"tab": "why", "figure": topic, "subject": str(d.get("subject", ""))})))
	if d.has("entry"):
		foot.add_child(_foot("guide.compendium.open", func() -> void: Game.open_panel.emit("guide", d.entry.merged({"tab": "compendium"}))))
	if not spec.is_empty():
		foot.add_child(_foot("wall.pin", func() -> void: Game.pinned.emit(spec)))
	if foot.get_child_count() > 0 and _box.get_child_count() > 0:
		_box.add_child(foot)
		_box.move_child(foot, -2)
	else:
		foot.free()
	if moored and _box.get_child_count() > 0:
		_box.get_child(-1).visible = false
	_settle = 4

func _foot(key: String, f: Callable) -> Button:
	var b := Kit.button(Kit.t(key), f)
	b.add_theme_font_size_override("font_size", 14)
	return b

func _process(_dt: float) -> void:
	if _settle == 0:
		return
	_settle -= 1
	var room := Cards.dock.size.y - 20.0 if moored else get_parent_control().size.y - 60.0
	_scroll.custom_minimum_size.y = minf(_box.get_combined_minimum_size().y, room)
	reset_size()
	if _settle == 0:
		if _spot.x < -5000:
			_spot = place.call()
		position = Vector2(_spot.x, clampf(_spot.y, 8.0, maxf(8.0, get_parent_control().size.y - size.y - 8.0))) if not moored else Cards.dock.position
		queue_redraw()

func _pin(d: Dictionary) -> Dictionary:
	if Cards.told.has(topic) or not params.is_empty():
		return {}
	if topic.get_slice(":", 0) in ["person", "firm", "region", "country"]:
		return {"kind": "entity", "entity": topic}
	var v: Dictionary = d.get("value", {})
	if d.get("kind") != "metric" or not v.has("now") and not v.has("text"):
		return {}
	var out := {"kind": "figure", "topic": topic}
	if subject != "" and subject != "country:%d" % Game.me():
		out.subject = subject
	if d.has("panel"):
		out.from = {"panel": str(d.panel.id), "tab": str(d.panel.get("tab", ""))}
	return out
