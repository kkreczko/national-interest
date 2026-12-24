extends PanelBase

const POSTURES := {"hold": Look.BLUE, "attack": Look.RED, "limited": Look.AMBER, "withdraw": Look.TEXT_DIM}
var _open := {}

func title() -> String:
	return Kit.t("panel.military")

func tabs() -> Array:
	return ["forces", "military_units", "military_fronts", "military_battles", "military_occupation", "wars"]

func fill(t: String) -> void:
	match t:
		"forces": await _forces()
		"military_units": await _units()
		"military_fronts": await _fronts()
		"military_battles": await _battles()
		"military_occupation": await _occupation()
		"wars": await _wars()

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
		add(Kit.flow([Kit.stat(Kit.t("ui.strength"), I18n.num(m.strength, 0)), Kit.stat(Kit.t("ui.soldiers"), _men(o.personnel)), Kit.stat(Kit.t("ui.military.formations"), I18n.num(o.units, 0))], 28))
		_arms(o)
		_gear(o)
		return
	var d: Dictionary = o.detail
	add(Kit.flow([
		Kit.stat(Kit.t("ui.strength"), I18n.num(m.strength, 0)),
		Kit.stat(Kit.t("ui.soldiers"), _men(m.personnel)),
		Kit.stat(Kit.t("ui.military.formations"), I18n.num(o.units, 0)),
		Kit.stat(Kit.t("ui.military.mobilization"), Kit.t("mobilization." + ["peace", "partial", "full"][int(o.mobilization)]), Look.TEXT if o.mobilization == 0 else Look.AMBER),
		Kit.stat(Kit.t("ui.warheads"), str(int(m.nukes))) if m.nukes > 0 else Kit.fill(),
	], 28))
	for k in ["training", "morale", "readiness", "supplies", "projection"]:
		add(Kit.meter(Kit.t("military." + k), clampf(m[k], 0, 1), Look.BLUE))
	if m.nukes > 0:
		add(Kit.meter(Kit.t("military.nuke_reliability"), m.nuke_reliability, Look.AMBER))
	if m.nuke_program > 0:
		add(Kit.meter(Kit.t("military.nuke_program"), m.nuke_program, Look.RED))
	add(Kit.flow(["mobilize", "exercise", "arms", "war", "join_war", "nuclear_program", "nuclear_test", "nuclear_strike"].map(func(a: String) -> Button: return Panels.act("nations." + a)), 6))
	section(Kit.t("ui.military.people"))
	var school := 0.0
	for x in d.school:
		school += x
	add(Kit.flow([
		Kit.stat(Kit.t("ui.military.reservists"), _men(d.reservists), Look.TEXT, Kit.t("ui.military.reservists_tip")),
		Kit.stat(Kit.t("ui.military.called"), _men(d.called)),
		Kit.stat(Kit.t("ui.military.school"), _men(school), Look.TEXT, Kit.t("ui.military.school_tip")),
		Kit.stat(Kit.t("ui.military.pool"), _men(d.pool), Look.TEXT, Kit.t("ui.military.pool_tip")),
		Kit.stat(Kit.t("ui.military.wounded"), _men(d.wounded)),
		Kit.stat(Kit.t("ui.military.dead"), _men(d.dead), Look.RED if d.dead > 0 else Look.TEXT),
	], 26))
	if d.extra_cost > 0:
		add(Kit.dim(Kit.t("ui.military.extra_cost", {"amount": I18n.local(d.extra_cost)})))
	section(Kit.t("ui.military.stores"))
	var use: float = d.ammo_used
	add(Kit.flow([
		Kit.stat(Kit.t("ui.military.ammo"), Kit.t("ui.military.months", {"n": I18n.num(d.ammo, 1)}), Look.RED if d.ammo < 0.4 else Look.TEXT, Kit.t("ui.military.ammo_tip")),
		Kit.stat(Kit.t("ui.military.ammo_made"), "+" + I18n.percent(d.ammo_made, 1)),
		Kit.stat(Kit.t("ui.military.ammo_used"), "-" + I18n.percent(use, 1), Look.RED if use > d.ammo_made else Look.TEXT),
	], 26))
	add(Kit.meter(Kit.t("ui.military.fuel"), d.fuel, Look.AMBER))
	_arms(o)
	_gear(o)
	add(Kit.dim(Kit.t("ui.military.budget")))
	add(Kit.row([Kit.button(Kit.t("ui.policies.security"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "security"}))]))
	for p in o.puppets:
		if int(p.master) == Game.me():
			add(Kit.row([Kit.text(Kit.t("ui.military.puppet"), 15, Look.TEXT_DIM), Kit.wide(Panels.country(int(p.country))), Panels.act("military.free_puppet", {"country": int(p.country)})]))
		else:
			add(Kit.row([Kit.text(Kit.t("ui.military.master"), 15, Look.AMBER), Kit.wide(Panels.country(int(p.master)))]))

func _arms(o: Dictionary) -> void:
	section(Kit.t("ui.military.arms"))
	add(Kit.table([Kit.t("ui.military.arm"), Kit.t("ui.military.formations"), Kit.t("ui.soldiers")], o.arms.map(func(x: Dictionary) -> Array: return [x.text, I18n.num(x.units, 0), _men(x.men)])))

func _gear(o: Dictionary) -> void:
	section(Kit.t("ui.military.equipment"))
	if o.estimated:
		add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have")], o.gear.map(func(x: Dictionary) -> Array: return [x.text, I18n.num(x.have, 0)])))
		return
	add(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have"), Kit.t("ui.military.need"), Kit.t("ui.military.stock"), Kit.t("ui.military.shop"), Kit.t("ui.military.monthly"), Kit.t("ui.military.generation")],
		o.gear.map(func(x: Dictionary) -> Array: return [x.text, I18n.num(x.have, 0), I18n.num(x.need, 0), I18n.num(x.stock, 0), I18n.num(x.shop, 0), "+" + I18n.num(x.monthly, 1), str(int(x.generation)) if x.have > 0 else "–"])))
	add(Kit.dim(Kit.t("ui.military.gear_tip")))

func _units() -> void:
	var d: Variant = await get_data("military.forces")
	if d == null:
		return
	var f: Variant = await get_data("military.fronts")
	if f == null:
		return
	add(Kit.row([Kit.wide(Kit.para(Kit.t("ui.military.staff_on" if d.staff else "ui.military.staff_off"), 15, Look.TEXT if d.staff else Look.AMBER)),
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
	c.add_child(Kit.row([Kit.para(q.name, 18, Look.TEXT, Look.ui_bold), Kit.number(_men(men)), Kit.number(Kit.t("ui.military.record", {"won": int(q.won), "lost": int(q.lost)}), Look.TEXT_DIM, 14)]))
	if q.commander != null:
		c.add_child(Kit.row([Kit.text(Kit.t("ui.military.commander"), 14, Look.TEXT_DIM), Kit.wide(Kit.entity(q.commander.id, q.commander.name)), Kit.number(_skills(q.commander), Look.TEXT_DIM, 14)]))
	else:
		c.add_child(Kit.dim(Kit.t("ui.military.no_commander")))
	c.add_child(Kit.meter(Kit.t("ui.military.org"), org / maxf(men, 1.0), Look.BLUE))
	c.add_child(Kit.meter(Kit.t("ui.military.supply"), supply / maxf(men, 1.0), Look.AMBER))
	var list := Kit.col(4)
	list.visible = _open.get(key, false)
	for u in q.units:
		list.add_child(_unit(u, goals))
	var tools := Kit.flow([Kit.button(Kit.t("ui.military.show_units", {"n": q.units.size()}), func() -> void:
		list.visible = not list.visible
		_open[key] = list.visible)], 6)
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
	var name := Kit.link(u.name, _details.bind(int(u.id)), 15)
	var place := Kit.t("ui.military.duty_" + str(u.duty)) + " · " + str(u.region_name)
	if u.cut > 0:
		place = Kit.t("ui.military.encircled") + " · " + str(u.region_name)
	var r := Kit.row([Kit.wide(name, 1.4), Kit.wide(Kit.text(place, 13, Look.RED if u.cut > 0 else Look.TEXT_DIM)), Kit.fixed(Kit.number("%s/%s" % [I18n.num(u.men, 0), I18n.num(u.full, 0)], Look.TEXT, 14), 96), Kit.bar(u.org, Look.BLUE, 8, 46), Kit.bar(u.supply, Look.AMBER, 8, 46)])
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
		c.add_child(Kit.meter(Kit.t("ui.military." + k), clampf(u[k], 0, 1), Look.BLUE))
	var rows := []
	for k in u.gear:
		if u.need[k] > 0 or u.gear[k] > 0:
			rows.append([Kit.t("gear." + k), I18n.num(u.gear[k], 0), I18n.num(u.need[k], 0), str(int(u.generation[k]))])
	c.add_child(Kit.table([Kit.t("ui.military.kind"), Kit.t("ui.military.have"), Kit.t("ui.military.need"), Kit.t("ui.military.generation")], rows))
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
		add(Kit.row([Panels.swatch(int(w.attackers[0]), 24), Kit.para("%s – %s" % [Game.country_name(int(w.attackers[0])), Game.country_name(int(w.defenders[0]))], 18, Look.TEXT, Look.ui_bold), Kit.signed_bar(w.score / 100.0, 150)]))
		if w.sectors.is_empty():
			add(Kit.dim(Kit.t("ui.military.no_contact")))
		for g in w.gains:
			add(Kit.row([Kit.text(Kit.t("ui.military.lost_ground"), 14, Look.TEXT_DIM), Kit.wide(Kit.entity("region:%d" % int(g.region), Game.region_name(int(g.region)), 15)), Kit.bar(g.share, Look.RED), Kit.fixed(Kit.number(I18n.percent(g.share, 0)), 46)]))
		for s in w.sectors:
			add(_sector(s))

func _sector(s: Dictionary) -> Control:
	var c := Kit.col(5)
	var mine: Variant = s.side
	c.add_child(Kit.row([Kit.wide(Kit.para("%s – %s" % s.names, 16, Look.TEXT, Look.ui_bold)), Kit.number(I18n.num(s.km, 0) + " km", Look.TEXT_DIM, 14)]))
	c.add_child(Kit.flow([Kit.stat(Kit.t("ui.soldiers"), _pair(s.men[0], s.men[1])), Kit.stat(Kit.t("ui.losses"), _pair(s.losses[0], s.losses[1]))], 26))
	if mine != null:
		var k := int(mine)
		var p: Variant = s.posture[k]
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("choice.posture." + str(p)) + (" · " + Kit.t("ui.military.by_hand") if s.manual else ""), 15, POSTURES.get(p, Look.TEXT))), Kit.text(Kit.t("ui.military.supply"), 14, Look.TEXT_DIM), Kit.bar(s.supply[k], Look.AMBER), Kit.text(Kit.t("ui.military.recon"), 14, Look.TEXT_DIM), Kit.bar(s.recon, Look.BLUE)]))
		if s.chance != null:
			c.add_child(Kit.meter(Kit.t("ui.military.chance"), s.chance, Look.GREEN if s.chance > 0.5 else Look.RED))
		var why := Kit.reasons(s.why, 0.6)
		why.visible = false
		var tools := Kit.flow([Kit.button(Kit.t("ui.military.why"), func() -> void: why.visible = not why.visible)], 6)
		if Game.can_act():
			for x in ["hold", "limited", "attack", "withdraw", "staff"]:
				if x != p or x == "staff" and s.manual:
					tools.add_child(Panels.act("military.sector", {"sector": int(s.id), "posture": x}, Kit.t("choice.posture." + x)))
		if s.battle != null:
			tools.add_child(Kit.button(Kit.t("ui.military.see_battle"), func() -> void: Game.open_panel.emit("battle", {"battle": int(s.battle)})))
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
	c.add_child(Kit.row([Kit.wide(Kit.para(x.name, 17, Look.TEXT, Look.ui_bold)), Kit.number(I18n.date(int(x.started)), Look.TEXT_DIM, 14)]))
	c.add_child(Kit.row([Kit.wide(Panels.country(int(x.lead[a]), 15)), Kit.text(Kit.t("ui.military.attacks"), 14, Look.TEXT_DIM), Kit.wide(Panels.country(int(x.lead[1 - a]), 15))]))
	c.add_child(Kit.flow([Kit.stat(Kit.t("ui.soldiers"), _pair(x.men[a], x.men[1 - a])), Kit.stat(Kit.t("ui.losses"), _pair(x.losses[a], x.losses[1 - a])), Kit.stat(Kit.t("ui.military.day"), str(int(x.hour) / 24 + 1)), Kit.stat(Kit.t("ui.military.pushed"), I18n.num(x.front_km, 1) + " km")], 24))
	if x.verdict != null:
		var ours: bool = x.side != null and int(x.side) == int(x.verdict.winner)
		c.add_child(Kit.row([Panels.swatch(int(x.verdict.country), 21), Kit.para(Kit.t("ui.military.verdict", {"who": Game.country_name(int(x.verdict.country)), "why": x.verdict.text}), 15, Look.TEXT if x.side == null else (Look.GREEN if ours else Look.RED))]))
		var why := Kit.reasons(x.verdict.factors, 0.6)
		why.visible = false
		c.add_child(Kit.flow([Kit.button(Kit.t("ui.military.why"), func() -> void: why.visible = not why.visible)]))
		c.add_child(why)
	elif x.active:
		var tools := Kit.flow([Kit.button(Kit.t("ui.battle.command" if x.side != null and Game.mode() == "play" else "ui.battle.watch"), func() -> void: Game.open_panel.emit("battle", {"battle": int(x.id)}), true)])
		if x.side != null:
			tools.add_child(Kit.button(Kit.t("ui.battle.report"), _battle.bind(int(x.id))))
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
	add(Kit.flow([Kit.stat(Kit.t("ui.military.day"), "%d, %02d:00" % [int(x.hour) / 24 + 1, int(x.hour) % 24]), Kit.stat(Kit.t("ui.losses"), _pair(x.losses[k], x.losses[1 - k])), Kit.stat(Kit.t("ui.military.pushed"), I18n.num(x.front_km, 1) + " km")], 26))
	add(Kit.meter(Kit.t("ui.military.our_grade"), x.grade[k], Look.BLUE))
	add(Kit.meter(Kit.t("ui.military.their_grade"), x.grade[1 - k], Look.RED))
	add(Kit.meter(Kit.t("ui.military.supply"), clampf(x.supply[k], 0, 1), Look.AMBER))
	var ground := {}
	for g in x.field.cells:
		ground[int(g)] = ground.get(int(g), 0) + 1
	var said := []
	for g in ground:
		if ground[g] * 20 > x.field.cells.size():
			said.append("%s %s" % [x.field.legend[g].text, I18n.percent(float(ground[g]) / x.field.cells.size(), 0)])
	add(Kit.dim(Kit.t("ui.military.ground", {"list": ", ".join(said)})))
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
			add(Kit.table([Kit.t("ui.military.formation"), Kit.t("ui.soldiers"), Kit.t("ui.military.strength"), Kit.t("ui.military.org"), Kit.t("ui.military.place"), Kit.t("ui.military.state")], rows))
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
		c.add_child(Kit.row([Kit.wide(Panels.country(int(o.by), 15)), Kit.text(Kit.t("ui.military.holds"), 14, Look.TEXT_DIM), Kit.wide(Panels.country(int(o.owner), 15))]))
		c.add_child(Kit.para(Kit.t("choice.policy." + str(o.policy)) + (" · " + Kit.t("ui.military.annexed") if o.annexed != null else ""), 15, Look.AMBER))
		if o.has("resistance"):
			c.add_child(Kit.meter(Kit.t("ui.military.resistance"), o.resistance, Look.RED))
			c.add_child(Kit.meter(Kit.t("ui.military.collaboration"), o.collaboration, Look.BLUE))
		if o.has("garrison"):
			c.add_child(Kit.flow([Kit.stat(Kit.t("ui.military.garrison"), _men(o.garrison), Look.RED if o.garrison < o.wanted * 0.5 else Look.TEXT), Kit.stat(Kit.t("ui.military.wanted"), _men(o.wanted))], 26))
			c.add_child(Kit.reasons(o.why))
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
			c.add_child(Kit.row([Kit.text(Kit.t("ui." + side), 14, Look.TEXT_DIM), Kit.flow(w[side].map(func(x: float) -> Control:
				var k := Panels.country(int(x))
				k.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
				return k))]))
			c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.losses") + ": " + I18n.num(w.losses[i], 0) + " " + Kit.t("unit.thousand"), 14)), Kit.text(Kit.t("ui.exhaustion"), 14, Look.TEXT_DIM), Kit.bar(w.exhaustion[i], Look.RED)]))
		c.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("ui.advantage"))), Kit.signed_bar(w.score / 100.0, 200)]))
		if w.civilian > 0:
			c.add_child(Kit.dim(Kit.t("ui.civilian") + ": " + I18n.num(w.civilian, 0) + " " + Kit.t("unit.thousand")))
		if w.outcome != null:
			c.add_child(Kit.para(w.outcome, 15, Look.AMBER))
		elif (w.attackers + w.defenders).any(func(x: float) -> bool: return int(x) == Game.me()):
			c.add_child(Panels.act("nations.peace"))
		for f in w.front:
			c.add_child(Kit.row([Kit.wide(Kit.entity("region:%d" % int(f[0]), Game.region_name(int(f[0])), 15)), Kit.bar(f[1], Look.RED)]))
		add(Kit.card(c))
