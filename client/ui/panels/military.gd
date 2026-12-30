extends PanelBase

var _open := {}

func title() -> String:
	return Kit.t("panel.military")

func tabs() -> Array:
	return ["forces", "military_units", "military_fronts", "military_battles", "military_air", "military_navy", "military_strikes", "military_nuclear", "military_occupation", "wars", "conflicts"]

func _men(x: float) -> String:
	if absf(x) < 50.0:
		return "0"
	return I18n.num(x / 1000.0, 0 if absf(x) >= 20000.0 else 1) + " " + Kit.t("unit.thousand")

func _pair(a: Variant, b: Variant) -> String:
	return "%s : %s" % [_guess(a), _guess(b)]

func _guess(x: Variant) -> String:
	return Kit.t("ui.military.unknown") if x == null else _men(float(x))

func _skills(p: Dictionary) -> String:
	return Kit.t("ui.military.skills", {"skill": I18n.percent(p.competence, 0), "loyalty": I18n.percent(p.loyalty, 0)})

func _picker(label: String, items: Array, f: Callable) -> OptionButton:
	var o := OptionButton.new()
	o.add_item(label)
	o.fit_to_longest_item = false
	o.custom_minimum_size.x = 220
	for x in items:
		o.add_item(x[1])
	o.item_selected.connect(func(i: int) -> void:
		if i > 0:
			o.select(0)
			f.call(items[i - 1][0]))
	return o

func _brief(x: Dictionary) -> Control:
	var a := int(x.attacker)
	var c := Kit.col(5)
	c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.para(x.name, 17, Look.TEXT, Look.ui_bold), "battle")), Kit.number(I18n.date(int(x.started)), Look.TEXT_DIM, 14)]))
	c.add_child(Kit.row([Kit.wide(Panels.country(int(x.lead[a]), 15)), Kit.term(Kit.t("ui.military.attacks"), "battle", 14, Look.TEXT_DIM), Kit.wide(Panels.country(int(x.lead[1 - a]), 15))]))
	c.add_child(Kit.flow([Kit.stat(Kit.t("ui.soldiers"), _pair(x.men[a], x.men[1 - a]), Look.TEXT, "", "battle"), Kit.stat(Kit.t("ui.losses"), _pair(x.losses[a], x.losses[1 - a]), Look.TEXT, "", "war_losses"), Kit.stat(Kit.t("ui.military.day"), str(int(x.hour) / 24 + 1), Look.TEXT, "", "battle"), Kit.stat(Kit.t("ui.military.pushed"), I18n.num(x.front_km, 1) + " km", Look.TEXT, "", "battle")], 24))
	if x.verdict != null:
		var ours: bool = x.side != null and int(x.side) == int(x.verdict.winner)
		c.add_child(Kit.row([Panels.swatch(int(x.verdict.country), 21), Cards.attach(Kit.para(Kit.t("ui.military.verdict", {"who": Game.country_name(int(x.verdict.country)), "why": x.verdict.text}), 15, Look.TEXT if x.side == null else (Look.GREEN if ours else Look.RED)), "battle")]))
		var why := Kit.reasons(x.verdict.factors, 0.6, "battle_reason")
		why.visible = false
		c.add_child(Kit.flow([Cards.skip(Kit.button(Kit.t("ui.military.why"), func() -> void: why.visible = not why.visible))]))
		c.add_child(why)
	elif x.active:
		var tools := Kit.flow([Cards.attach(Kit.button(Kit.t("ui.battle.command" if x.side != null and Game.mode() == "play" else "ui.battle.watch"), func() -> void: Game.open_panel.emit("battle", {"battle": int(x.id)}), true), "battle")])
		if x.side != null:
			tools.add_child(Cards.attach(Kit.button(Kit.t("ui.battle.report"), _battle.bind(int(x.id))), "battle"))
		c.add_child(tools)
	return Kit.card(c)

func _battle(id: int) -> void:
	var x: Variant = await get_data("military.battle", {"battle": id})
	if x == null:
		return
	Kit.clear(body)
	add(Kit.row([Kit.button(Kit.t("ui.military.back"), reload)]))
	if not x.has("plans"):
		add(_brief(x))
		return
	var k := int(x.side)
	add(Kit.para(x.name, 20, Look.TEXT, Look.ui_bold))
	add(Kit.flow([Kit.stat(Kit.t("ui.military.day"), "%d, %02d:00" % [int(x.hour) / 24 + 1, int(x.hour) % 24], Look.TEXT, "", "battle"), Kit.stat(Kit.t("ui.losses"), _pair(x.losses[k], x.losses[1 - k]), Look.TEXT, "", "war_losses"), Kit.stat(Kit.t("ui.military.pushed"), I18n.num(x.front_km, 1) + " km", Look.TEXT, "", "battle")], 26))
	add(Kit.meter(Kit.t("ui.military.our_grade"), x.grade[k], Look.BLUE, "", "unit_quality.org"))
	add(Kit.meter(Kit.t("ui.military.their_grade"), x.grade[1 - k], Look.RED, "", "unit_quality.org"))
	add(Kit.meter(Kit.t("ui.military.supply"), clampf(x.supply[k], 0, 1), Look.AMBER, "", "unit_quality.supply"))
	var ground := {}
	for g in x.field.cells:
		ground[int(g)] = ground.get(int(g), 0) + 1
	var said := []
	for g in ground:
		if ground[g] * 20 > x.field.cells.size():
			said.append("%s %s" % [x.field.legend[g].text, I18n.percent(float(ground[g]) / x.field.cells.size(), 0)])
	add(Cards.attach(Kit.dim(Kit.t("ui.military.ground", {"list": ", ".join(said)})), "battle_chance"))
	var p: Dictionary = x.plans[k]
	add(Kit.para(Kit.t("ui.military.intent_" + str(p.intent), {"axis": I18n.num(p.axis, 0), "line": I18n.num(p.line, 0)}) + " · " + Kit.t("ui.military.by_hand" if p.manual else "ui.military.by_staff"), 15))
	if Game.can_act() and x.active:
		section(Kit.t("ui.military.orders"))
		add(Kit.dim(Kit.t("ui.military.field_help", {"width": I18n.num(x.field.width, 0), "depth": I18n.num(x.field.depth, 0)})))
		var keep := {"axis": ["y"], "line": ["x"], "reserve": ["y"], "artillery": [], "air": [], "retreat": ["x", "y"], "auto": ["x", "y"]}
		var tools := Kit.flow([], 6)
		for o in keep:
			var preset := {"battle": id, "order": o}
			for z in keep[o]:
				preset[z] = null
			tools.add_child(Panels.act("military.battle_order", preset, Kit.t("choice.order." + o)))
		add(tools)
		add(Kit.flow([Kit.button(Kit.t("ui.military.hours", {"n": 24}), _advance.bind(id, 24)), Kit.button(Kit.t("ui.military.hours", {"n": 72}), _advance.bind(id, 72)), Kit.button(Kit.t("ui.military.week"), _advance.bind(id, 168))], 6))
	section(Kit.t("ui.military.troops"))
	for side in [k, 1 - k]:
		add(Kit.row([Panels.country(int(x.lead[side]), 16)]))
		var rows := []
		for u in x.units:
			if int(u.side) == side:
				rows.append([str(u.get("name", "")) if u.get("name") != null else Kit.t("arm." + str(u.arm)), I18n.num(u.men, 0), I18n.percent(u.strength, 0), I18n.percent(u.org, 0) if u.has("org") else "–", "%d, %d" % [int(u.x), int(u.y)], Kit.t("ui.military.fate_" + str(u.fate))])
		if not rows.is_empty():
			add(Kit.table([Kit.t("ui.military.formation"), Kit.t("ui.soldiers"), Kit.t("ui.military.strength"), Kit.t("ui.military.org"), Kit.t("ui.military.place"), Kit.t("ui.military.state")], rows, [], ["army_unit", "army_unit", "army_unit", "unit_quality.org", "army_unit", "army_unit"], rows))
	if x.hidden:
		add(Kit.dim(Kit.t("ui.military.hidden")))
	section(Kit.t("ui.military.log"))
	for l in x.log:
		add(Kit.row([Kit.fixed(Kit.number(Kit.t("ui.military.hour", {"n": int(l.hour)}), Look.TEXT_DIM, 14), 80), Kit.para(l.text, 15)]))

func _advance(id: int, hours: int) -> void:
	var r: Dictionary = await Game.act("military.battle_advance", {"battle": id, "hours": hours})
	if r.ok and is_inside_tree():
		_battle(id)

func _count(x: Variant) -> String:
	return Kit.t("ui.military.unknown") if x == null else I18n.num(float(x), 0)
