class_name Stage
extends Control

const BOOK := 2.0
const FIELD := 16.0 / 9.0
var _limit := BOOK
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
	_room.clip_contents = true
	_room.add_to_group(Toasts.STAGE)
	add_child(_room)
	Screen.frame(_room, _limit)
	resized.connect(queue_redraw)

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Look.DESK_DEEP)
