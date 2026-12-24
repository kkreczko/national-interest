extends RefCounted

const PHASES := {"cells": Look.TEXT_DIM, "insurgency": Look.AMBER, "war": Look.RED, "frozen": Look.BLUE, "state": Look.BLUE, "over": Look.TEXT_DIM}

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("conflict.country")
	if d == null:
		return
	var own: bool = int(d.country) == Game.me() and Game.can_act()
	p.add(Kit.flow([
		Kit.stat(Kit.t("rebels.risk"), I18n.percent(d.risk.year, 1), Look.RED if d.risk.year > 0.1 else Look.TEXT, "", "conflict.risk"),
		Kit.stat(Kit.t("rebels.toll"), I18n.num(_sum(d.movements, "toll"), 0), Look.TEXT, "", "conflict.toll"),
		Kit.stat(Kit.t("rebels.held"), I18n.percent(_held(d.movements), 0), Look.TEXT, "", "conflict.held"),
	], 28))
	p.add(Kit.row([Kit.button(Kit.t("ui.on_map"), func() -> void: Game.show_layer("war"))]))
	p.section(Kit.t("rebels.stance"))
	p.add(_stance(d.stance))
	if own:
		p.add(Kit.flow(["strategy", "militia", "amnesty", "hire"].map(func(a: String) -> Button: return Panels.act("conflict." + a)), 6))
	p.section(Kit.t("rebels.movements"))
	if d.movements.is_empty():
		p.add(Kit.dim(Kit.t("rebels.none"), 15))
	for m in d.movements:
		p.add(_movement(m, int(d.country), own))
	p.section(Kit.t("rebels.why"), "conflict.risk")
	p.add(Kit.dim(Kit.t("rebels.why_about"), 14))
	for x in d.risk.why:
		p.add(_reason(x))
	p.section(Kit.t("rebels.disputes"))
	if d.disputes.is_empty():
		p.add(Kit.dim(Kit.t("rebels.no_disputes"), 15))
	for q in d.disputes:
		p.add(_quarrel(q, int(d.country), own))
	if not d.abroad.is_empty():
		p.section(Kit.t("rebels.abroad"))
		for m in d.abroad:
			p.add(_foreign(m, own))
	if not d.past.is_empty():
		p.section(Kit.t("rebels.past"))
		for m in d.past:
			p.add(Kit.para(_ended(m), 14, Look.TEXT_DIM))
	await _world(p, int(d.country), own)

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

static func _reason(x: Dictionary) -> Control:
	return Kit.row([Kit.wide(Kit.text(x.text, 15)), Kit.signed_bar(clampf(float(x.value) / 2.0, -1.0, 1.0)), Kit.fixed(Kit.number(Kit.signed(float(x.value) * 10.0, false), Look.TEXT_DIM, 14), 52)])

static func _stance(s: Dictionary) -> Control:
	var c := Kit.col(4)
	c.add_child(Kit.text(Kit.t("choice.approach." + str(s.approach)), 17))
	c.add_child(Kit.meter(Kit.t("rebels.hearts"), s.hearts, Look.BLUE))
	c.add_child(Kit.meter(Kit.t("rebels.effort"), s.effort, Look.AMBER))
	c.add_child(Kit.meter(Kit.t("rebels.militias"), s.militias, Look.AMBER))
	c.add_child(Kit.para(Kit.t("rebels.men", {"n": I18n.num(s.men, 0)}), 14, Look.TEXT_DIM))
	if s.amnesty != null:
		c.add_child(Kit.para(Kit.t("rebels.amnesty", {"date": I18n.date(int(s.amnesty))}), 14, Look.TEXT_DIM))
	return Kit.card(c)

static func _where(m: Dictionary) -> Control:
	var f := Kit.flow([], 8)
	for r in m.regions:
		f.add_child(Kit.entity("region:%d" % int(r.region), "%s (%s)" % [Game.region_name(int(r.region)), I18n.percent(r.hold, 0)], 14))
	return f

static func _head(m: Dictionary) -> Control:
	return Kit.row([Kit.wide(Kit.para(m.name, 18, Look.TEXT)), Kit.text(m.phase_text, 15, PHASES.get(m.phase, Look.TEXT))])

static func _movement(m: Dictionary, me: int, own: bool) -> Control:
	var c := Kit.col(6)
	c.add_child(_head(m))
	var line: String = m.band_text
	if m.opened != null:
		line += ", " + Kit.t("rebels.since", {"date": I18n.date(int(m.opened))})
	c.add_child(Kit.para(line, 14, Look.TEXT_DIM))
	if m.leader != null:
		c.add_child(Kit.row([Kit.text(Kit.t("rebels.leader"), 14, Look.TEXT_DIM), Kit.entity(m.leader.id, m.leader.name, 15)]))
	var stats: Array = [Kit.stat(Kit.t("rebels.fighters"), I18n.num(m.fighters, 0)), Kit.stat(Kit.t("rebels.toll"), I18n.num(m.toll, 0), Look.RED if m.toll >= 1000.0 else Look.TEXT)]
	if m.has("odds") and m.phase in ["insurgency", "war"]:
		stats.append(Kit.stat(Kit.t("rebels.odds"), "%s : 1" % I18n.num(m.odds, 2), Look.RED if m.odds < 0.8 else Look.GREEN, Kit.t("rebels.odds_tip")))
	c.add_child(Kit.flow(stats, 22))
	c.add_child(Kit.meter(Kit.t("rebels.ground"), m.held, Look.RED))
	c.add_child(Kit.meter(Kit.t("rebels.arms"), m.arms, Look.AMBER))
	if m.has("groups"):
		var groups: Array = m.groups.filter(func(g: Dictionary) -> bool: return g.support >= 0.02)
		groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.support > b.support)
		if not groups.is_empty():
			c.add_child(Kit.text(Kit.t("rebels.support"), 14, Look.TEXT_DIM))
			c.add_child(Kit.para(", ".join(groups.slice(0, 5).map(func(g: Dictionary) -> String: return "%s %s" % [Kit.t("group." + g.group), I18n.percent(g.support, 0)])), 14))
	c.add_child(Kit.text(Kit.t("rebels.regions"), 14, Look.TEXT_DIM))
	c.add_child(_where(m))
	if m.has("income_usd") and not m.income_usd.is_empty():
		c.add_child(Kit.text(Kit.t("rebels.money"), 14, Look.TEXT_DIM))
		c.add_child(Kit.para(", ".join(m.income_usd.map(func(x: Dictionary) -> String: return "%s: %s" % [x.text, Kit.t("rebels.musd", {"n": I18n.num(x.value, 1)})])), 14))
	_backing(c, m, me, own)
	if m.accord != null:
		c.add_child(Kit.meter(Kit.t("rebels.accord", {"terms": m.accord.terms}), m.accord.kept, Look.GREEN))
	if not m.why.is_empty():
		c.add_child(Kit.para(Kit.t("rebels.reasons") + " " + ", ".join(m.why.map(func(x: Dictionary) -> String: return x.text)) + ".", 14, Look.TEXT_DIM))
	if own and m.has("terms") and m.accord == null:
		c.add_child(Kit.text(Kit.t("rebels.talks"), 14, Look.TEXT_DIM))
		for o in m.terms:
			var row := Kit.row([Kit.wide(Kit.text(o.text, 15)), Kit.text(Kit.t("rebels.chance", {"n": I18n.percent(o.chance, 0)}), 14, Look.TEXT_DIM), Panels.act("conflict.offer", {"movement": int(m.id), "terms": o.id}, Kit.t("rebels.propose"))])
			row.tooltip_text = "\n".join(o.why.map(func(x: Dictionary) -> String: return "%s: %s" % [x.text, Kit.signed(float(x.value) * 10.0, false)]))
			c.add_child(row)
	if own and m.foe == null and m.band in ["militia", "mercenary"]:
		c.add_child(Kit.row([Panels.act("conflict.dismiss", {"movement": int(m.id)})]))
	return Kit.card(c)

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

static func _backing(c: Control, m: Dictionary, me: int, own: bool) -> void:
	for b in m.backing:
		var row := Kit.row([Kit.text(Kit.t("rebels.for_state" if b.state else "rebels.for_rebels"), 14, Look.TEXT_DIM), Panels.country(int(b.country), 15), Kit.wide(Kit.para(_help(b), 14))])
		if own and not b.state and not b.public and int(m.home) == me:
			row.add_child(Panels.act("conflict.expose", {"movement": int(m.id), "country": int(b.country)}))
		c.add_child(row)

static func _foreign(m: Dictionary, own: bool) -> Control:
	var c := Kit.col(5)
	c.add_child(_head(m))
	c.add_child(Kit.row([Panels.country(int(m.home), 15), Kit.wide(Kit.text(m.band_text, 14, Look.TEXT_DIM)), Kit.text(Kit.t("rebels.dead_year", {"n": I18n.num(m.toll, 0)}), 14, Look.TEXT_DIM)]))
	c.add_child(_where(m))
	_backing(c, m, -1, false)
	if own and int(m.home) != Game.me():
		var helping: bool = m.backing.any(func(b: Dictionary) -> bool: return int(b.country) == Game.me())
		var f := Kit.flow([], 6)
		if helping:
			f.add_child(Panels.act("conflict.cut", {"movement": int(m.id)}))
		if m.band != "cartel":
			f.add_child(Panels.act("conflict.back", {"movement": int(m.id)}))
		f.add_child(Panels.act("conflict.troops", {"movement": int(m.id)}))
		c.add_child(f)
	return Kit.card(c)

static func _quarrel(q: Dictionary, me: int, own: bool) -> Control:
	var c := Kit.col(5)
	var foe := int(q.holder if int(q.by) == me else q.by)
	c.add_child(Kit.row([Kit.wide(Panels.country(foe, 16)), Kit.text(q.kind_text, 14, Look.TEXT_DIM)]))
	if q.region != null:
		c.add_child(Kit.row([Kit.text(Kit.t("rebels.about"), 14, Look.TEXT_DIM), Kit.entity("region:%d" % int(q.region), Game.region_name(int(q.region)), 14)]))
	c.add_child(Kit.meter(Kit.t("rebels.tension"), clampf(q.heat, 0.0, 1.0), Look.RED))
	if q.clashes > 0:
		c.add_child(Kit.para(Kit.t("rebels.clashes", {"n": int(q.clashes), "dead": I18n.num(q.dead, 0), "date": I18n.date(int(q.last)) if q.last != null else "–"}), 14, Look.TEXT_DIM))
	if q.fighting:
		c.add_child(Kit.text(Kit.t("rebels.at_war"), 14, Look.RED))
	elif own:
		if q.war != null:
			c.add_child(Kit.para(Kit.t("rebels.war_chance", {"n": I18n.percent(q.war.win, 0)}), 14, Look.TEXT_DIM))
		c.add_child(Kit.flow([Panels.act("conflict.calm", {"country": foe}), Panels.act("conflict.clash", {"country": foe}), Panels.act("nations.demand", {"country": foe})], 6))
	return Kit.card(c)

static func _ended(m: Dictionary) -> String:
	return Kit.t("rebels.ended", {"name": m.name, "from": I18n.date(int(m.opened)), "to": I18n.date(int(m.ended)), "end": str(m.end), "dead": I18n.num(float(m.dead[0]) + float(m.dead[1]) + float(m.dead[2]), 0)})

static func _world(p: PanelBase, me: int, own: bool) -> void:
	var r: Variant = await p.get_data("conflict.world")
	if r == null:
		return
	var list: Array = r.movements.filter(func(m: Dictionary) -> bool: return int(m.home) != me and m.phase in ["insurgency", "war", "frozen"] and not m.backing.any(func(b: Dictionary) -> bool: return int(b.country) == me))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.toll > b.toll if a.toll != b.toll else a.id < b.id)
	p.section(Kit.t("rebels.world"))
	p.add(Kit.para(Kit.t("rebels.world_count", {"n": list.size()}), 14, Look.TEXT_DIM))
	for m in list.slice(0, 15):
		p.add(_foreign(m, own))
