class_name PanelBase
extends VBoxContainer

var tab := ""
var args := {}
var bare := false
var body := VBoxContainer.new()
var _serial := 0

func title() -> String:
	return ""

func tabs() -> Array:
	return []

func fill(_t: String) -> void:
	pass

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	var all := tabs()
	if tab == "" and not all.is_empty():
		tab = all[0]
	if bare:
		pass
	elif all.size() > 1 and Look.plain:
		add_child(TabRow.create(all, tab, func(t: String) -> void:
			tab = t
			reload(), str(get_script().resource_path).get_file().get_basename()))
	elif all.size() > 1:
		var bar := Kit.flow([], 2)
		var group := ButtonGroup.new()
		for t in all:
			var b := Button.new()
			b.text = Kit.t("tab." + t)
			b.toggle_mode = true
			b.button_group = group
			b.button_pressed = t == tab
			b.add_theme_font_override("font", Look.caps)
			b.add_theme_font_size_override("font_size", 18)
			b.add_theme_stylebox_override("normal", _tab(Color.TRANSPARENT))
			b.add_theme_stylebox_override("hover", _tab(Look.RULE))
			b.add_theme_stylebox_override("pressed", _tab(Look.RED))
			b.add_theme_stylebox_override("hover_pressed", _tab(Look.RED))
			b.add_theme_color_override("font_color", Look.TEXT_DIM)
			b.add_theme_color_override("font_pressed_color", Look.TEXT)
			b.add_theme_color_override("font_hover_pressed_color", Look.TEXT)
			b.pressed.connect(func() -> void:
				tab = t
				reload())
			bar.add_child(b)
		add_child(bar)
		add_child(Kit.line())
	body.add_theme_constant_override("separation", 12)
	add_child(Kit.scroll(body))
	reload()

func _tab(c: Color) -> StyleBoxFlat:
	var s := Look.box(Color.TRANSPARENT, Color.TRANSPARENT, 0, 5)
	s.content_margin_left = 9
	s.content_margin_right = 9
	s.border_color = c
	s.border_width_bottom = 3
	return s

func reload() -> void:
	_serial += 1
	var now := _serial
	var old := body.get_children()
	for c in old:
		c.set_meta("old", true)
	if not bare or not await Pages.fill(self, tab):
		await fill(tab)
	if now != _serial and is_inside_tree():
		return
	for c in body.get_children():
		if c.has_meta("old"):
			body.remove_child(c)
			c.queue_free()

func serial() -> int:
	return _serial

func get_data(method: String, params := {}) -> Variant:
	var now := _serial
	var q := params.duplicate()
	if not q.has("country"):
		q.country = Game.me()
	var r: Dictionary = await Net.ask(method, q)
	if not is_inside_tree() or now != _serial:
		return null
	if not r.ok:
		add(Kit.para(r.error, 15, Look.AMBER))
		return null
	return r.result

func add(c: Control) -> Control:
	body.add_child(c)
	return c

func section(s: String, topic := "") -> void:
	add(Kit.gap(2))
	if Look.form.section > 0.0:
		add(Kit.rule())
	add(Kit.heading(s, topic))
