class_name GameMenu
extends VBoxContainer

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	var name := LineEdit.new()
	name.text = "%s %s" % [Game.status.meta.name, I18n.date(Game.date())]
	add_child(Kit.row([Kit.wide(name), Kit.button(Kit.t("ui.save"), func() -> void:
		var r: Dictionary = await Net.ask("game.save", {"name": name.text, "played": Game.played()})
		Game.notice.emit(Kit.t("ui.saved") if r.ok else r.error, not r.ok))]))
	if Game.me() >= 0 and not Game.busy:
		add_child(Kit.button(Kit.t("finale.open"), func() -> void: Game.open_panel.emit("finale", {})))
	add_child(Kit.button(Kit.t("ui.settings"), func() -> void: Game.open_panel.emit("settings", {})))
	add_child(Kit.button(Kit.t("ui.to_menu"), func() -> void:
		await Net.ask("game.save", {"name": name.text, "played": Game.played()})
		Game.status = {}
		Game.game_changed.emit()))
	add_child(Kit.button(Kit.t("ui.quit"), func() -> void:
		await Net.ask("game.save", {"name": name.text, "played": Game.played()})
		get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
		get_tree().quit()))
