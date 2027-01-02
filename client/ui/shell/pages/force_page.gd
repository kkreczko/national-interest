class_name ForcePage
extends RefCounted

const CRAFT := ["fighter", "strike", "bomber", "drone", "helicopter", "transport", "scout", "tanker"]
const SHIPS := ["carrier", "nuclear_sub", "submarine", "escort", "landing", "coastal"]
const QUALITIES := ["training", "experience", "morale", "org", "supply", "ammo", "fuel", "dug"]

static func ink() -> Color:
	return Book.ink("force")

static func bar(v: float, color: Color, topic: String, wide := 0.0) -> Control:
	var b := ScaleBar.of([[clampf(v, 0.0, 1.0), color]], 1.0, [], 12.0)
	return Cards.attach(b if wide <= 0.0 else Poster.hold(b, wide), topic)

static func share(label: String, v: float, topic: String, bad := false) -> Control:
	return Poster.share(Poster.capital(label), clampf(v, 0.0, 1.0), Look.fill(Look.RED) if bad else ink(), topic)

static func fact(value: String, key: String, topic: String) -> Control:
	return Poster.fact(value, Poster.capital(Kit.t(key)), topic)

static func table(columns: Array, rows: Array, by := 1, down := true) -> Control:
	return Ledger.of(columns, rows, by, down)

static func _pair(ours: float, theirs: float, topic: String, room := 40.0) -> Control:
	var both := Kit.col(1)
	for v: Array in [[ours, ink(), Look.TEXT], [theirs, Look.fill(Look.RED), Look.RED]]:
		var n := Kit.number(I18n.percent(v[0], 0), v[2], 14)
		n.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		n.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		both.add_child(Kit.row([ScaleBar.of([[clampf(v[0], 0.0, 1.0), v[1]]], 1.0, [], 9.0), Kit.fixed(n, room)], 12))
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_top", 3)
	pad.add_theme_constant_override("margin_bottom", 3)
	pad.add_child(both)
	return Cards.attach(pad, topic)

static func duel(label: String, ours: float, theirs: float, topic: String) -> Control:
	return Poster.line(label, _pair(ours, theirs, topic, Poster.VALUE), "", topic)

static func forces(p: PanelBase) -> void:
	var m: Variant = await p.get_data("nations.military")
	if m == null:
		return
	var o: Variant = await p.get_data("military.overview")
	if o == null:
		return
	var known: bool = not m.get("estimated", false)
	if not known:
		p.add(Poster.note(Kit.t("ui.estimated")))
	var men := float(m.personnel if known else o.personnel)
	var unit := Poster.unit(men, 24)
	p.add(Cards.attach(Poster.lead(p._men(men), Kit.t("shell.force.lead", {"n": I18n.num(o.units, 0)})), "soldiers"))
	p.add(Cards.attach(Count.of([["soldier", ink(), men / unit]], 42.0, 34.0), "soldiers"))
	p.add(Poster.note(Kit.t("shell.force.unit", {"n": Poster.people(unit / 1000.0)})))
	var top: Array = [fact(I18n.num(m.strength, 0), "ui.strength", "army_strength"), fact(I18n.num(o.units, 0), "ui.military.formations", "formations")]
	if known:
		top.append(fact(Kit.t("mobilization." + ["peace", "partial", "full"][int(o.mobilization)]), "ui.military.mobilization", "mobilisation"))
		if m.nukes > 0:
			top.append(fact(I18n.num(m.nukes, 0), "ui.warheads", "warheads"))
	p.add(Poster.facts(top, 4))
	if not known:
		_arms(p, o)
		_gear(p, o)
		return
	for k: String in ["training", "morale", "readiness", "supplies", "projection"]:
		p.add(share(Kit.t("military." + k), m[k], "force." + k))
	if m.nukes > 0:
		p.add(share(Kit.t("military.nuke_reliability"), m.nuke_reliability, "force.nuke_reliability"))
	if m.nuke_program > 0:
		p.add(share(Kit.t("military.nuke_program"), m.nuke_program, "force.nuke_program", true))
	p.offer(["mobilize", "exercise", "arms", "war", "join_war", "nuclear_program", "nuclear_test", "nuclear_strike"].map(func(a: String) -> Control: return Panels.act("nations." + a)))
	var d: Dictionary = o.detail
	p.section(Kit.t("ui.military.people"))
	var school: float = d.school.reduce(func(n: float, x: float) -> float: return n + x, 0.0)
	for c: Control in Poster.counted([["reservists", "soldier", Look.TEXT_DIM, d.reservists], ["called", "soldier", ink(), d.called], ["school", "student", ink(), school], ["pool", "man", Look.TEXT_DIM, d.pool], ["wounded", "bed", Look.TEXT, d.wounded], ["dead", "grave", Look.TEXT, d.dead]].map(func(r: Array) -> Array: return [Kit.t("ui.military." + r[0]), r[1], r[2], r[3], "manpower." + r[0]]), 16, p._men, 0.001):
		p.add(c)
	if d.extra_cost > 0:
		p.add(Cards.attach(Kit.para(Kit.t("ui.military.extra_cost", {"amount": I18n.local(d.extra_cost)}), 14, Look.TEXT_DIM), "army_extra_cost"))
	p.add(share(Kit.t("ui.military.salary"), d.salary, "soldier_pay", float(d.salary) <= 0.95))
	p.section(Kit.t("ui.military.stores"))
	p.add(Poster.facts([
		fact(Kit.t("ui.military.months", {"n": I18n.num(d.ammo, 1)}), "ui.military.ammo", "ammunition"), fact("+" + I18n.percent(d.ammo_made, 1), "ui.military.ammo_made", "ammunition_made"),
		fact(("−" if d.ammo_used >= 0.0005 else "") + I18n.percent(d.ammo_used, 1), "ui.military.ammo_used", "ammunition_used"),
	], 3))
	p.add(share(Kit.t("ui.military.fuel"), d.fuel, "army_fuel"))
	_arms(p, o)
	_gear(p, o)
	p.add(Poster.note(Kit.t("ui.military.budget")))
	p.offer([Cards.attach(Kit.button(Kit.t("ui.policies.security"), func() -> void: Game.open_panel.emit("law", {"tab": "policies", "domain": "security"})), "army_budget")])
	for x in o.puppets:
		if int(x.master) == Game.me():
			p.add(p.pick(Kit.row([Kit.term(Kit.t("ui.military.puppet"), "client_state", 15, Look.TEXT_DIM), Kit.wide(ForeignPage._who(int(x.country)))], 12), "country:%d" % int(x.country), Game.country_name(int(x.country)), [Panels.act("military.free_puppet", {"country": int(x.country)})] if Game.can_act() else []))
		else:
			p.add(Kit.row([Kit.term(Kit.t("ui.military.master"), "client_state", 15, Look.RED), Kit.wide(ForeignPage._who(int(x.master)))], 12))

static func _arms(p: PanelBase, o: Dictionary) -> void:
	p.section(Kit.t("ui.military.arms"))
	var most: float = o.arms.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.men)), 1.0)
	p.add(table([{"name": Kit.t("ui.military.arm")}, {"name": "", "wide": 200.0, "sorts": false}, {"name": Poster.capital(Kit.t("ui.soldiers")), "wide": 86.0, "figure": true, "topic": "soldiers"}, {"name": Kit.t("ui.military.formations"), "wide": 86.0, "figure": true, "topic": "formations"}], o.arms.map(func(x: Dictionary) -> Dictionary:
		var at := "army_branch." + str(x.arm)
		return {"cells": [Kit.term(Poster.capital(str(x.text)), at, 15), Cards.attach(ScaleBar.of([[float(x.men), ink()]], most, [], 12.0), at), Cards.attach(MarketPage.figure(p._men(x.men), ""), at), Cards.attach(MarketPage.figure(I18n.num(x.units, 0), ""), at)], "by": [str(x.text), float(x.men), float(x.men), float(x.units)]}), 2))

static func _gear(p: PanelBase, o: Dictionary) -> void:
	p.section(Kit.t("ui.military.equipment"))
	var say := func(s: String, at: String) -> Control: return Cards.attach(MarketPage.figure(s, ""), at)
	if o.estimated:
		p.add(table([{"name": Kit.t("ui.military.kind")}, {"name": Kit.t("ui.military.have"), "wide": 90.0, "figure": true}], o.gear.map(func(x: Dictionary) -> Dictionary: return {"cells": [Kit.term(Poster.capital(str(x.text)), "army_gear." + str(x.id), 15), say.call(I18n.num(x.have, 0), "army_gear." + str(x.id))], "by": [str(x.text), float(x.have)]})))
		return
	p.add(Poster.note(Kit.t("shell.force.gear")))
	p.add(table([{"name": Kit.t("ui.military.kind")}, {"name": Kit.t("shell.force.filled"), "wide": 84.0}, {"name": Kit.t("ui.military.have"), "wide": 52.0, "figure": true}, {"name": Kit.t("ui.military.need"), "wide": 51.0, "figure": true}, {"name": Kit.t("ui.military.stock"), "wide": 51.0, "figure": true}, {"name": Kit.t("ui.military.shop"), "wide": 51.0, "figure": true}, {"name": Kit.t("ui.military.monthly"), "wide": 72.0, "figure": true}, {"name": Kit.t("ui.military.generation"), "wide": 76.0, "figure": true}], o.gear.map(func(x: Dictionary) -> Dictionary:
		var at := "army_gear." + str(x.id)
		var full := clampf(float(x.have) / maxf(float(x.need), 1.0), 0.0, 1.0)
		return {"cells": [Kit.term(Poster.capital(str(x.text)), at, 15), bar(full, Look.fill(Look.RED) if full < 0.5 else ink(), at), say.call(I18n.num(x.have, 0), at), say.call(I18n.num(x.need, 0), at), say.call(I18n.num(x.stock, 0), at), say.call(I18n.num(x.shop, 0), at), say.call("+" + I18n.num(x.monthly, 1), at), say.call(str(int(x.generation)) if x.have > 0 else "–", at)],
			"by": [str(x.text), full, float(x.have), float(x.need), float(x.stock), float(x.shop), float(x.monthly), float(x.generation)]}), 1, false))
	p.add(Poster.note(Kit.t("ui.military.gear_tip")))

static func units(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.forces")
	if d == null:
		return
	var f: Variant = await p.get_data("military.fronts")
	if f == null:
		return
	p.add(Cards.attach(Kit.para(Kit.t("ui.military.staff_on" if d.staff else "ui.military.staff_off"), 15, Look.TEXT if d.staff else Look.RED), "general_staff"))
	p.offer([Panels.act("military.staff", {"on": not d.staff}, Kit.t("ui.military.take_over" if d.staff else "ui.military.give_back")), Panels.act("military.raise")])
	p.add(Poster.note(Kit.t("shell.force.units")))
	var goals: Array = []
	for w in f:
		if w.side != null:
			for s in w.sectors:
				goals.append([int(s.id), "%s – %s" % s.names])
	for q in d.corps:
		_corps(p, q, goals, d.officers)

static func _corps(p: PanelBase, q: Dictionary, goals: Array, officers: Array) -> void:
	var key := int(q.id)
	var men := 0.0
	var org := 0.0
	var supply := 0.0
	for u in q.units:
		men += u.men
		org += u.org * u.men
		supply += u.supply * u.men
	p.section(str(q.name), "corps")
	var c := Kit.col(8)
	c.add_child(Kit.told([Kit.text(p._men(men), 22, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("ui.military.record", {"won": int(q.won), "lost": int(q.lost)}), 14, Look.TEXT_DIM)], "corps", "", 14))
	if q.commander != null:
		c.add_child(Kit.row([Kit.term(Kit.t("ui.military.commander"), "corps_commander", 14, Look.TEXT_DIM), Kit.entity(q.commander.id, q.commander.name), Kit.wide(Kit.term(p._skills(q.commander), "corps_commander", 14, Look.TEXT_DIM))], 10))
	else:
		c.add_child(Poster.note(Kit.t("ui.military.no_commander")))
	c.add_child(share(Kit.t("ui.military.org"), org / maxf(men, 1.0), "unit_quality.org"))
	c.add_child(share(Kit.t("ui.military.supply"), supply / maxf(men, 1.0), "unit_quality.supply"))
	var box := Kit.col(6)
	c.add_child(Poster.actions([Cards.skip(Kit.button(Kit.t("ui.military.show_units", {"n": q.units.size()}), func() -> void:
		p._open[key] = not p._open.get(key, false)
		_list(p, box, q, goals)))]))
	var tools: Array = []
	if Game.can_act():
		if not goals.is_empty():
			tools.append(p._picker(Kit.t("ui.military.send_corps"), goals, func(s: int) -> void: Game.open_panel.emit("action", {"action": "military.deploy", "params": {"corps": key, "sector": s, "region": null}})))
		tools.append(Panels.act("military.deploy", {"corps": key, "sector": null}, Kit.t("ui.military.to_region")))
		if not officers.is_empty():
			tools.append(p._picker(Kit.t("ui.military.change_commander"), officers.map(func(x: Dictionary) -> Array: return [x.id, "%s, %s" % [x.name, p._skills(x)]]), func(x: String) -> void: Game.open_panel.emit("action", {"action": "military.commander", "params": {"corps": key, "person": x}})))
	p.add(p.pick(c, "corps:%d" % key, str(q.name), tools))
	p.add(box)
	_list(p, box, q, goals)

static func _list(p: PanelBase, box: Control, q: Dictionary, goals: Array) -> void:
	Kit.clear(box)
	if not p._open.get(int(q.id), false):
		return
	for u in q.units:
		box.add_child(_unit(p, u, goals))

static func _unit(p: PanelBase, u: Dictionary, goals: Array) -> Control:
	var c := Kit.col(2)
	var more := Kit.col(6)
	var place: String = Kit.t("ui.military.encircled" if u.cut > 0 else "ui.military.duty_" + str(u.duty)) + ", " + str(u.region_name)
	var name := Kit.col(-2)
	name.add_child(Cards.attach(Kit.link(str(u.name), func() -> void: _detail(p, more, int(u.id)), 15), "army_unit"))
	name.add_child(Cards.attach(Kit.para(place, 13, Look.RED if u.cut > 0 else Look.TEXT_DIM), "army_unit"))
	var both := Kit.col(2)
	both.add_child(bar(u.org, ink(), "unit_quality.org"))
	both.add_child(bar(u.supply, Look.TEXT_DIM, "unit_quality.supply"))
	var full := Kit.number("%s / %s" % [I18n.num(u.men, 0), I18n.num(u.full, 0)], Look.TEXT, 14, "army_unit")
	full.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	var r := Kit.row([Kit.wide(name), Kit.fixed(full, 112), Poster.hold(both, 90)], 10)
	if u.battle != null:
		r.add_child(Cards.skip(Kit.text(Kit.t("shell.force.fighting"), 13, Look.TEXT_DIM)))
	c.add_child(r)
	c.add_child(more)
	var tools: Array = []
	if Game.can_act():
		if u.battle == null and not goals.is_empty():
			tools.append(p._picker(Kit.t("shell.force.send"), goals, func(s: int) -> void: Game.open_panel.emit("action", {"action": "military.move", "params": {"unit": int(u.id), "sector": s, "region": null}})))
		tools.append(Panels.act("military.move", {"unit": int(u.id), "sector": null}, Kit.t("ui.military.to_region")))
		tools.append(Panels.act("military.disband", {"unit": int(u.id)}))
	return p.pick(c, "unit:%d" % int(u.id), str(u.name), tools)

static func _detail(p: PanelBase, box: Control, unit: int) -> void:
	if box.get_child_count() > 0:
		Kit.clear(box)
		return
	var u: Variant = await p.get_data("military.unit", {"unit": unit})
	if u == null or not is_instance_valid(box):
		return
	var c := Kit.col(5)
	for k: String in QUALITIES:
		c.add_child(share(Kit.t("ui.military." + k), u[k], "unit_quality." + k))
	var rows: Array = []
	for k: String in u.gear:
		if u.need[k] > 0 or u.gear[k] > 0:
			var at := "army_gear." + k
			rows.append({"cells": [Kit.term(Kit.t("gear." + k), at, 15), Cards.attach(MarketPage.figure(I18n.num(u.gear[k], 0), ""), at), Cards.attach(MarketPage.figure(I18n.num(u.need[k], 0), ""), at), Cards.attach(MarketPage.figure(str(int(u.generation[k])), ""), at)], "by": [k, float(u.gear[k]), float(u.need[k]), float(u.generation[k])]})
	c.add_child(table([{"name": Kit.t("ui.military.kind")}, {"name": Kit.t("ui.military.have"), "wide": 80.0, "figure": true}, {"name": Kit.t("ui.military.need"), "wide": 80.0, "figure": true}, {"name": Kit.t("ui.military.generation"), "wide": 90.0, "figure": true}], rows))
	box.add_child(Kit.card(c))

static func _orders(p: PanelBase, list: Variant, kind: String) -> void:
	if list == null or list.is_empty():
		return
	p.section(Kit.t("ui.military.ordered"))
	for x in list:
		p.add(Kit.told([Kit.wide(Kit.text(Poster.capital(Kit.t(kind + "." + x.kind)), 15)), Kit.fixed(Kit.number(I18n.num(x.n, 0), Look.TEXT, 15), 60), Kit.fixed(Kit.text(I18n.date(int(x.due)), 14, Look.TEXT_DIM), 128)], "arms_order"))

static func stores(p: PanelBase, d: Dictionary, kinds: Array) -> void:
	if d.stores == null:
		return
	p.section(Kit.t("ui.military.stores"))
	p.add(table([{"name": Kit.t("ui.military.kind")}, {"name": Kit.t("ui.military.stock"), "wide": 100.0, "figure": true}, {"name": Kit.t("ui.military.monthly"), "wide": 110.0, "figure": true}], kinds.map(func(k: String) -> Dictionary:
		var at := "weapon_store." + k
		return {"cells": [Kit.term(Poster.capital(Kit.t("store." + k)), at, 15), Cards.attach(MarketPage.figure(I18n.num(d.stores[k], 0), ""), at), Cards.attach(MarketPage.figure("+" + I18n.num(d.made[k], 1), ""), at)], "by": [k, float(d.stores[k]), float(d.made[k])]})))
	p.offer([Panels.act("military.stockpile")])

static func air(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.air")
	if d == null:
		return
	p.add(Poster.facts([fact(I18n.num(d.air_defense.power, 0), "ui.military.air_defense", "air_defence"), fact(p._count(d.air_defense.interceptors), "store.interceptors", "weapon_store.interceptors"), fact(I18n.percent(d.air_defense.stopped, 0), "ui.military.shot_down", "shot_down")], 3))
	var most: float = CRAFT.reduce(func(n: float, k: String) -> float: return maxf(n, float(d.total[k].planes)), 1.0)
	p.add(table([{"name": Kit.t("ui.military.kind")}, {"name": "", "wide": 170.0, "sorts": false}, {"name": Kit.t("ui.military.have"), "wide": 60.0, "figure": true}, {"name": Kit.t("ui.military.lost"), "wide": 70.0, "figure": true}, {"name": Kit.t("ui.military.generation"), "wide": 84.0, "figure": true}], CRAFT.map(func(k: String) -> Dictionary:
		var x: Dictionary = d.total[k]
		var at := "aircraft." + k
		return {"cells": [Kit.term(Poster.capital(Kit.t("craft." + k)), at, 15), Cards.attach(ScaleBar.of([[maxf(float(x.planes), 0.0), ink()]], most, [], 12.0), at), Cards.attach(MarketPage.figure(I18n.num(absf(x.planes), 0), ""), at), Cards.attach(MarketPage.figure(p._count(x.lost), ""), at), Cards.attach(MarketPage.figure(str(int(x.generation)) if x.planes > 0 and x.generation != null else "–", ""), at)], "by": [k, float(x.planes), float(x.planes), float(x.lost) if x.lost != null else -1.0, float(x.generation) if x.generation != null else 0.0]}), 2))
	if Game.can_act():
		p.offer([Panels.act("military.air_tasks"), Panels.act("military.order_planes"), Panels.act("military.air_defense")])
	if not d.sectors.is_empty():
		p.section(Kit.t("ui.military.sky"))
		p.add(Poster.note(Kit.t("shell.force.duel")))
		p.add(table([{"name": Kit.t("shell.force.sector")}, {"name": Kit.t("shell.force.sky"), "wide": 170.0}, {"name": Kit.t("shell.force.support"), "wide": 170.0}, {"name": Kit.t("shell.force.eyes"), "wide": 84.0, "figure": true}], d.sectors.map(func(s: Dictionary) -> Dictionary:
			var k := int(s.side)
			return {"cells": [Cards.attach(Kit.para("%s – %s" % s.names, 14), "front_sector"), _pair(s.sky[k], s.sky[1 - k], "air_control"), _pair(s.support[k], s.support[1 - k], "air_support"), Cards.attach(MarketPage.figure(I18n.percent(s.eyes, 0), ""), "air_eyes")], "by": ["%s – %s" % s.names, float(s.sky[k]) - float(s.sky[1 - k]), float(s.support[k]) - float(s.support[1 - k]), float(s.eyes)]}), 1))
	_orders(p, d.orders, "craft")
	stores(p, d, ["guided", "interceptors"])
	if d.wings == null:
		return
	p.section(Kit.t("ui.military.wings"))
	for x in d.wings:
		p.add(_wing(p, x))

static func _wing(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(4)
	c.add_child(Kit.row([Kit.wide(Kit.term(str(x.name), "air_wing", 16, Look.TEXT, Look.ui_bold)), Kit.number("%s / %s" % [I18n.num(x.planes, 0), I18n.num(x.full, 0)], Look.TEXT, 15, "air_wing")], 10))
	c.add_child(Kit.row([Kit.entity("region:%d" % int(x.base), x.base_name, 14), Kit.wide(Kit.term(Poster.capital(Kit.t("sortie." + x.task)) + (", " + Kit.t("ui.military.by_hand") if x.manual else ""), "air_wing", 14, Look.TEXT if x.manual else Look.TEXT_DIM))], 14))
	c.add_child(share(Kit.t("ui.military.pilots"), x.pilots, "air_wing"))
	c.add_child(share(Kit.t("ui.military.ready"), x.ready, "air_wing"))
	var tools: Array = []
	if Game.can_act():
		var list: Array = x.tasks.map(func(t: String) -> Array: return [t, Kit.t("sortie." + t)])
		list.append(["staff", Kit.t("choice.task.staff")])
		tools = [p._picker(Kit.t("ui.military.new_task"), list, func(t: String) -> void: Game.open_panel.emit("action", {"action": "military.wing", "params": {"wing": int(x.id), "task": t, "region": null}}))]
	return p.pick(c, "wing:%d" % int(x.id), str(x.name), tools)

static func navy(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.navy")
	if d == null:
		return
	p.add(share(Kit.t("military.projection"), d.projection, "force.projection"))
	if d.lift != null:
		p.add(Poster.facts([fact(p._men(d.lift), "ui.military.lift", "sealift")], 3))
	var have: Array = SHIPS.filter(func(k: String) -> bool: return d.total[k] >= 0.5)
	var none: Array = SHIPS.filter(func(k: String) -> bool: return d.total[k] < 0.5)
	var each := maxi(1, ceili(have.reduce(func(n: float, k: String) -> float: return maxf(n, float(d.total[k])), 1.0) / 40.0))
	if each > 2:
		each = ceili(each / 5.0) * 5
	if not have.is_empty():
		p.add(Poster.note(I18n.count("shell.force.ship", each, {"n": each})))
	for k: String in have:
		p.add(Poster.line(Poster.capital(Kit.t("ship." + k)), Count.of([["ship", ink(), roundf(float(d.total[k])) / each]], 20.0, 27.0), I18n.num(d.total[k], 0), "warship." + k))
	if not none.is_empty():
		p.add(Kit.flow([Cards.skip(Kit.text(Kit.t("shell.force.none"), 14, Look.TEXT_DIM))] + none.map(func(k: String) -> Control: return Kit.term(Kit.t("ship." + k), "warship." + k, 14, Look.TEXT_DIM)), 14))
	if Game.can_act():
		p.offer([Panels.act("military.order_ships"), Panels.act("military.landing")])
	if not d.waters.is_empty():
		p.section(Kit.t("shell.force.sea"))
		p.add(Poster.note(Kit.t("shell.force.duel")))
	var waters: Array = d.waters.duplicate()
	waters.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.control > b.control)
	for x in waters:
		p.add(duel(str(x.sea.name), x.control, x.enemy, "sea_control"))
	if not d.blockades.is_empty():
		p.section(Kit.t("ui.military.blockades"))
	for x in d.blockades:
		p.add(Kit.row([Poster.hold(ForeignPage.whole(int(x.by)), 150), Kit.term(Kit.t("ui.military.blocks"), "sea_blockade", 14, Look.TEXT_DIM), Kit.wide(ForeignPage.whole(int(x.country))), bar(x.level, Look.fill(Look.RED), "sea_blockade", 150), Kit.fixed(MarketPage.figure(I18n.percent(x.level, 0), "sea_blockade"), 46)], 10))
	_orders(p, d.orders, "ship")
	if d.fleets != null and not d.fleets.is_empty():
		p.section(Kit.t("ui.military.fleets"))
		for x in d.fleets:
			p.add(_fleet(p, x))
	p.section(Kit.t("ui.military.straits"))
	for x in d.straits:
		if x.mode == "open" and not x.ours:
			continue
		var line := Kit.row([Kit.wide(Kit.term(str(x.name), "strait")), Kit.term(Kit.t("passage." + x.mode), "strait", 14, Look.TEXT_DIM if x.mode == "open" else Look.RED)], 10)
		p.add(p.pick(line, "strait:%s" % x.id, str(x.name), [Panels.act("military.strait", {"strait": x.id, "mode": "open" if x.mode != "open" else "warships"}, Kit.t("ui.military.change"))] if x.ours and Game.can_act() else []))

static func _fleet(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(5)
	c.add_child(Kit.row([Kit.wide(Kit.term(str(x.name), "fleet", 16, Look.TEXT, Look.ui_bold)), Kit.entity("region:%d" % int(x.port), x.port_name, 14)], 10))
	var parts: Array = []
	for k: String in x.ships:
		if x.ships[k] > 0:
			parts.append("%s: %s" % [Kit.t("ship." + k), I18n.num(x.ships[k], 0)])
	c.add_child(Cards.attach(Kit.para(", ".join(parts), 14, Look.TEXT_DIM), "fleet"))
	c.add_child(Cards.attach(Kit.para(Poster.capital(Kit.t("mission." + x.mission)) + (", " + str(x.sea.name) if x.sea != null else "") + (", " + Kit.t("ui.military.by_hand") if x.manual else ""), 15), "fleet"))
	c.add_child(share(Kit.t("ui.military.crew"), x.crew, "fleet"))
	c.add_child(share(Kit.t("ui.military.ready"), x.ready, "fleet"))
	var tools: Array = []
	if Game.can_act():
		tools = ["patrol", "blockade", "convoy", "hunt", "assault"].map(func(m: String) -> Control: return p._picker(Poster.capital(Kit.t("mission." + m)), x.reach.map(func(z: Dictionary) -> Array: return [int(z.id), z.name]), func(z: int) -> void: Game.open_panel.emit("action", {"action": "military.fleet", "params": {"fleet": int(x.id), "mission": m, "sea": z}})))
		tools.append(Panels.act("military.fleet", {"fleet": int(x.id), "mission": "port", "sea": null}, Poster.capital(Kit.t("mission.port"))))
		if x.manual:
			tools.append(Panels.act("military.fleet", {"fleet": int(x.id), "mission": "staff", "sea": null}, Kit.t("ui.military.give_back")))
	return p.pick(c, "fleet:%d" % int(x.id), str(x.name), tools)

static func nuclear(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.nuclear")
	if d == null:
		return
	if d.ours != null:
		p.add(_arsenal(p, d.ours, true))
		if Game.can_act():
			p.offer([Panels.act("military.alert"), Panels.act("military.doctrine"), Panels.act("military.warheads"), Panels.act("nations.nuclear_test"), Panels.act("nations.nuclear_strike")])
	elif d.program != null:
		p.section(Kit.t("ui.military.program"))
		p.add(share(Kit.t("ui.military.material"), d.program.material, "nuclear_work"))
		p.add(Kit.told([Kit.wide(Kit.text(Poster.capital(Kit.t("ui.military.design")), 15)), Kit.text(Kit.t("ui.military.design_yes" if d.program.design else "ui.military.design_no"), 15, Look.TEXT_DIM)], "nuclear_work"))
		if d.program.obstacle != null:
			p.add(Poster.note(str(d.program.obstacle)))
		if Game.can_act():
			p.offer([Panels.act("nations.nuclear_program")])
	if not d.ladders.is_empty():
		p.section(Kit.t("ui.military.ladder"))
		p.add(Poster.note(Kit.t("shell.force.ladder")))
	for l in d.ladders:
		p.add(_ladder(p, l, d.rungs))
	p.section(Kit.t("ui.military.powers"))
	p.add(Poster.note(Kit.t("ui.military.powers_tip")))
	var list: Array = d.powers.duplicate()
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.warheads > b.warheads)
	_powers(p, list)
	if d.fallout.is_empty():
		return
	p.section(Kit.t("ui.military.fallout"))
	if d.cooling > 0.05:
		p.add(Cards.attach(Kit.para(Kit.t("ui.military.cooling", {"n": I18n.num(d.cooling, 1)}), 15, Look.RED), "fallout"))
	for x in d.fallout:
		p.add(Kit.row([Kit.wide(Kit.entity("region:%d" % int(x.region), x.name, 15)), bar(x.level, Look.fill(Look.RED), "fallout", 200)], 10))

static func _ladder(p: PanelBase, l: Dictionary, rungs: Array) -> Control:
	var c := Kit.col(3)
	var acts: Array = []
	c.add_child(Kit.row([Kit.wide(ForeignPage._who(int(l.who), 16)), Cards.skip(Kit.text(Kit.t("ui.military.against"), 14, Look.TEXT_DIM)), Kit.wide(ForeignPage._who(int(l.foe), 16))], 10))
	for i in range(rungs.size() - 1, -1, -1):
		var here := i == int(l.step)
		var want: bool = l.want != null and rungs[i].id == l.want and not here
		var block := ColorRect.new()
		block.color = Look.NIGHT_RULE if i > int(l.step) else Look.fill(Look.RED) if i >= 4 else ink()
		block.custom_minimum_size = Vector2(40.0 + 22.0 * i, 22)
		block.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var side := Kit.row([block], 0)
		var words: String = Poster.capital(str(rungs[i].name)) + (", " + Kit.t("ui.military.staff_wants") if want else "")
		var line := Kit.row([Poster.hold(side, 180), Kit.wide(Cards.attach(Kit.para(words, 15, Look.TEXT if here or want else Look.TEXT_DIM, Look.ui_bold if here else Look.ui), "nuclear_step"))], 12)
		if Game.can_act() and int(l.who) == Game.me() and i > int(l.step) and i <= int(l.step) + 2:
			acts.push_front(Panels.act("military.escalate", {"country": int(l.foe), "rung": rungs[i].id, "region": null}, Kit.t("ui.military.go_up") + ": " + str(rungs[i].name)))
		c.add_child(line)
	if l.why != null and not l.why.is_empty():
		c.add_child(Cards.attach(Kit.para(Kit.t("ui.military.pressure", {"n": I18n.num(l.pressure, 2)}), 14, Look.TEXT_DIM), "nuclear_step"))
		c.add_child(OrgsPage._proofs(l.why, "nuclear_step"))
	if Game.can_act() and int(l.who) == Game.me() and int(l.step) > 0:
		acts.append(Panels.act("military.deescalate", {"country": int(l.foe)}))
	return p.pick(c, "ladder:%d/%d" % [int(l.who), int(l.foe)], "%s – %s" % [Game.country_name(int(l.who)), Game.country_name(int(l.foe))], acts)

static func _powers(p: PanelBase, list: Array) -> void:
	p.add(table([{"name": Kit.t("shell.force.power")}, {"name": Kit.t("shell.force.doctrine"), "wide": 170.0}, {"name": Poster.capital(Kit.t("ui.warheads")), "wide": 84.0, "figure": true, "topic": "nuclear_arsenal"}, {"name": Kit.t("shell.force.alert"), "wide": 70.0, "figure": true, "topic": "nuclear_doctrine"}, {"name": Kit.t("shell.force.answer"), "wide": 90.0, "figure": true, "topic": "nuclear_fear"}], list.map(func(x: Dictionary) -> Dictionary:
		var alert: float = float(x.alert) if x.alert != null else -1.0
		var answer: float = float(x.their_answer) if x.has("their_answer") else -1.0
		return {"cells": [ForeignPage.whole(int(x.country)), Cards.attach(Kit.para(Poster.capital(Kit.t("doctrine." + x.doctrine)), 14, Look.TEXT_DIM), "nuclear_doctrine"), Cards.attach(MarketPage.figure("≈ " + I18n.num(x.warheads, 0), ""), "nuclear_arsenal"), Cards.attach(MarketPage.figure("–" if alert < 0.0 else str(int(alert)), ""), "nuclear_doctrine"), Cards.attach(MarketPage.figure("–" if answer < 0.0 else "≈ " + I18n.num(answer, 0), ""), "nuclear_fear")], "by": [Game.country_name(int(x.country)), str(x.doctrine), float(x.warheads), alert, answer]}), 2))
	p.add(Poster.note(Kit.t("shell.force.answer_about")))
	for x in list:
		if x.legs != null:
			p.add(Cards.attach(Kit.para("%s: %s" % [Game.country_name(int(x.country)), ", ".join(["land", "sea", "air", "tactical"].map(func(k: String) -> String: return "%s %s" % [Kit.t("ui.military.leg_" + k), I18n.num(x.legs[k], 0)]))], 14, Look.TEXT_DIM), "nuclear_arsenal"))

static func _arsenal(p: PanelBase, x: Dictionary, own: bool) -> Control:
	var c := Kit.col(5)
	c.add_child(Kit.row([Kit.wide(ForeignPage._who(int(x.country), 17)), Kit.number(("" if own else "≈ ") + I18n.num(x.warheads, 0) + " " + Kit.t("ui.military.heads"), Look.TEXT, 18, "nuclear_arsenal")], 10))
	if x.legs != null:
		c.add_child(Poster.facts(["land", "sea", "air", "tactical"].map(func(k: String) -> Control: return fact(I18n.num(x.legs[k], 0), "ui.military.leg_" + k, "nuclear_arsenal")), 4))
	var alert: String = Kit.t("ui.military.alert_level", {"n": p._count(x.alert)}) if x.alert != null else Kit.t("ui.military.alert_unknown")
	c.add_child(Cards.attach(Kit.para(Poster.capital(Kit.t("doctrine." + x.doctrine)) + ". " + Poster.capital(alert), 14, Look.RED if x.alert != null and x.alert >= 2 else Look.TEXT_DIM), "nuclear_doctrine"))
	if own:
		c.add_child(share(Kit.t("military.nuke_reliability"), x.reliability, "force.nuke_reliability"))
		c.add_child(share(Kit.t("ui.military.warning"), x.warning, "nuclear_warning"))
	c.add_child(Kit.line())
	return c
