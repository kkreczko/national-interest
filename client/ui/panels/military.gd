extends PanelBase

const POSTURES := {"hold": Look.BLUE, "attack": Look.RED, "limited": Look.AMBER, "withdraw": Look.TEXT_DIM}
const Conflicts := preload("res://ui/panels/conflicts.gd")
var _open := {}

func title() -> String:
	return Kit.t("panel.military")

func tabs() -> Array:
	return ["forces", "military_units", "military_fronts", "military_battles", "military_air", "military_navy", "military_strikes", "military_nuclear", "military_occupation", "wars", "conflicts"]

func fill(t: String) -> void:
	match t:
		"forces": await _forces()
		"military_units": await _units()
		"military_fronts": await _fronts()
		"military_battles": await _battles()
		"military_air": await _air()
		"military_navy": await _navy()
		"military_strikes": await _strikes()
		"military_nuclear": await _nuclear()
		"military_occupation": await _occupation()
		"wars": await _wars()
		"conflicts": await Conflicts.fill(self)

func _men(x: float) -> String:
	return I18n.num(x / 1000.0, 0 if absf(x) >= 20000.0 else 1) + " " + Kit.t("unit.thousand")

func _pair(a: Variant, b: Variant) -> String:
	return "%s : %s" % [_guess(a), _guess(b)]

func _guess(x: Variant) -> String:
	return Kit.t("ui.military.unknown") if x == null else _men(float(x))

func _forces() -> void:
	var m: Variant = await get_data("nations.military")
	if m == null:
		return
	var o: Variant = await get_data("military.overview")
	if o == null:
		return
	if m.get("estimated", false):
		add(Kit.dim(Kit.t("ui.estimated")))
		add(Kit.flow([Kit.stat(Kit.t("ui.strength"), I18n.num(m.strength, 0), Look.TEXT, "", "army_strength"), Kit.stat(Kit.t("ui.soldiers"), _men(o.personnel), Look.TEXT, "", "soldiers"), Kit.stat(Kit.t("ui.military.formations"), I18n.num(o.units, 0), Look.TEXT, "", "formations")], 28))
		_arms(o)
		_gear(o)
		return
	var d: Dictionary = o.detail
	add(Kit.flow([
		Kit.stat(Kit.t("ui.strength"), I18n.num(m.strength, 0), Look.TEXT, "", "army_strength"),
		Kit.stat(Kit.t("ui.soldiers"), _men(m.personnel), Look.TEXT, "", "soldiers"),
		Kit.stat(Kit.t("ui.military.formations"), I18n.num(o.units, 0), Look.TEXT, "", "formations"),
		Kit.stat(Kit.t("ui.military.mobilization"), Kit.t("mobilization." + ["peace", "partial", "full"][int(o.mobilization)]), Look.TEXT if o.mobilization == 0 else Look.AMBER, "", "mobilisation"),
		Kit.stat(Kit.t("ui.warheads"), str(int(m.nukes)), Look.TEXT, "", "warheads") if m.nukes > 0 else Kit.fill(),
	], 28))
	for k in ["training", "morale", "readiness", "supplies", "projection"]:
		add(Kit.meter(Kit.t("military." + k), clampf(m[k], 0, 1), Look.BLUE, "", "force." + k))
	if m.nukes > 0:
		add(Kit.meter(Kit.t("military.nuke_reliability"), m.nuke_reliability, Look.AMBER, "", "force.nuke_reliability"))
	if m.nuke_program > 0:
		add(Kit.meter(Kit.t("military.nuke_program"), m.nuke_program, Look.RED, "", "force.nuke_program"))
	add(Kit.flow(["mobilize", "exercise", "arms", "war", "join_war", "nuclear_program", "nuclear_test", "nuclear_strike"].map(func(a: String) -> Button: return Panels.act("nations." + a)), 6))
	section(Kit.t("ui.military.people"))
	var school := 0.0
	for x in d.school:
		school += x
	add(Kit.flow([
		Kit.stat(Kit.t("ui.military.reservists"), _men(d.reservists), Look.TEXT, Kit.t("ui.military.reservists_tip"), "manpower.reservists"),
		Kit.stat(Kit.t("ui.military.called"), _men(d.called), Look.TEXT, "", "manpower.called"),
		Kit.stat(Kit.t("ui.military.school"), _men(school), Look.TEXT, Kit.t("ui.military.school_tip"), "manpower.school"),
		Kit.stat(Kit.t("ui.military.pool"), _men(d.pool), Look.TEXT, Kit.t("ui.military.pool_tip"), "manpower.pool"),
		Kit.stat(Kit.t("ui.military.wounded"), _men(d.wounded), Look.TEXT, "", "manpower.wounded"),
		Kit.stat(Kit.t("ui.military.dead"), _men(d.dead), Look.RED if d.dead > 0 else Look.TEXT, "", "manpower.dead"),
	], 26))
	if d.extra_cost > 0:
		add(Cards.attach(Kit.dim(Kit.t("ui.military.extra_cost", {"amount": I18n.local(d.extra_cost)})), "army_extra_cost"))
	_costs(d)
	section(Kit.t("ui.military.stores"))
	var use: float = d.ammo_used
	add(Kit.flow([
		Kit.stat(Kit.t("ui.military.ammo"), Kit.t("ui.military.months", {"n": I18n.num(d.ammo, 1)}), Look.RED if d.ammo < 0.4 else Look.TEXT, Kit.t("ui.military.ammo_tip"), "ammunition"),
		Kit.stat(Kit.t("ui.military.ammo_made"), "+" + I18n.percent(d.ammo_made, 1), Look.TEXT, "", "ammunition_made"),
		Kit.stat(Kit.t("ui.military.ammo_used"), ("-" if use >= 0.0005 else "") + I18n.percent(use, 1), Look.RED if use > d.ammo_made else Look.TEXT, "", "ammunition_used"),
	], 26))
	add(Kit.meter(Kit.t("ui.military.fuel"), d.fuel, Look.AMBER, "", "army_fuel"))
	_arms(o)
	_gear(o)
	add(Kit.dim(Kit.t("ui.military.budget")))
	add(Kit.row([Cards.attach(Kit.button(Kit.t("ui.policies.security"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "security"})), "army_budget")]))
	for p in o.puppets:
		if int(p.master) == Game.me():
			add(Kit.row([Kit.term(Kit.t("ui.military.puppet"), "client_state", 15, Look.TEXT_DIM), Kit.wide(Panels.country(int(p.country))), Panels.act("military.free_puppet", {"country": int(p.country)})]))
		else:
			add(Kit.row([Kit.term(Kit.t("ui.military.master"), "client_state", 15, Look.AMBER), Kit.wide(Panels.country(int(p.master)))]))

func _costs(d: Dictionary) -> void:
	if not d.has("need") or d.need.classes.is_empty():
		return
	section(Kit.t("ui.military.costs"))
	var rows: Array = d.need.classes.filter(func(x: Dictionary) -> bool: return x.musd > 0).map(func(x: Dictionary) -> Array: return [x.text, I18n.money(x.musd)])
	rows.append([Kit.t("ui.military.unattributed"), I18n.money(d.need.unattributed)])
	add(Kit.table([Kit.t("ui.military.cost_kind"), Kit.t("ui.military.cost_month")], rows))
	add(Kit.dim(Kit.t("ui.military.granted", {"share": I18n.percent(d.need.granted, 0)})))

func _arms(o: Dictionary) -> void:
	section(Kit.t("ui.military.arms"))
	add(Kit.table([Kit.t("ui.military.arm"), Kit.t("ui.military.formations"), Kit.t("ui.soldiers")], o.arms.map(func(x: Dictionary) -> Array: return [x.text, I18n.num(x.units, 0), _men(x.men)]), [], ["army_branch.{}", "army_branch.{}", "army_branch.{}"], o.arms.map(func(x: Dictionary) -> String: return str(x.arm))))

func _gear(o: Dictionary) -> void:
	section(Kit.t("ui.military.equipment"))
	if o.estimated:
		add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have")], o.gear.map(func(x: Dictionary) -> Array: return [x.text, I18n.num(x.have, 0)]), [], ["army_gear.{}", "army_gear.{}"], o.gear.map(func(x: Dictionary) -> String: return str(x.id))))
		return
	add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have"), Kit.t("ui.military.need"), Kit.t("ui.military.stock"), Kit.t("ui.military.shop"), Kit.t("ui.military.monthly"), Kit.t("ui.military.generation")],
		o.gear.map(func(x: Dictionary) -> Array: return [x.text, I18n.num(x.have, 0), I18n.num(x.need, 0), I18n.num(x.stock, 0), I18n.num(x.shop, 0), "+" + I18n.num(x.monthly, 1), str(int(x.generation)) if x.have > 0 else "–"]), [], Array(range(7)).map(func(_i: int) -> String: return "army_gear.{}"), o.gear.map(func(x: Dictionary) -> String: return str(x.id))))
	add(Kit.dim(Kit.t("ui.military.gear_tip")))

func _units() -> void:
	var d: Variant = await get_data("military.forces")
	if d == null:
		return
	var f: Variant = await get_data("military.fronts")
	if f == null:
		return
	add(Kit.row([Kit.wide(Cards.attach(Kit.para(Kit.t("ui.military.staff_on" if d.staff else "ui.military.staff_off"), 15, Look.TEXT if d.staff else Look.AMBER), "general_staff")),
		Panels.act("military.staff", {"on": not d.staff}, Kit.t("ui.military.take_over" if d.staff else "ui.military.give_back"))]))
	add(Kit.flow([Panels.act("military.raise")]))
	var goals := []
	for w in f:
		if w.side != null:
			for s in w.sectors:
				goals.append([int(s.id), "%s – %s" % s.names])
	for q in d.corps:
		add(_corps(q, goals, d.officers))

func _corps(q: Dictionary, goals: Array, officers: Array) -> Control:
	var key := int(q.id)
	var c := Kit.col(6)
	var men := 0.0
	var org := 0.0
	var supply := 0.0
	for u in q.units:
		men += u.men
		org += u.org * u.men
		supply += u.supply * u.men
	c.add_child(Kit.told([Kit.para(q.name, 18, Look.TEXT, Look.ui_bold), Kit.number(_men(men)), Kit.number(Kit.t("ui.military.record", {"won": int(q.won), "lost": int(q.lost)}), Look.TEXT_DIM, 14)], "corps"))
	if q.commander != null:
		c.add_child(Kit.row([Kit.term(Kit.t("ui.military.commander"), "corps_commander", 14, Look.TEXT_DIM), Kit.wide(Kit.entity(q.commander.id, q.commander.name)), Kit.number(_skills(q.commander), Look.TEXT_DIM, 14, "corps_commander")]))
	else:
		c.add_child(Kit.dim(Kit.t("ui.military.no_commander")))
	c.add_child(Kit.meter(Kit.t("ui.military.org"), org / maxf(men, 1.0), Look.BLUE, "", "unit_quality.org"))
	c.add_child(Kit.meter(Kit.t("ui.military.supply"), supply / maxf(men, 1.0), Look.AMBER, "", "unit_quality.supply"))
	var list := Kit.col(4)
	list.visible = _open.get(key, false)
	for u in q.units:
		list.add_child(_unit(u, goals))
	var tools := Kit.flow([Cards.skip(Kit.button(Kit.t("ui.military.show_units", {"n": q.units.size()}), func() -> void:
		list.visible = not list.visible
		_open[key] = list.visible))], 6)
	if Game.can_act():
		if not goals.is_empty():
			tools.add_child(_picker(Kit.t("ui.military.send_corps"), goals, func(s: int) -> void: Game.open_panel.emit("action", {"action": "military.deploy", "params": {"corps": key, "sector": s, "region": null}})))
		tools.add_child(Panels.act("military.deploy", {"corps": key, "sector": null}, Kit.t("ui.military.to_region")))
		if not officers.is_empty():
			tools.add_child(_picker(Kit.t("ui.military.change_commander"), officers.map(func(p: Dictionary) -> Array: return [p.id, "%s · %s" % [p.name, _skills(p)]]), func(p: String) -> void: Game.open_panel.emit("action", {"action": "military.commander", "params": {"corps": key, "person": p}})))
	c.add_child(tools)
	c.add_child(list)
	return Kit.card(c)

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

func _unit(u: Dictionary, goals: Array) -> Control:
	var name := Cards.attach(Kit.link(u.name, _details.bind(int(u.id)), 15), "army_unit")
	var place := Kit.t("ui.military.duty_" + str(u.duty)) + " · " + str(u.region_name)
	if u.cut > 0:
		place = Kit.t("ui.military.encircled") + " · " + str(u.region_name)
	var r := Kit.row([Kit.wide(name, 1.4), Kit.wide(Kit.term(place, "army_unit", 13, Look.RED if u.cut > 0 else Look.TEXT_DIM)), Kit.fixed(Kit.number("%s/%s" % [I18n.num(u.men, 0), I18n.num(u.full, 0)], Look.TEXT, 14, "army_unit"), 96), Cards.attach(Kit.bar(u.org, Look.BLUE, 8, 46), "unit_quality.org"), Cards.attach(Kit.bar(u.supply, Look.AMBER, 8, 46), "unit_quality.supply")])
	r.tooltip_text = Kit.t("ui.military.unit_tip", {"training": I18n.percent(u.training, 0), "experience": I18n.percent(u.experience, 0), "morale": I18n.percent(u.morale, 0), "equipped": I18n.percent(u.equipped, 0)})
	if Game.can_act() and u.battle == null and not goals.is_empty():
		var p := _picker("→", goals, func(s: int) -> void: Game.open_panel.emit("action", {"action": "military.move", "params": {"unit": int(u.id), "sector": s, "region": null}}))
		p.custom_minimum_size.x = 54
		r.add_child(p)
	return r

func _details(unit: int) -> void:
	var u: Variant = await get_data("military.unit", {"unit": unit})
	if u == null:
		return
	for c in body.get_children():
		if c.has_meta("detail"):
			c.queue_free()
	var c := Kit.col(5)
	c.add_child(Kit.para(u.name, 18, Look.TEXT, Look.ui_bold))
	for k in ["training", "experience", "morale", "org", "supply", "ammo", "fuel", "dug"]:
		c.add_child(Kit.meter(Kit.t("ui.military." + k), clampf(u[k], 0, 1), Look.BLUE, "", "unit_quality." + k))
	var rows := []
	var kinds := []
	for k in u.gear:
		if u.need[k] > 0 or u.gear[k] > 0:
			kinds.append(k)
			rows.append([Kit.t("gear." + k), I18n.num(u.gear[k], 0), I18n.num(u.need[k], 0), str(int(u.generation[k]))])
	c.add_child(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have"), Kit.t("ui.military.need"), Kit.t("ui.military.generation")], rows, [], ["army_gear.{}", "army_gear.{}", "army_gear.{}", "army_gear.{}"], kinds))
	c.add_child(Kit.flow([Panels.act("military.move", {"unit": unit, "sector": null}, Kit.t("ui.military.to_region")), Panels.act("military.disband", {"unit": unit})], 6))
	var card := add(Kit.card(c))
	card.set_meta("detail", true)
	body.move_child(card, 0)

func _fronts() -> void:
	var d: Variant = await get_data("military.fronts")
	if d == null:
		return
	d = d.filter(func(w: Dictionary) -> bool: return w.side != null) if d.any(func(w: Dictionary) -> bool: return w.side != null) else d
	if d.is_empty():
		add(Kit.dim(Kit.t("ui.no_wars"), 15))
	add(Kit.flow([Panels.act("military.fortify"), Panels.act("military.landing")] if Game.can_act() else [], 6))
	for w in d:
		add(Kit.row([Panels.swatch(int(w.attackers[0]), 24), Kit.para("%s – %s" % [Game.country_name(int(w.attackers[0])), Game.country_name(int(w.defenders[0]))], 18, Look.TEXT, Look.ui_bold), Cards.attach(Kit.signed_bar(w.score / 100.0, 150), "war_score")]))
		if w.sectors.is_empty():
			add(Kit.dim(Kit.t("ui.military.no_contact")))
		for g in w.gains:
			add(Kit.row([Kit.term(Kit.t("ui.military.lost_ground"), "war_ground", 14, Look.TEXT_DIM), Kit.wide(Kit.entity("region:%d" % int(g.region), Game.region_name(int(g.region)), 15)), Cards.attach(Kit.bar(g.share, Look.RED), "war_ground"), Kit.fixed(Kit.number(I18n.percent(g.share, 0), Look.TEXT, 16, "war_ground"), 46)]))
		for s in w.sectors:
			add(_sector(s))

func _sector(s: Dictionary) -> Control:
	var c := Kit.col(5)
	var mine: Variant = s.side
	c.add_child(Kit.told([Kit.wide(Kit.para("%s – %s" % s.names, 16, Look.TEXT, Look.ui_bold)), Kit.number(I18n.num(s.km, 0) + " km", Look.TEXT_DIM, 14)], "front_sector"))
	c.add_child(Kit.flow([Kit.stat(Kit.t("ui.soldiers"), _pair(s.men[0], s.men[1]), Look.TEXT, "", "front_sector"), Kit.stat(Kit.t("ui.losses"), _pair(s.losses[0], s.losses[1]), Look.TEXT, "", "war_losses")], 26))
	if mine != null:
		var k := int(mine)
		var p: Variant = s.posture[k]
		c.add_child(Kit.row([Kit.wide(Kit.term(Kit.t("choice.posture." + str(p)) + (" · " + Kit.t("ui.military.by_hand") if s.manual else ""), "front_posture", 15, POSTURES.get(p, Look.TEXT))), Kit.term(Kit.t("ui.military.supply"), "unit_quality.supply", 14, Look.TEXT_DIM), Cards.attach(Kit.bar(s.supply[k], Look.AMBER), "unit_quality.supply"), Kit.term(Kit.t("ui.military.recon"), "front_recon", 14, Look.TEXT_DIM), Cards.attach(Kit.bar(s.recon, Look.BLUE), "front_recon")]))
		if s.chance != null:
			c.add_child(Kit.meter(Kit.t("ui.military.chance"), s.chance, Look.GREEN if s.chance > 0.5 else Look.RED, "", "battle_chance"))
		var why := Kit.reasons(s.why, 0.6, "battle_reason")
		why.visible = false
		var tools := Kit.flow([Cards.skip(Kit.button(Kit.t("ui.military.why"), func() -> void: why.visible = not why.visible))], 6)
		if Game.can_act():
			for x in ["hold", "limited", "attack", "withdraw", "staff"]:
				if x != p or x == "staff" and s.manual:
					tools.add_child(Panels.act("military.sector", {"sector": int(s.id), "posture": x}, Kit.t("choice.posture." + x)))
		if s.battle != null:
			tools.add_child(Cards.attach(Kit.button(Kit.t("ui.military.see_battle"), func() -> void: Game.open_panel.emit("battle", {"battle": int(s.battle)})), "battle"))
		c.add_child(tools)
		c.add_child(why)
	return Kit.card(c)

func _battles() -> void:
	var d: Variant = await get_data("military.battles", {"country": Game.me()})
	if d == null:
		return
	var all := false
	if d.is_empty():
		d = await get_data("military.battles", {"country": null})
		all = true
	if d == null:
		return
	if d.is_empty():
		add(Kit.dim(Kit.t("ui.military.no_battles"), 15))
	elif all:
		add(Kit.dim(Kit.t("ui.military.foreign_battles")))
	for x in d:
		add(_brief(x))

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

func _occupation() -> void:
	var d: Variant = await get_data("military.occupation", {"country": Game.me()})
	if d == null:
		return
	var rest := false
	if d.is_empty():
		d = await get_data("military.occupation", {"country": null})
		rest = true
	if d == null:
		return
	if d.is_empty():
		add(Kit.dim(Kit.t("ui.military.no_occupation"), 15))
	elif rest:
		add(Kit.dim(Kit.t("ui.military.foreign_occupation")))
	for o in d:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.entity("region:%d" % int(o.region), o.name, 17)), Kit.number(I18n.date(int(o.since)), Look.TEXT_DIM, 14)]))
		c.add_child(Kit.row([Kit.wide(Panels.country(int(o.by), 15)), Kit.term(Kit.t("ui.military.holds"), "occupation", 14, Look.TEXT_DIM), Kit.wide(Panels.country(int(o.owner), 15))]))
		c.add_child(Cards.attach(Kit.para(Kit.t("choice.policy." + str(o.policy)) + (" · " + Kit.t("ui.military.annexed") if o.annexed != null else ""), 15, Look.AMBER), "occupation"))
		if o.has("resistance"):
			c.add_child(Kit.meter(Kit.t("ui.military.resistance"), o.resistance, Look.RED, "", "occupation_resistance"))
			c.add_child(Kit.meter(Kit.t("ui.military.collaboration"), o.collaboration, Look.BLUE, "", "occupation_help"))
		if o.has("garrison"):
			c.add_child(Kit.flow([Kit.stat(Kit.t("ui.military.garrison"), _men(o.garrison), Look.RED if o.garrison < o.wanted * 0.5 else Look.TEXT, "", "occupation_garrison"), Kit.stat(Kit.t("ui.military.wanted"), _men(o.wanted), Look.TEXT, "", "occupation_garrison")], 26))
			c.add_child(Kit.reasons(o.why, 1.0, "occupation_reason", true))
			if Game.can_act() and int(o.by) == Game.me():
				var tools := Kit.flow([], 6)
				for x in ["mild", "firm", "harsh"]:
					if x != o.policy:
						tools.add_child(Panels.act("military.occupation", {"region": int(o.region), "policy": x}, Kit.t("choice.policy." + x)))
				if o.annexed == null:
					tools.add_child(Panels.act("military.annex", {"region": int(o.region)}))
				tools.add_child(Panels.act("military.release", {"region": int(o.region)}))
				c.add_child(tools)
		add(Kit.card(c))

func _wars() -> void:
	var list: Variant = await get_data("nations.wars")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_wars"), 15))
	for w in list:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.para(w.name, 18, Look.TEXT, Look.ui_bold), Kit.text(I18n.date(int(w.since)) + (" – " + I18n.date(int(w.until)) if w.until != null else ""), 13, Look.TEXT_DIM)]))
		for side in ["attackers", "defenders"]:
			var i := 0 if side == "attackers" else 1
			c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("ui." + side), 14, Look.TEXT_DIM)), Kit.flow(w[side].map(func(x: float) -> Control:
				var k := Panels.country(int(x))
				k.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
				return k))]))
			c.add_child(Kit.row([Kit.wide(Kit.term(Kit.t("ui.losses") + ": " + I18n.num(w.losses[i], 0) + " " + Kit.t("unit.thousand"), "war_losses", 14)), Kit.term(Kit.t("ui.exhaustion"), "war_exhaustion", 14, Look.TEXT_DIM), Cards.attach(Kit.bar(w.exhaustion[i], Look.RED), "war_exhaustion")]))
		c.add_child(Kit.told([Kit.wide(Kit.text(Kit.t("ui.advantage"))), Kit.signed_bar(w.score / 100.0, 200)], "war_score"))
		if w.civilian > 0:
			c.add_child(Cards.attach(Kit.dim(Kit.t("ui.civilian") + ": " + I18n.num(w.civilian, 0) + " " + Kit.t("unit.thousand")), "war_civilians"))
		if w.outcome != null:
			c.add_child(Kit.para(w.outcome, 15, Look.AMBER))
		elif (w.attackers + w.defenders).any(func(x: float) -> bool: return int(x) == Game.me()):
			c.add_child(Panels.act("nations.peace"))
		for f in w.front:
			c.add_child(Kit.row([Kit.wide(Kit.entity("region:%d" % int(f[0]), Game.region_name(int(f[0])), 15)), Cards.attach(Kit.bar(f[1], Look.RED), "war_ground")]))
		add(Kit.card(c))

func _count(x: Variant) -> String:
	return Kit.t("ui.military.unknown") if x == null else I18n.num(float(x), 0)

func _stores(d: Dictionary, kinds: Array) -> void:
	if d.stores == null:
		return
	section(Kit.t("ui.military.stores"))
	add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.stock"), Kit.t("ui.military.monthly")], kinds.map(func(k: String) -> Array: return [Kit.t("store." + k), I18n.num(d.stores[k], 0), "+" + I18n.num(d.made[k], 1)]), [], ["weapon_store.{}", "weapon_store.{}", "weapon_store.{}"], kinds))
	add(Kit.flow([Panels.act("military.stockpile")]))

func _orders(list: Variant, kind: String) -> void:
	if list == null or list.is_empty():
		return
	section(Kit.t("ui.military.ordered"))
	for x in list:
		add(Kit.told([Kit.wide(Kit.text(Kit.t(kind + "." + x.kind))), Kit.number(I18n.num(x.n, 0)), Kit.number(I18n.date(int(x.due)), Look.TEXT_DIM, 14)], "arms_order"))

func _duel(label: String, ours: float, theirs: float, topic: String) -> Control:
	var name := Kit.wide(Kit.text(label, 14))
	return Kit.told([name, Kit.bar(ours, Look.BLUE), Kit.number(I18n.percent(ours, 0), Look.TEXT, 14), Kit.bar(theirs, Look.RED), Kit.number(I18n.percent(theirs, 0), Look.TEXT_DIM, 14)], topic)

func _air() -> void:
	var d: Variant = await get_data("military.air")
	if d == null:
		return
	add(Kit.flow([
		Kit.stat(Kit.t("ui.military.air_defense"), I18n.num(d.air_defense.power, 0), Look.TEXT, Kit.t("ui.military.air_defense_tip"), "air_defence"),
		Kit.stat(Kit.t("store.interceptors"), _count(d.air_defense.interceptors), Look.TEXT, "", "weapon_store.interceptors"),
		Kit.stat(Kit.t("ui.military.shot_down"), I18n.percent(d.air_defense.stopped, 0), Look.TEXT, Kit.t("ui.military.shot_down_tip"), "shot_down"),
	], 26))
	add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have"), Kit.t("ui.military.generation"), Kit.t("ui.military.lost")], ["fighter", "strike", "bomber", "drone", "helicopter", "transport", "scout", "tanker"].map(func(k: String) -> Array:
		var x: Dictionary = d.total[k]
		return [Kit.t("craft." + k), I18n.num(x.planes, 0), str(int(x.generation)) if x.planes > 0 and x.generation != null else "–", _count(x.lost)]), [], ["aircraft.{}", "aircraft.{}", "aircraft.{}", "aircraft.{}"], ["fighter", "strike", "bomber", "drone", "helicopter", "transport", "scout", "tanker"]))
	if Game.can_act():
		add(Kit.flow([Panels.act("military.air_tasks"), Panels.act("military.order_planes"), Panels.act("military.air_defense")], 6))
	if not d.sectors.is_empty():
		section(Kit.t("ui.military.sky"))
		for s in d.sectors:
			var k := int(s.side)
			var c := Kit.col(4)
			c.add_child(Cards.attach(Kit.para("%s – %s" % s.names, 15, Look.TEXT, Look.ui_bold), "front_sector"))
			c.add_child(_duel(Kit.t("ui.military.sky_control"), s.sky[k], s.sky[1 - k], "air_control"))
			c.add_child(_duel(Kit.t("ui.military.sky_support"), s.support[k], s.support[1 - k], "air_support"))
			c.add_child(Kit.meter(Kit.t("ui.military.sky_eyes"), s.eyes, Look.AMBER, "", "air_eyes"))
			add(Kit.card(c))
	_orders(d.orders, "craft")
	_stores(d, ["guided", "interceptors"])
	if d.wings == null:
		return
	section(Kit.t("ui.military.wings"))
	for x in d.wings:
		var c := Kit.col(4)
		c.add_child(Kit.row([Kit.wide(Kit.term(x.name, "air_wing", 15, Look.TEXT, Look.ui_bold)), Kit.number("%s / %s" % [I18n.num(x.planes, 0), I18n.num(x.full, 0)], Look.TEXT, 14, "air_wing")]))
		c.add_child(Kit.row([Kit.wide(Kit.entity("region:%d" % int(x.base), x.base_name, 14)), Kit.term(Kit.t("sortie." + x.task) + (" · " + Kit.t("ui.military.by_hand") if x.manual else ""), "air_wing", 14, Look.AMBER if x.manual else Look.TEXT_DIM)]))
		c.add_child(Kit.row([Kit.wide(Kit.meter(Kit.t("ui.military.pilots"), x.pilots, Look.BLUE, "", "air_wing")), Kit.wide(Kit.meter(Kit.t("ui.military.ready"), x.ready, Look.AMBER, "", "air_wing"))]))
		if Game.can_act():
			var list: Array = x.tasks.map(func(t: String) -> Array: return [t, Kit.t("sortie." + t)])
			list.append(["staff", Kit.t("choice.task.staff")])
			c.add_child(Kit.flow([_picker(Kit.t("ui.military.new_task"), list, func(t: String) -> void: Game.open_panel.emit("action", {"action": "military.wing", "params": {"wing": int(x.id), "task": t, "region": null}}))], 6))
		add(Kit.card(c))

func _navy() -> void:
	var d: Variant = await get_data("military.navy")
	if d == null:
		return
	add(Kit.meter(Kit.t("military.projection"), d.projection, Look.BLUE, "", "force.projection"))
	if d.lift != null:
		add(Kit.flow([Kit.stat(Kit.t("ui.military.lift"), _men(d.lift), Look.TEXT, Kit.t("ui.military.lift_tip"), "sealift")]))
	add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have")], ["carrier", "nuclear_sub", "submarine", "escort", "landing", "coastal"].map(func(k: String) -> Array: return [Kit.t("ship." + k), I18n.num(d.total[k], 0)]), [], ["warship.{}", "warship.{}"], ["carrier", "nuclear_sub", "submarine", "escort", "landing", "coastal"]))
	if Game.can_act():
		add(Kit.flow([Panels.act("military.order_ships"), Panels.act("military.landing")], 6))
	if not d.waters.is_empty():
		section(Kit.t("ui.military.sea_control"))
		for x in d.waters:
			add(_duel(x.sea.name, x.control, x.enemy, "sea_control"))
	if not d.blockades.is_empty():
		section(Kit.t("ui.military.blockades"))
		for x in d.blockades:
			add(Kit.row([Kit.wide(Panels.country(int(x.by), 15)), Kit.term(Kit.t("ui.military.blocks"), "sea_blockade", 14, Look.TEXT_DIM), Kit.wide(Panels.country(int(x.country), 15)), Cards.attach(Kit.bar(x.level, Look.RED), "sea_blockade"), Kit.number(I18n.percent(x.level, 0), Look.TEXT, 14, "sea_blockade")]))
	_orders(d.orders, "ship")
	if d.fleets != null and not d.fleets.is_empty():
		section(Kit.t("ui.military.fleets"))
		for x in d.fleets:
			_fleet(x)
	section(Kit.t("ui.military.straits"))
	for x in d.straits:
		if x.mode == "open" and not x.ours:
			continue
		var line := Kit.row([Kit.wide(Kit.term(x.name, "strait")), Kit.term(Kit.t("passage." + x.mode), "strait", 14, Look.TEXT_DIM if x.mode == "open" else Look.AMBER)])
		if x.ours and Game.can_act():
			line.add_child(Panels.act("military.strait", {"strait": x.id, "mode": "open" if x.mode != "open" else "warships"}, Kit.t("ui.military.change")))
		add(line)

func _fleet(x: Dictionary) -> void:
	var c := Kit.col(4)
	c.add_child(Kit.row([Kit.wide(Kit.term(x.name, "fleet", 15, Look.TEXT, Look.ui_bold)), Kit.entity("region:%d" % int(x.port), x.port_name, 14)]))
	var parts := []
	for k in x.ships:
		if x.ships[k] > 0:
			parts.append("%s: %s" % [Kit.t("ship." + k), I18n.num(x.ships[k], 0)])
	c.add_child(Cards.attach(Kit.dim(", ".join(parts)), "fleet"))
	c.add_child(Kit.term(Kit.t("mission." + x.mission) + (" · " + x.sea.name if x.sea != null else "") + (" · " + Kit.t("ui.military.by_hand") if x.manual else ""), "fleet", 14, Look.AMBER if x.manual else Look.TEXT))
	c.add_child(Kit.row([Kit.wide(Kit.meter(Kit.t("ui.military.crew"), x.crew, Look.BLUE, "", "fleet")), Kit.wide(Kit.meter(Kit.t("ui.military.ready"), x.ready, Look.AMBER, "", "fleet"))]))
	if Game.can_act():
		var tools := Kit.flow([], 6)
		for m in ["patrol", "blockade", "convoy", "hunt", "assault"]:
			tools.add_child(_picker(Kit.t("mission." + m), x.reach.map(func(z: Dictionary) -> Array: return [int(z.id), z.name]), func(z: int) -> void: Game.open_panel.emit("action", {"action": "military.fleet", "params": {"fleet": int(x.id), "mission": m, "sea": z}})))
		tools.add_child(Panels.act("military.fleet", {"fleet": int(x.id), "mission": "port", "sea": null}, Kit.t("mission.port")))
		if x.manual:
			tools.add_child(Panels.act("military.fleet", {"fleet": int(x.id), "mission": "staff", "sea": null}, Kit.t("ui.military.give_back")))
		c.add_child(tools)
	add(Kit.card(c))

func _strikes() -> void:
	var d: Variant = await get_data("military.strikes")
	if d == null:
		return
	section(Kit.t("ui.military.defense"))
	add(Kit.meter(Kit.t("ui.military.shelter"), d.defense.shelter, Look.BLUE, Kit.t("ui.military.shelter_tip"), "shelters"))
	add(Kit.meter(Kit.t("ui.military.shot_down"), d.defense.stopped, Look.BLUE, Kit.t("ui.military.shot_down_tip"), "shot_down"))
	if d.defense.arms_damage > 0.01:
		add(Kit.meter(Kit.t("ui.military.arms_damage"), d.defense.arms_damage, Look.RED, "", "arms_damage"))
	if Game.can_act():
		add(Kit.flow([Panels.act("military.shelters"), Panels.act("military.air_defense"), Panels.act("military.dispersal", {"on": not d.defense.dispersed}, Kit.t("ui.military.concentrate" if d.defense.dispersed else "ui.military.disperse"))], 6))
	_stores(d, ["cruise", "ballistic", "drones", "guided", "interceptors"])
	for side in ["ours", "theirs"]:
		if d[side].is_empty():
			continue
		section(Kit.t("ui.military.strikes_" + side))
		for x in d[side]:
			var c := Kit.col(4)
			c.add_child(Kit.row([Kit.wide(Panels.country(int(x.foe if side == "ours" else x.by), 15)), Kit.term(Kit.t("target." + x.target), "strike_target." + str(x.target), 15, Look.AMBER)]))
			if x.firm != null:
				c.add_child(Kit.dim(x.firm))
			c.add_child(Kit.flow([
				Kit.stat(Kit.t("ui.military.fired"), I18n.num(x.fired, 0), Look.TEXT, "", "strike_damage"), Kit.stat(Kit.t("ui.military.shot_down"), I18n.percent(x.stopped, 0), Look.TEXT, "", "shot_down"),
				Kit.stat(Kit.t("ui.military.damage_month"), I18n.percent(x.damage, 1), Look.RED, "", "strike_damage"), Kit.stat(Kit.t("ui.military.civilian_dead"), I18n.num(x.civilian, 0), Look.TEXT, "", "war_civilians"),
			], 22))
			if side == "ours" and Game.can_act():
				c.add_child(Kit.flow([Panels.act("military.campaign", {"country": int(x.foe), "target": x.target, "effort": x.effort}, Kit.t("ui.military.change")), Panels.act("military.campaign_stop", {"campaign": int(x.id)})], 6))
			add(Kit.card(c))
	if d.foes == null or d.foes.is_empty():
		add(Kit.dim(Kit.t("ui.military.no_foes"), 15))
	else:
		for f in d.foes:
			section(Kit.t("ui.military.options"))
			add(Kit.row([Kit.wide(Panels.country(int(f.country))), Kit.term(Kit.t("ui.military.would_stop", {"n": I18n.percent(f.stopped, 0)}), "shot_down", 14, Look.TEXT_DIM)]))
			for t in f.targets:
				var line := Kit.row([Kit.wide(Kit.term(Kit.t("target." + t.id), "strike_target." + str(t.id))), Kit.number(Kit.t("ui.military.per_month", {"n": I18n.percent(t.damage, 1)}), Look.TEXT, 14, "strike_damage")])
				if Game.can_act():
					line.add_child(Panels.act("military.campaign", {"country": int(f.country), "target": t.id, "effort": 0.6}, Kit.t("ui.military.strike")))
				add(line)
			if Game.can_act() and not f.firms.is_empty():
				add(Kit.flow([_picker(Kit.t("ui.military.pick_firm"), f.firms.map(func(x: Dictionary) -> Array: return [x.id, x.name]), func(x: String) -> void: Game.open_panel.emit("action", {"action": "military.campaign", "params": {"country": int(f.country), "target": "firms", "effort": 0.6, "firm": x}}))]))
	if not d.wrecks.is_empty():
		section(Kit.t("ui.military.wrecks"))
		for x in d.wrecks:
			add(Kit.row([Kit.wide(Kit.entity("region:%d" % int(x.region), x.region_name, 15)), Kit.term(x.industry_name, "wrecked_plant", 14, Look.TEXT_DIM)]))

func _nuclear() -> void:
	var d: Variant = await get_data("military.nuclear")
	if d == null:
		return
	if d.ours != null:
		_arsenal(d.ours, true)
		if Game.can_act():
			add(Kit.flow([Panels.act("military.alert"), Panels.act("military.doctrine"), Panels.act("military.warheads"), Panels.act("nations.nuclear_test"), Panels.act("nations.nuclear_strike")], 6))
	elif d.program != null:
		section(Kit.t("ui.military.program"))
		add(Kit.meter(Kit.t("ui.military.material"), d.program.material, Look.AMBER, "", "nuclear_work"))
		add(Kit.told([Kit.wide(Kit.text(Kit.t("ui.military.design"), 15)), Kit.text(Kit.t("ui.military.design_yes" if d.program.design else "ui.military.design_no"), 15, Look.AMBER)], "nuclear_work"))
		if d.program.obstacle != null:
			add(Kit.dim(d.program.obstacle))
		if Game.can_act():
			add(Kit.flow([Panels.act("nations.nuclear_program")]))
	if not d.ladders.is_empty():
		section(Kit.t("ui.military.ladder"))
		for l in d.ladders:
			_ladder(l, d.rungs)
	section(Kit.t("ui.military.powers"))
	add(Kit.dim(Kit.t("ui.military.powers_tip")))
	for x in d.powers:
		_arsenal(x, false)
	if not d.fallout.is_empty():
		section(Kit.t("ui.military.fallout"))
		if d.cooling > 0.05:
			add(Cards.attach(Kit.para(Kit.t("ui.military.cooling", {"n": I18n.num(d.cooling, 1)}), 15, Look.RED), "fallout"))
		for x in d.fallout:
			add(Kit.row([Kit.wide(Kit.entity("region:%d" % int(x.region), x.name, 15)), Cards.attach(Kit.bar(x.level, Look.RED), "fallout")]))

func _ladder(l: Dictionary, rungs: Array) -> void:
	var c := Kit.col(5)
	c.add_child(Kit.row([Kit.wide(Panels.country(int(l.who), 15)), Kit.term(Kit.t("ui.military.against"), "nuclear_step", 14, Look.TEXT_DIM), Kit.wide(Panels.country(int(l.foe), 15))]))
	for i in range(rungs.size() - 1, -1, -1):
		var here := i == int(l.step)
		var want: bool = l.want != null and rungs[i].id == l.want and not here
		var line := Kit.row([Kit.fixed(Kit.number(str(i), Look.TEXT_DIM, 14, "nuclear_step"), 26), Kit.wide(Kit.term(("▸ " if here else "") + rungs[i].name + (" · " + Kit.t("ui.military.staff_wants") if want else ""), "nuclear_step", 15, Look.RED if here and i >= 4 else (Look.AMBER if here or want else Look.TEXT_DIM), Look.ui_bold if here else null))])
		if Game.can_act() and int(l.who) == Game.me() and i > int(l.step) and i <= int(l.step) + 2:
			line.add_child(Panels.act("military.escalate", {"country": int(l.foe), "rung": rungs[i].id, "region": null}, Kit.t("ui.military.go_up")))
		c.add_child(line)
	if l.why != null and not l.why.is_empty():
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.military.pressure", {"n": I18n.num(l.pressure, 2)})), "nuclear_step"))
		c.add_child(Kit.reasons(l.why, 1.0, "nuclear_step", true))
	if Game.can_act() and int(l.who) == Game.me() and int(l.step) > 0:
		c.add_child(Kit.flow([Panels.act("military.deescalate", {"country": int(l.foe)})]))
	add(Kit.card(c))

func _arsenal(x: Dictionary, own: bool) -> void:
	var c := Kit.col(5)
	c.add_child(Kit.row([Kit.wide(Panels.country(int(x.country), 16)), Kit.number(("" if own else "~") + I18n.num(x.warheads, 0) + " " + Kit.t("ui.military.heads"), Look.TEXT, 16, "nuclear_arsenal")]))
	if x.legs != null:
		c.add_child(Kit.flow(["land", "sea", "air", "tactical"].map(func(k: String) -> Control: return Kit.stat(Kit.t("ui.military.leg_" + k), I18n.num(x.legs[k], 0), Look.TEXT, "", "nuclear_arsenal")), 22))
	c.add_child(Kit.told([Kit.wide(Kit.text(Kit.t("doctrine." + x.doctrine), 14, Look.TEXT_DIM)), Kit.text(Kit.t("ui.military.alert_level", {"n": _count(x.alert)}) if x.alert != null else Kit.t("ui.military.alert_unknown"), 14, Look.AMBER if x.alert != null and x.alert >= 2 else Look.TEXT_DIM)], "nuclear_doctrine"))
	if own:
		c.add_child(Kit.meter(Kit.t("military.nuke_reliability"), x.reliability, Look.BLUE, "", "force.nuke_reliability"))
		c.add_child(Kit.meter(Kit.t("ui.military.warning"), x.warning, Look.BLUE, Kit.t("ui.military.warning_tip"), "nuclear_warning"))
	elif x.has("fear"):
		c.add_child(Kit.meter(Kit.t("ui.military.fear"), x.fear, Look.RED, Kit.t("ui.military.fear_tip"), "nuclear_fear"))
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.military.their_answer", {"n": I18n.num(x.their_answer, 0)}) + (" " + Kit.t("ui.military.our_answer", {"n": I18n.num(x.our_answer, 0)}) if x.our_answer > 0 else "")), "nuclear_fear"))
	add(Kit.card(c))
