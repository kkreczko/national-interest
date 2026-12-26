class_name LessonList
extends VBoxContainer

var _busy := false
var _state := Kit.col(6)
var _shelf := Kit.col(16)

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 12)
	add_child(Kit.para(Kit.t("lessons.about"), 15, Look.TEXT_DIM))
	add_child(_state)
	add_child(Kit.scroll(_shelf))
	Net.pushed.connect(_on_push)
	var r: Dictionary = await Net.ask("lesson.list")
	if not is_inside_tree():
		return
	if not r.ok:
		_shelf.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	for l in r.result:
		_shelf.add_child(_entry(l))

func _exit_tree() -> void:
	if Net.pushed.is_connected(_on_push):
		Net.pushed.disconnect(_on_push)

func _entry(l: Dictionary) -> Control:
	var c := Kit.col(4)
	c.add_child(Kit.para(I18n.pick(l.name), 21, Look.TEXT, Look.caps_bold))
	c.add_child(Kit.para(I18n.pick(l.about), 15))
	if l.problem != null:
		c.add_child(Kit.para(I18n.error(str(l.problem)), 14, Look.AMBER))
	var facts := Kit.t("lessons.facts", {"tasks": int(l.tasks), "minutes": int(l.minutes), "year": int(l.start)})
	var go := Kit.button(Kit.t("lessons.begin"), func() -> void: _begin(str(l.id)), true)
	go.disabled = l.problem != null
	c.add_child(Kit.row([Kit.wide(Kit.dim(facts, 14)), go]))
	return Kit.card(c)

func _begin(id: String) -> void:
	if _busy:
		return
	_busy = true
	_progress(0.0)
	var r: Dictionary = await Game.open_lesson(id)
	_busy = false
	if not r.ok and is_inside_tree():
		Kit.clear(_state)

func _on_push(kind: String, data: Variant) -> void:
	if kind == "lesson" and data is Dictionary and data.get("preparing", false):
		_progress(float(data.done) / maxf(float(data.total), 1.0))

func _progress(k: float) -> void:
	Kit.clear(_state)
	_state.add_child(Kit.para(Kit.t("lessons.preparing"), 15, Look.AMBER))
	var bar := Kit.bar(k, Look.BLUE, 10, 200)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_state.add_child(bar)
