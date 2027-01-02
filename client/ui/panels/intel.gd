extends PanelBase

const BAD := ["fear", "radicalism", "protest", "tension"]

func title() -> String:
	return Kit.t("panel.intel")

func tabs() -> Array:
	return ["agencies", "information", "operations", "web", "new_operation", "defence", "warnings", "findings", "files", "sharing"]

func _mood(d: Dictionary) -> void:
	if d.pressure == null:
		return
	var rows := []
	for k in d.pressure:
		if absf(float(d.pressure[k])) >= 0.002:
			rows.append(k)
	if rows.is_empty() and d.toward.is_empty():
		return
	section(Kit.t("ui.info.pressure"))
	add(Kit.dim(Kit.t("ui.info.pressure.about"), 14))
	for k in rows:
		add(_effect(k, float(d.pressure[k])))
	for x in d.toward.slice(0, 5):
		add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.signed_bar(float(x.value) * 8.0), Kit.fixed(Kit.number(Kit.signed(x.value), Look.score(signf(x.value))), 56)]))

func _effect(k: String, x: float) -> Control:
	var good := -1.0 if k in BAD else 1.0
	var b := Kit.signed_bar(x * 8.0)
	b.color = Look.GREEN if x * good > 0 else Look.RED
	return Kit.row([Kit.wide(Kit.text(Kit.t("info.feel." + k), 15)), b, Kit.fixed(Kit.number(Kit.signed(x), Look.score(signf(x * good))), 56)])
