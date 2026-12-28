extends Node

const Watch := preload("res://dev/watch.gd")

func _ready() -> void:
	Watch.start()
	add_child(load("res://ui/ui.tscn").instantiate())
	Game.notice.connect(func(t: String, bad: bool) -> void: print("MESSAGE ", "WRONG " if bad else "", t))
	Game.defs_ready.connect(_run)
	Net.start_local()

func _run() -> void:
	var count := 0
	for setup in OS.get_environment("NI_SWEEP").split(",", false):
		var iso := setup.get_slice(":", 0)
		var mode := setup.get_slice(":", 1) if setup.contains(":") else "play"
		for lang in ["pl", "en"]:
			I18n.lang = lang
			I18n.changed.emit()
			await Game.new_game({"mode": mode, "country": iso, "lang": lang, "turn_months": 3, "seed": 7, "name": "Sweep"})
			for i in int(OS.get_environment("NI_TURNS")):
				Game.end_turn()
				await Game.turn_finished
			var first: Dictionary = await Net.ask("world.country", {"country": Game.me()})
			var region := int(str(first.result.regions[0].id)) if first.ok and first.result.get("regions", []).size() > 0 else 0
			var people: Dictionary = await Net.ask("people.list", {"country": Game.me(), "limit": 1})
			var person := str(people.result.people[0].id) if people.ok and people.result.get("people", []).size() > 0 else ""
			for name in load("res://ui/ui.gd").PANELS:
				var probe: PanelBase = load("res://ui/panels/%s.gd" % name).new()
				var all: Array = probe.tabs()
				probe.free()
				if all.is_empty():
					all = [""]
				for t in all:
					var a := {"tab": t, "country": Game.me(), "region": region}
					if t == "card":
						a.person = person
					print("PANEL ", iso, " ", mode, " ", lang, " ", name, "/", t)
					Game.open_panel.emit(name, a)
					await get_tree().create_timer(0.35).timeout
					count += 1
	print("sweep finished, views: ", count)
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree())
