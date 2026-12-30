extends PanelBase

func title() -> String:
	return Kit.t("panel.climate")

func tabs() -> Array:
	return ["disasters", "forecast", "preparedness", "world_disasters"]

func _place(e: Variant) -> int:
	return int(str(e).get_slice(":", 1))

func _region(r: String) -> void:
	Game.open_panel.emit("region", {"region": int(r.get_slice(":", 1))})

func _decisions(list: Array) -> Control:
	var f := Kit.flow([], 6)
	for d in list:
		var label: String = d.name
		if d.params.has("tone"):
			label += ": " + I18n.t("choice.message.tone." + str(d.params.tone))
		elif d.action == "climate.quarantine":
			label += ": " + I18n.percent(float(d.params.level), 0)
		var b := Panels.act(d.action, d.params, label)
		if d.blocked != null:
			b.disabled = true
			b.tooltip_text = I18n.error(str(d.blocked))
		elif d.preview != null:
			var cost: Dictionary = d.preview.cost
			var parts: Array = [Game.action_text(d.action, true)]
			if cost.money > 0:
				parts.append(Kit.t("ui.climate.costs", {"amount": I18n.local(cost.money)}))
			b.tooltip_text = "\n".join(parts)
		f.add_child(b)
	return f
