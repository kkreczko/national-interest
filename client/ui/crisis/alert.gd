extends VBoxContainer

var _serial := 0
var _shown := -1

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	Game.refreshed.connect(check)
	check()

func check() -> void:
	if Game.mode() != "play" or not Game.has_game():
		return
	_serial += 1
	var serial := _serial
	var r: Dictionary = await Net.ask("crisis.current", {"country": Game.me()})
	if not is_inside_tree() or serial != _serial or not r.ok:
		return
	Kit.clear(self)
	if r.result.get("open") != null:
		add_child(_card(r.result.open))

func _card(x: Dictionary) -> Control:
	var c := Kit.col(7)
	var icon := TextureRect.new()
	icon.texture = Look.icon("crisis")
	icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	icon.custom_minimum_size = Vector2(30, 30)
	icon.modulate = Look.BRASS
	c.add_child(Kit.row([icon, Kit.para(x.title, 19, Look.IVORY, Look.caps_bold)], 10))
	c.add_child(Kit.para("%s. %s" % [x.phase_name, Kit.t("ui.crisis.left", {"n": I18n.num(float(x.due) - float(x.hour), 0)})], 15, Look.IVORY))
	var enter := Kit.button(Kit.t("ui.crisis.enter"), func() -> void: Game.open_panel.emit("crisis", {}))
	Look.dress(enter, "seal")
	enter.focus_mode = Control.FOCUS_NONE
	enter.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	enter.tooltip_text = Kit.t("ui.crisis.unattended")
	c.add_child(enter)
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.plate("dark", 18, 13))
	p.custom_minimum_size.x = 372
	p.add_child(c)
	if _shown != int(x.id):
		_shown = int(x.id)
		Sound.play("matter.crisis")
		p.modulate.a = 0.0
		p.create_tween().tween_property(p, "modulate:a", 1.0, 0.5)
	return p
