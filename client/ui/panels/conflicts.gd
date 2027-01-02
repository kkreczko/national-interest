extends RefCounted

static func _sum(list: Array, key: String) -> float:
	var s := 0.0
	for m in list:
		s += float(m[key])
	return s

static func _held(list: Array) -> float:
	var s := 0.0
	for m in list:
		if m.band != "militia":
			s += float(m.held)
	return s

static func _where(m: Dictionary) -> Control:
	var f := Kit.flow([], 8)
	for r in m.regions:
		f.add_child(Kit.entity("region:%d" % int(r.region), "%s (%s)" % [Game.region_name(int(r.region)), I18n.percent(r.hold, 0)], 14))
	return f

static func _help(b: Dictionary) -> String:
	var out: Array = []
	if b.troops > 0.0:
		out.append(Kit.t("rebels.help.troops", {"n": I18n.num(b.troops, 0)}))
	if b.money > 0.0:
		out.append(Kit.t("rebels.help.money", {"n": I18n.num(b.money, 1)}))
	if b.arms > 0.0:
		out.append(Kit.t("rebels.help.arms", {"n": I18n.num(b.arms, 1)}))
	if b.training:
		out.append(Kit.t("rebels.help.training"))
	if b.haven:
		out.append(Kit.t("rebels.help.haven"))
	return ", ".join(out)

static func _backing(p: PanelBase, c: Control, m: Dictionary, me: int, own: bool) -> void:
	for b in m.backing:
		var row := Kit.row([Kit.term(Kit.t("rebels.for_state" if b.state else "rebels.for_rebels"), "rebel_backing", 14, Look.TEXT_DIM), Panels.country(int(b.country), 15), Kit.wide(Cards.attach(Kit.para(_help(b), 14), "rebel_backing"))])
		c.add_child(p.pick(row, "backer:%d/%d" % [int(m.id), int(b.country)], "%s: %s" % [m.name, Game.country_name(int(b.country))], [Panels.act("conflict.expose", {"movement": int(m.id), "country": int(b.country)})] if own and not b.state and not b.public and int(m.home) == me else []))

static func _ended(m: Dictionary) -> String:
	return Kit.t("rebels.ended", {"name": m.name, "from": I18n.date(int(m.opened)), "to": I18n.date(int(m.ended)), "end": str(m.end), "dead": I18n.num(float(m.dead[0]) + float(m.dead[1]) + float(m.dead[2]), 0)})
