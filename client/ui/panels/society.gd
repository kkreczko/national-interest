extends PanelBase

func title() -> String:
	return Kit.t("panel.society")

func tabs() -> Array:
	return ["opinion", "groups", "services", "population", "faith", "health", "hospitals", "justice", "generations"]

func _actions(prefix: String) -> Array:
	return Game.defs.actions.filter(func(a: Dictionary) -> bool: return str(a.id).begins_with(prefix) and not a.editor).map(func(a: Dictionary) -> Button: return Panels.act(a.id))

func _groups() -> void:
	var s: Variant = await get_data("society.overview")
	if s == null:
		return
	add(Kit.dim(Kit.t("ui.groups.about"), 15))
	for g in s.groups:
		var c := Kit.col(5)
		c.add_child(Kit.told([Kit.wide(Kit.text(g.name, 17, Look.TEXT, Look.ui_bold)), Kit.text(I18n.num(g.size / 1000.0, 1) + " " + Kit.t("unit.million"), 14, Look.TEXT_DIM)], "group." + str(g.kind)))
		c.add_child(Kit.meter(Kit.t("metric.approval"), g.approval, Look.GREEN if g.approval >= 0.45 else Look.RED, "", "group_approval/" + str(g.kind)))
		c.add_child(Kit.meter(Kit.t("metric.mood"), g.mood, Look.BLUE, "", "group_mood/" + str(g.kind)))
		c.add_child(Kit.meter(Kit.t("ui.radicalism"), g.radicalism, Look.RED, "", "group_radicalism/" + str(g.kind)))
		c.add_child(Compass.of(g.views, s.stance))
		add(Kit.card(c))

func _moves(p: Dictionary) -> void:
	section(Kit.t("ui.people.moves"), "net_migration")
	add(Cards.skip(Kit.para(Kit.t("ui.people.moves.sum", {"a": _people(p.came), "b": _people(p.left), "c": _people(p.abroad)}), 15)))
	for k in ["from", "to"]:
		if p[k].is_empty():
			continue
		var rows: Array = []
		for x in p[k]:
			rows.append([Panels.country(int(str(x.country).get_slice(":", 1)), 14), _plain(_people(x.people)), _plain(_people(x.came)), _plain(_people(x.back))])
		add(Kit.dim(Kit.t("ui.people." + k), 14))
		add(Kit.table([Kit.t("ui.people.head.country"), Kit.t("ui.people.head.people"), Kit.t("ui.people.head.came"), Kit.t("ui.people.head.back")], rows, [1.4, 1.0, 1.0, 1.0], ["net_migration", "net_migration", "net_migration", "net_migration"]))

func _plain(s: String) -> Control:
	return Cards.skip(Kit.number(s, Look.TEXT, 14))

func _shelter(r: Dictionary, lists := true) -> void:
	var mln := func(x: Variant) -> String: return I18n.num(float(x) / 1000.0, 2) + " " + Kit.t("unit.million")
	if float(r.cost) > 0.0 or float(r.camps) > 0.0:
		add(Kit.told([Kit.wide(Kit.text(Kit.t("ui.society.refuge_cost"), 15)), Kit.number(I18n.local(float(r.cost)))], "refuge_cost"))
	if float(r.closed) > 0.05:
		add(Kit.dim(Kit.t("ui.society.border_shut"), 14))
	for x in r.hosted.slice(0, 6) if lists else []:
		add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(mln.call(x.people), Look.TEXT_DIM, 14, "refugees_from/" + str(x.country).get_slice(":", 1))]))
	if lists and not r.ours.is_empty():
		add(Kit.dim(Kit.t("ui.society.ours_abroad"), 14))
		for x in r.ours.slice(0, 6):
			add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.number(mln.call(x.people), Look.TEXT_DIM, 14, "refugees_to/" + str(x.country).get_slice(":", 1))]))
	for x in r.danger.slice(0, 5):
		add(Kit.row([Kit.wide(Kit.entity(str(x.region), str(x.name), 15)), Cards.attach(Kit.bar(x.danger, Look.RED), "region.danger", str(x.region))]))
	if Game.can_act():
		offer([["open", 0.0], ["camps", 0.003], ["close", 0.0]].map(func(m: Array) -> Control: return Panels.act("society.refugees", {"method": m[0], "budget": m[1]}, Kit.t("choice.refugees.method." + str(m[0])))), Kit.t("ui.society.refuge"))

func _bill(x: Dictionary, name: String) -> Control:
	return Cards.attach(Kit.button(Kit.t("ui.justice.bill"), func() -> void:
		var title := Kit.t("ui.justice.amnesty") + ": " + name
		Game.open_panel.emit("sheet", {"title": title, "inner": LawVote.create({"title": title, "text": "", "ops": [{"op": "amnesty", "who": x.who, "share": 1.0, "months": int(x.months)}], "changes": []})})), "amnesty")

func _people(x: Variant) -> String:
	var n := float(x)
	return I18n.num(n / 1000.0, 2) + " " + Kit.t("unit.million") if n >= 1000.0 else (I18n.num(n, 1) + " " + Kit.t("unit.thousand") if n >= 1.0 else I18n.num(n * 1000.0, 0))
