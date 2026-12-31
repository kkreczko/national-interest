class_name Page
extends PanelContainer

signal closing
signal grown
signal filled
const CHROME := 58.0
const GROWTH := 180.0
var key := ""
var panel: PanelBase
var base := 640.0
var wide := 640.0

static func create(name: String, a: Dictionary, across: float) -> Page:
	var p := Page.new()
	p.key = name
	p.base = across
	p.wide = across
	var s := Look.box(Look.SHEET, Color.TRANSPARENT, 0, 0)
	s.content_margin_left = 28
	s.content_margin_right = 14
	s.content_margin_top = 20
	s.content_margin_bottom = 0
	p.add_theme_stylebox_override("panel", s)
	p.clip_contents = true
	p.fill(a)
	return p

func fill(a: Dictionary) -> void:
	Kit.clear(self)
	wide = base
	panel = load("res://ui/panels/%s.gd" % key).new()
	panel.args = a
	panel.tab = a.get("tab", "")
	panel.bare = not Book.find(key).is_empty()
	panel.done.connect(filled.emit)
	add_child(panel)
	panel.body.minimum_size_changed.connect(_stretch, CONNECT_DEFERRED)

func _stretch() -> void:
	if not is_instance_valid(panel):
		return
	filled.emit()
	var need := minf(ceilf(panel.body.get_combined_minimum_size().x) + CHROME, base + GROWTH)
	if need > wide:
		wide = need
		grown.emit()
