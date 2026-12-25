class_name SoundAudition
extends VBoxContainer

var _now := Kit.para("", 16, Look.TEXT, Look.serif_italic)
var _run := 0
var _buttons := {}

func _ready() -> void:
	add_theme_constant_override("separation", 10)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_child(Kit.dim(Kit.t("sound.audition.about"), 15))
	var all := []
	for family in Sound.table.families:
		if family != "ambience":
			all.append_array(Sound.table.families[family])
	add_child(Kit.row([Sound.mark(Kit.button(Kit.t("sound.audition.all"), func() -> void: _sequence(all), true), ""), Sound.mark(Kit.button(Kit.t("sound.audition.stop"), _stop), "")]))
	add_child(_now)
	for family in Sound.table.families:
		var cues: Array = Sound.table.families[family]
		add_child(Kit.row([Kit.wide(Kit.heading(Kit.t("sound.family." + family))), Sound.mark(Kit.link(Kit.t("sound.audition.family"), func() -> void: _sequence(cues), 15), "")]))
		var f := Kit.flow([], 6)
		for cue in cues:
			var b := Kit.button(Kit.t("cue." + cue), func() -> void: _one(cue))
			Sound.mark(b, "")
			_buttons[cue] = b
			f.add_child(b)
		add_child(f)

func _exit_tree() -> void:
	_run += 1
	for cue in Sound.table.families.ambience:
		_loop(cue, false)

func _loop(cue: String, on: bool) -> void:
	if on:
		Sound.trial[cue] = true
	else:
		Sound.trial.erase(cue)

func _show(cue: String) -> void:
	_now.text = "%s · %s s" % [Kit.t("cue." + cue), I18n.num(Sound.length(cue), 1)] if cue != "" else ""
	for k in _buttons:
		_buttons[k].modulate = Color(1.0, 0.86, 0.6) if k == cue else Color.WHITE

func _stop() -> void:
	_run += 1
	Sound.stop()
	for cue in Sound.table.families.ambience:
		_loop(cue, false)
	_show("")

func _one(cue: String) -> void:
	_stop()
	_start(cue)

func _start(cue: String) -> void:
	_show(cue)
	if Sound.table.cues[cue].has("loop"):
		_loop(cue, true)
	else:
		Sound.strike(cue)

func _sequence(cues: Array) -> void:
	_stop()
	var mine := _run
	for cue in cues:
		_start(cue)
		await get_tree().create_timer(5.0 if Sound.table.cues[cue].has("loop") else Sound.length(cue) + 0.3).timeout
		if mine != _run or not is_inside_tree():
			return
		_loop(cue, false)
	_show("")
