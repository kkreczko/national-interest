extends PanelBase

func title() -> String:
	return Kit.t("panel.military")

func tabs() -> Array:
	return ["forces", "wars"]

func fill(t: String) -> void:
	if t == "forces":
		await _forces()
	else:
		await _wars()

func _forces() -> void:
	var m: Variant = await get_data("nations.military")
	if m == null:
		return
	if m.get("estimated", false):
		add(Kit.dim(Kit.t("ui.estimated")))
		add(Kit.stat(Kit.t("ui.strength"), I18n.num(m.strength, 0)))
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.strength"), I18n.num(m.strength, 0)),
		Kit.stat(Kit.t("ui.soldiers"), I18n.num(m.personnel / 1000.0, 0) + " " + Kit.t("unit.thousand")),
		Kit.stat(Kit.t("ui.reserves"), I18n.num(m.reserves / 1000.0, 0) + " " + Kit.t("unit.thousand")),
		Kit.stat(Kit.t("ui.warheads"), str(int(m.nukes))) if m.nukes > 0 else Kit.fill(),
	], 28))
	for k in ["training", "morale", "readiness", "supplies", "projection"]:
		add(Kit.meter(Kit.t("military." + k), clampf(m[k], 0, 1), Look.STEEL))
	if m.nukes > 0:
		add(Kit.meter(Kit.t("military.nuke_reliability"), m.nuke_reliability, Look.OCHRE))
	if m.nuke_program > 0:
		add(Kit.meter(Kit.t("military.nuke_program"), m.nuke_program, Look.CINNABAR))
	add(Kit.flow(["mobilize", "exercise", "arms", "war", "join_war", "nuclear_program", "nuclear_test", "nuclear_strike"].map(func(a: String) -> Button: return Panels.act("nations." + a)), 6))
	add(Kit.dim(Kit.t("ui.military.budget")))
	add(Kit.row([Kit.button(Kit.t("ui.policies.security"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "security"}))]))

func _wars() -> void:
	var list: Variant = await get_data("nations.wars")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_wars"), 15))
	for w in list:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.para(w.name, 18, Look.CHALK, Look.ui_bold), Kit.text(I18n.date(int(w.since)) + (" – " + I18n.date(int(w.until)) if w.until != null else ""), 13, Look.CHALK_DIM)]))
		for side in ["attackers", "defenders"]:
			var i := 0 if side == "attackers" else 1
			c.add_child(Kit.row([Kit.text(Kit.t("ui." + side), 14, Look.CHALK_DIM), Kit.flow(w[side].map(func(x: float) -> Control:
				var k := Panels.country(int(x))
				k.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
				return k))]))
			c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.losses") + ": " + I18n.num(w.losses[i], 0) + " " + Kit.t("unit.thousand"), 14)), Kit.text(Kit.t("ui.exhaustion"), 14, Look.CHALK_DIM), Kit.bar(w.exhaustion[i], Look.CINNABAR)]))
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.advantage"))), Kit.signed_bar(w.score / 100.0, 200)]))
		if w.civilian > 0:
			c.add_child(Kit.dim(Kit.t("ui.civilian") + ": " + I18n.num(w.civilian, 0) + " " + Kit.t("unit.thousand")))
		if w.outcome != null:
			c.add_child(Kit.para(w.outcome, 15, Look.OCHRE))
		elif (w.attackers + w.defenders).any(func(x: float) -> bool: return int(x) == Game.me()):
			c.add_child(Panels.act("nations.peace"))
		for f in w.front:
			c.add_child(Kit.row([Kit.wide(Kit.entity("region:%d" % int(f[0]), Game.region_name(int(f[0])), 15)), Kit.bar(f[1], Look.CINNABAR)]))
		add(Kit.card(c))
