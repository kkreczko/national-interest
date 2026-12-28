class_name CallWindow
extends VBoxContainer

signal closed
signal passed
var inbox: Inbox
var last := false
var _queue: Array = []
var _all := 0

static func create(from: Inbox, ids: Array, ending := false) -> CallWindow:
	var w := CallWindow.new()
	w.inbox = from
	w._queue = ids
	w._all = ids.size()
	w.last = ending
	return w

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inbox.changed.connect(_fill)
	_fill()

func _fill() -> void:
	while not _queue.is_empty() and not inbox.calls.any(func(x: Dictionary) -> bool: return x.id == _queue[0]):
		_queue.pop_front()
	if _queue.is_empty():
		(passed if last else closed).emit()
		return
	Kit.clear(self)
	var x: Dictionary = inbox.calls.filter(func(y: Dictionary) -> bool: return y.id == _queue[0])[0]
	if _all > 1 and Look.look != "d":
		add_child(Kit.dim(Kit.t("ui.inbox.many", {"k": _all - _queue.size() + 1, "n": _all}), 14))
	add_child(CallSheet.build(x, func() -> void: pass))
	var next := Kit.button(Kit.t("ui.inbox.pass" if last else "ui.inbox.later"), func() -> void:
		Inbox.put_off(str(x.id))
		_queue.pop_front()
		_fill())
	next.tooltip_text = Kit.t("ui.inbox.pass_tip" if last else "ui.inbox.later_tip")
	add_child(Kit.row([Kit.fill(), next]))
