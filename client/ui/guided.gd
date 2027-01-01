class_name Guided
extends RefCounted

const AFTER := ["turn", "press", "none"]

static func read(key: String, usual: Variant) -> Variant:
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	return cfg.get_value("guide", key, usual)

static func save(key: String, value: Variant) -> void:
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	cfg.set_value("guide", key, value)
	cfg.save(I18n.SETTINGS)

static func after() -> String:
	var x := str(read("after", AFTER[0]))
	return x if x in AFTER else AFTER[0]

static func show() -> void:
	match after():
		"turn": Game.open_panel.emit("guide", {"tab": "turn"})
		"press": Game.open_panel.emit("press", {})

static func on() -> bool:
	return bool(read("tasks", true))

static func turn(v: bool) -> void:
	save("tasks", v)
	Game.guide_switched.emit()

static func begin() -> void:
	if on():
		Game.open_panel.emit("guide", {"tab": "tasks"})
