class_name FigureButton
extends VBoxContainer

var metric := ""
var key := ""
var _reasons: Array = []

func _ready() -> void:
	add_theme_constant_override("separation", -3)
	size_flags_vertical = Control.SIZE_SHRINK_CENTER
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	mouse_filter = Control.MOUSE_FILTER_STOP
	for c in get_children():
		c.mouse_filter = Control.MOUSE_FILTER_IGNORE
		c.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	tooltip_text = key
	mouse_entered.connect(_load)

func _load() -> void:
	if metric == "" or not _reasons.is_empty():
		return
	var r: Dictionary = await Net.ask("world.explain", {"country": Game.me(), "metric": metric, "months": 12})
	if r.ok:
		_reasons = r.result

func _make_custom_tooltip(_t: String) -> Object:
	var c := Kit.col(6)
	c.custom_minimum_size.x = 380
	c.add_child(Kit.text(Kit.t("top." + key), 17, Look.CHALK, Look.ui_bold))
	c.add_child(Kit.dim(Kit.t("top.%s.about" % key)))
	if not _reasons.is_empty():
		c.add_child(Kit.text(Kit.t("ui.why_year"), 14, Look.CHALK_DIM))
		c.add_child(Kit.reasons(_reasons.slice(0, 7)))
	return c
