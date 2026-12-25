class_name SoundMixer
extends VBoxContainer

const SAMPLES := {"Master": "turn.done", "Effects": "state.stamp", "Interface": "ui.confirm"}

func _ready() -> void:
	add_theme_constant_override("separation", 14)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for bus in Sound.BUSES:
		add_child(_slider(bus))
	var away := CheckButton.new()
	away.text = Kit.t("sound.hush")
	away.button_pressed = Sound.hush
	away.toggled.connect(func(on: bool) -> void:
		Sound.hush = on
		Sound.save())
	add_child(away)

func _slider(bus: String) -> Control:
	var value := Kit.fixed(Kit.number(I18n.percent(Sound.volume[bus], 0)), 58)
	var s := HSlider.new()
	s.min_value = 0.0
	s.max_value = 1.0
	s.step = 0.01
	s.value = Sound.volume[bus]
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	s.value_changed.connect(func(v: float) -> void:
		Sound.set_volume(bus, v)
		value.text = I18n.percent(v, 0))
	s.drag_ended.connect(func(_c: bool) -> void:
		Sound.save()
		if SAMPLES.has(bus):
			Sound.strike(SAMPLES[bus]))
	var about := Kit.col(0)
	about.add_child(Kit.text(Kit.t("sound.bus." + bus.to_lower())))
	about.add_child(Kit.dim(Kit.t("sound.bus.%s.about" % bus.to_lower()), 13))
	return Kit.row([Kit.wide(about, 1.2), Kit.wide(s), value], 16)
