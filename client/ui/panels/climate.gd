extends PanelBase

func title() -> String:
	return Kit.t("panel.climate")

func tabs() -> Array:
	return ["disasters", "forecast", "preparedness", "world_disasters"]

func _place(e: Variant) -> int:
	return int(str(e).get_slice(":", 1))

func _region(r: String) -> void:
	Game.open_panel.emit("region", {"region": int(r.get_slice(":", 1))})

func _decisions(list: Array) -> Array:
	return list.map(func(d: Dictionary) -> Dictionary:
		var label: String = d.name
		if d.params.has("tone"):
			label += ": " + I18n.t("choice.message.tone." + str(d.params.tone))
		elif d.action == "climate.quarantine":
			label += ": " + I18n.percent(float(d.params.level), 0)
		return {"id": d.action, "title": label, "text": Deed.said(d.action), "order": {"action": d.action, "params": d.params}, "blocked": d.blocked})
