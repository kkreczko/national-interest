extends PanelBase

var _shares := {}
var _filter := "ready"

func title() -> String:
	return Kit.t("panel.tech")

func tabs() -> Array:
	return ["tech_fields", "tech_breaks", "tech_projects", "tech_races", "tech_ranking"]

func _year(x: float) -> String:
	return String.num(x, 1).pad_decimals(1).replace(".", "," if I18n.lang == "pl" else ".")

func _big(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1)

func _changed(d: Dictionary) -> void:
	var head := Kit.t("shell.tech.split")
	withdraw(head)
	if _shares.is_empty() or not Game.can_act():
		return
	var all := {}
	var sum := 0.0
	for f in d.fields:
		all[f.id] = _shares.get(f.id, f.focus)
		sum += all[f.id]
	if sum <= 0.0:
		return
	var first: String = _shares.keys()[0]
	offer([{"id": "", "title": Kit.t("ui.tech.apply"), "text": Kit.t("ui.tech.new_split", {"n": I18n.percent(sum, 0)}), "main": true, "run": func() -> void:
		var r: Dictionary = await Game.act("tech.focus", {"field": first, "share": minf(all[first] / sum, 0.7), "shares": all})
		if r.get("ok", false):
			_shares.clear()
		reload()}, {"id": "", "title": Kit.t("ui.tech.reset"), "text": "", "run": func() -> void:
		_shares.clear()
		reload()}], head, true)

func _gains(x: Dictionary) -> String:
	var out: Array = []
	for b in x.get("boost", []):
		out.append(Kit.t("ui.tech.years", {"field": b.name, "n": I18n.num(b.years, 1)}))
	for e in x.effects:
		out.append("%s %s%%" % [_big(e.name), Kit.signed(e.change)])
	if x.prestige >= 0.3:
		out.append(Kit.t("ui.tech.prestige", {"n": I18n.num(x.prestige, 1)}))
	return " · ".join(out)
