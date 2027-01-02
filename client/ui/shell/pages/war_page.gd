class_name WarPage
extends RefCounted

const Rebels := preload("res://ui/panels/conflicts.gd")

static func _men(p: PanelBase, x: Variant) -> String:
	return "0" if x != null and absf(float(x)) < 50.0 else p._guess(x)

static func _sides(left: int, right: int, says := ["", ""]) -> Control:
	var r := Kit.row([], 16)
	for i in 2:
		var c := Kit.col(-3)
		c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		c.add_child(ForeignPage._who([left, right][i], 16))
		if says[i] != "":
			c.add_child(Cards.skip(Kit.text(says[i], 13, Look.TEXT_DIM)))
		r.add_child(c)
	return r

static func _against(p: PanelBase, key: String, mine: Variant, theirs: Variant, topic: String, ours := true) -> Control:
	var c := Kit.col(2)
	if mine != null and theirs != null:
		var all := maxf(float(mine) + float(theirs), 1e-9)
		c.add_child(ScaleBar.of([[float(mine) / all, ForcePage.ink()], [float(theirs) / all, Look.fill(Look.RED) if ours else Look.TEXT_DIM]], 1.0, [], 12.0, Callable(), 2))
	var a := Kit.text(_men(p, mine), 15, Look.TEXT, Look.condensed_bold)
	var b := Kit.text(_men(p, theirs), 15, Look.RED if ours else Look.TEXT, Look.condensed_bold)
	a.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	b.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return Poster.line(Poster.capital(Kit.t(key)), Kit.row([Kit.fixed(a, 100), Kit.wide(c), Kit.fixed(b, 100)], 10), "", topic)

static func _lead(w: Dictionary) -> Control:
	var me := float(Game.me())
	var ours: int = 1 if me in w.attackers else -1 if me in w.defenders else 0
	return Pull.of(float(w.score), 100.0, 1, NAN, Look.fill(Look.RED) if ours * float(w.score) < 0.0 else ForcePage.ink())

static func wars(p: PanelBase) -> void:
	var list: Variant = await p.get_data("nations.wars")
	if list == null:
		return
	if list.is_empty():
		p.add(Poster.note(Kit.t("ui.no_wars")))
	for w in list:
		p.section(str(w.name))
		if str(p.args.get("item", "")) == "war:%d" % list.find(w):
			p.args.erase("item")
			p.show_at(p.body.get_child(-1))
		p.add(Cards.skip(Kit.text(I18n.date(int(w.since)) + (" – " + I18n.date(int(w.until)) if w.until != null else ""), 14, Look.TEXT_DIM)))
		p.add(Poster.line(Poster.capital(Kit.t("ui.advantage")), _lead(w), "", "war_score"))
		p.add(Poster.note(Kit.t("shell.war.score", {"a": Game.country_name(int(w.attackers[0])), "b": Game.country_name(int(w.defenders[0]))})))
		var most := maxf(maxf(float(w.losses[0]), float(w.losses[1])), maxf(float(w.civilian), 1e-6))
		for i in 2:
			var side: String = ["attackers", "defenders"][i]
			var c := Kit.col(5)
			c.add_child(Kit.row([Poster.top(Cards.skip(Kit.fixed(Kit.text(Kit.t("ui." + side), 14, Look.TEXT_DIM), 100))), Kit.wide(ForeignPage.members(w[side]))], 10))
			c.add_child(Poster.line(Poster.capital(Kit.t("ui.losses")), _dead(float(w.losses[i]), most), I18n.num(w.losses[i], 0) + " " + Kit.t("unit.thousand"), "war_losses"))
			c.add_child(ForcePage.share(Kit.t("ui.exhaustion"), w.exhaustion[i], "war_exhaustion", true))
			p.add(c)
		if w.civilian > 0:
			p.add(Poster.line(Poster.capital(Kit.t("ui.civilian")), _dead(float(w.civilian), most, "man"), I18n.num(w.civilian, 0) + " " + Kit.t("unit.thousand"), "war_civilians"))
		p.add(Poster.note(Kit.t("shell.war.grave", {"n": Poster.people(Poster.unit(most, 14))})))
		if w.outcome != null:
			p.add(Cards.skip(Kit.para(Poster.capital(str(w.outcome)), 16, Look.TEXT, Look.ui_bold)))
		elif (w.attackers + w.defenders).any(func(x: float) -> bool: return int(x) == Game.me()):
			p.offer([Panels.act("nations.peace")], str(w.name))
		if not w.front.is_empty():
			p.add(Cards.skip(Kit.text(Kit.t("shell.war.ground"), 15, Look.TEXT, Look.ui_bold)))
		for f in _most(w.front.map(func(f: Array) -> Array: return [int(f[0]), float(f[1])])):
			p.add(_ground(f[0], f[1]))

static func _dead(n: float, most: float, sign := "soldier") -> Control:
	var unit := Poster.unit(maxf(most, 1e-6), 14)
	return Count.of([[sign, Look.TEXT_DIM, n / unit]], 28.0, 23.0)

static func _most(list: Array) -> Array:
	var out: Array = list.filter(func(x: Array) -> bool: return x[1] > 0.0)
	out.sort_custom(func(a: Array, b: Array) -> bool: return a[1] > b[1])
	return out

static func _ground(region: int, share: float) -> Control:
	return Kit.row([Kit.wide(Kit.entity("region:%d" % region, Game.region_name(region), 15)), ForcePage.bar(share, Look.fill(Look.RED), "war_ground", 260), Kit.fixed(MarketPage.figure("<1%" if share < 0.005 else I18n.percent(share, 0), "war_ground"), 50)], 10)

static func fronts(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.fronts")
	if d == null:
		return
	if d.any(func(w: Dictionary) -> bool: return w.side != null):
		d = d.filter(func(w: Dictionary) -> bool: return w.side != null)
	if d.is_empty():
		p.add(Poster.note(Kit.t("ui.no_wars")))
	if Game.can_act():
		p.offer([Panels.act("military.fortify"), Panels.act("military.landing")])
	for w in d:
		p.section("%s – %s" % [Game.country_name(int(w.attackers[0])), Game.country_name(int(w.defenders[0]))])
		p.add(Poster.line(Poster.capital(Kit.t("ui.advantage")), _lead(w), "", "war_score"))
		if w.sectors.is_empty():
			p.add(Poster.note(Kit.t("ui.military.no_contact")))
		if not w.gains.is_empty():
			p.add(Kit.term(Poster.capital(Kit.t("ui.military.lost_ground")), "war_ground", 15, Look.TEXT, Look.ui_bold))
		for g in _most(w.gains.map(func(g: Dictionary) -> Array: return [int(g.region), float(g.share)])):
			p.add(_ground(g[0], g[1]))
		if not w.sectors.is_empty():
			p.add(Kit.gap(4))
			p.add(Poster.note(Kit.t("shell.war.sides" if w.side != null else "shell.war.sides.other", {"a": Game.country_name(int(w.attackers[0])), "b": Game.country_name(int(w.defenders[0]))})))
		for s in w.sectors:
			p.add(_sector(p, s))
	await _lines(p)

static func _lines(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.lines")
	if d == null or d.is_empty():
		return
	p.section(Kit.t("shell.war.lines"))
	p.add(Poster.note(Kit.t("shell.war.lines_about")))
	var pairs := {}
	for x: Dictionary in d:
		var k := Kit.t("shell.war.lines_held", {"by": Game.country_name(int(x.by)), "holder": Game.country_name(int(x.holder))})
		pairs[k] = pairs.get(k, []) + [[int(x.region), float(x.share)]]
	for k: String in pairs:
		p.add(Kit.term(Poster.capital(k), "war_ground", 15, Look.TEXT, Look.ui_bold))
		for g in _most(pairs[k]):
			p.add(_ground(g[0], g[1]))

static func _sector(p: PanelBase, s: Dictionary) -> Control:
	var c := Kit.col(5)
	var k := int(s.side) if s.side != null else 0
	c.add_child(Kit.told([Kit.wide(Kit.para("%s – %s" % s.names, 17, Look.TEXT, Look.ui_bold)), Kit.text(I18n.num(s.km, 0) + " km", 14, Look.TEXT_DIM)], "front_sector"))
	c.add_child(_against(p, "ui.soldiers", s.men[k], s.men[1 - k], "front_sector", s.side != null))
	c.add_child(_against(p, "ui.losses", s.losses[k], s.losses[1 - k], "war_losses", s.side != null))
	if s.side != null:
		var now: Variant = s.posture[k]
		c.add_child(ForcePage.share(Kit.t("ui.military.supply"), s.supply[k], "unit_quality.supply"))
		c.add_child(ForcePage.share(Kit.t("ui.military.recon"), s.recon, "front_recon"))
		if s.chance != null:
			c.add_child(ForcePage.share(Kit.t("ui.military.chance"), s.chance, "battle_chance"))
			if not s.why.is_empty():
				c.add_child(_fold(func() -> Control: return _why(s.why)))
		c.add_child(Kit.term(Kit.t("shell.war.order", {"what": Kit.t("choice.posture." + str(now))}) + (", " + Kit.t("ui.military.by_hand") if s.manual else ""), "front_posture", 15, Look.TEXT, Look.ui_bold))
		var tools: Array = []
		if Game.can_act():
			for x: String in ["hold", "limited", "attack", "withdraw", "staff"]:
				if x != now or x == "staff" and s.manual:
					tools.append(Panels.act("military.sector", {"sector": int(s.id), "posture": x}, Poster.capital(Kit.t("choice.posture." + x))))
		if s.battle != null:
			tools.append(Cards.attach(Kit.button(Kit.t("ui.military.see_battle"), func() -> void: Game.open_panel.emit("battle", {"battle": int(s.battle)}), true), "battle"))
		return p.pick(c, "sector:%d" % int(s.id), "%s – %s" % s.names, tools)
	c.add_child(Kit.line())
	return c

static func _fold(open: Callable) -> Control:
	var box := Kit.col(6)
	box.add_child(Poster.actions([Cards.skip(Kit.button(Kit.t("shell.war.reasons"), func() -> void:
		Kit.clear(box)
		box.add_child(open.call())))]))
	return box

static func _why(list: Array, topic := "battle_reason") -> Control:
	var c := Kit.col(3)
	for w in list:
		var r := Poster.reason(Poster.capital(str(w.text)), float(w.value))
		if r != null:
			c.add_child(Cards.attach(r, topic))
	return c

static func battles(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.battles", {"country": Game.me()})
	if d == null:
		return
	var all: bool = d.is_empty()
	if all:
		d = await p.get_data("military.battles", {"country": null})
	if d == null:
		return
	if d.is_empty():
		p.add(Poster.note(Kit.t("ui.military.no_battles")))
	elif all:
		p.add(Poster.note(Kit.t("ui.military.foreign_battles")))
	for x in d:
		if not await p.breathe():
			return
		p.add(_brief(p, x))

static func _brief(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(6)
	var a: int = int(x.side) if x.side != null else int(x.attacker)
	c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.para(str(x.name), 18, Look.TEXT, Look.ui_bold), "battle")), Cards.skip(Kit.text(I18n.date(int(x.started)), 14, Look.TEXT_DIM))], 10))
	c.add_child(_sides(int(x.lead[a]), int(x.lead[1 - a]), [0, 1].map(func(i: int) -> String: return Kit.t("shell.war.attacks" if [a, 1 - a][i] == int(x.attacker) else "shell.war.defends"))))
	c.add_child(_against(p, "ui.soldiers", x.men[a], x.men[1 - a], "battle", x.side != null))
	c.add_child(_against(p, "ui.losses", x.losses[a], x.losses[1 - a], "war_losses", x.side != null))
	c.add_child(Poster.facts([ForcePage.fact(str(int(x.hour) / 24 + 1), "ui.military.day", "battle"), ForcePage.fact(I18n.num(x.front_km, 1) + " km", "ui.military.pushed", "battle")], 4))
	var tools: Array = []
	if x.verdict != null:
		var tone: Color = Look.TEXT if x.side == null else Look.GREEN if int(x.side) == int(x.verdict.winner) else Look.RED
		c.add_child(Cards.attach(Kit.para(Kit.t("ui.military.verdict", {"who": Game.country_name(int(x.verdict.country)), "why": x.verdict.text}), 15, tone), "battle"))
		if not x.verdict.factors.is_empty():
			c.add_child(_why(x.verdict.factors))
	elif x.active:
		tools = [Cards.attach(Kit.button(Kit.t("ui.battle.command" if x.side != null and Game.mode() == "play" else "ui.battle.watch"), func() -> void: Game.open_panel.emit("battle", {"battle": int(x.id)}), true), "battle")]
		if x.side != null:
			tools.append(Cards.attach(Kit.button(Kit.t("ui.battle.report"), p._battle.bind(int(x.id))), "battle"))
	return p.pick(c, "battle:%d" % int(x.id), str(x.get("name", Kit.t("ui.battle"))), tools)

static func occupation(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.occupation", {"country": Game.me()})
	if d == null:
		return
	var rest: bool = d.is_empty()
	if rest:
		d = await p.get_data("military.occupation", {"country": null})
	if d == null:
		return
	if d.is_empty():
		p.add(Poster.note(Kit.t("ui.military.no_occupation")))
	elif rest:
		p.add(Poster.note(Kit.t("ui.military.foreign_occupation")))
	for o in d:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.entity("region:%d" % int(o.region), o.name, 18)), Cards.skip(Kit.text(I18n.date(int(o.since)), 14, Look.TEXT_DIM))], 10))
		c.add_child(Cards.attach(_sides(int(o.owner), int(o.by), [Kit.t("shell.war.owner"), Kit.t("shell.war.holder")]), "occupation"))
		c.add_child(Cards.attach(Kit.para(Poster.capital(Kit.t("choice.policy." + str(o.policy))) + (", " + Kit.t("ui.military.annexed") if o.annexed != null else ""), 15), "occupation"))
		if o.has("resistance"):
			c.add_child(ForcePage.share(Kit.t("ui.military.resistance"), o.resistance, "occupation_resistance", int(o.owner) != Game.me()))
			c.add_child(ForcePage.share(Kit.t("ui.military.collaboration"), o.collaboration, "occupation_help", int(o.owner) == Game.me()))
		var tools: Array = []
		if o.has("garrison"):
			c.add_child(Poster.facts([ForcePage.fact(p._men(o.garrison), "ui.military.garrison", "occupation_garrison"), ForcePage.fact(p._men(o.wanted), "ui.military.wanted", "occupation_garrison")], 4))
			c.add_child(_why(o.why.map(func(w: Dictionary) -> Dictionary: return {"text": w.text, "value": -float(w.value)}), "occupation_reason"))
			if Game.can_act() and int(o.by) == Game.me():
				for x: String in ["mild", "firm", "harsh"]:
					if x != o.policy:
						tools.append(Panels.act("military.occupation", {"region": int(o.region), "policy": x}, Poster.capital(Kit.t("choice.policy." + x))))
				if o.annexed == null:
					tools.append(Panels.act("military.annex", {"region": int(o.region)}))
				tools.append(Panels.act("military.release", {"region": int(o.region)}))
		p.add(p.pick(c, "region:%d" % int(o.region), Game.region_name(int(o.region)), tools))

static func strikes(p: PanelBase) -> void:
	var d: Variant = await p.get_data("military.strikes")
	if d == null:
		return
	p.section(Kit.t("ui.military.defense"))
	p.add(ForcePage.share(Kit.t("ui.military.shelter"), d.defense.shelter, "shelters"))
	p.add(ForcePage.share(Kit.t("ui.military.shot_down"), d.defense.stopped, "shot_down"))
	if d.defense.arms_damage > 0.01:
		p.add(ForcePage.share(Kit.t("ui.military.arms_damage"), d.defense.arms_damage, "arms_damage", true))
	if Game.can_act():
		p.offer([Panels.act("military.shelters"), Panels.act("military.air_defense"), Panels.act("military.dispersal", {"on": not d.defense.dispersed}, Kit.t("ui.military.concentrate" if d.defense.dispersed else "ui.military.disperse"))])
	ForcePage.stores(p, d, ["cruise", "ballistic", "drones", "guided", "interceptors"])
	for side: String in ["ours", "theirs"]:
		if d[side].is_empty():
			continue
		p.section(Kit.t("ui.military.strikes_" + side))
		p.add(Poster.note(Kit.t("shell.war.fired")))
		for x in d[side]:
			p.add(_strike(p, x, side == "ours"))
	if d.foes == null or d.foes.is_empty():
		p.add(Poster.note(Kit.t("ui.military.no_foes")))
	else:
		for f in d.foes:
			_targets(p, f)
	if d.wrecks.is_empty():
		return
	p.section(Kit.t("ui.military.wrecks"))
	var places := {}
	for x in d.wrecks:
		places.get_or_add(int(x.region), []).append(x)
	for r: int in places:
		var trades := Kit.flow(places[r].map(func(x: Dictionary) -> Control: return Kit.term(str(x.industry_name), "wrecked_plant", 14, Look.TEXT_DIM)), 14)
		p.add(Kit.row([Poster.hold(Kit.entity("region:%d" % r, places[r][0].region_name, 15), 220), Kit.wide(trades)], 10))

static func _strike(p: PanelBase, x: Dictionary, ours: bool) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.wide(ForeignPage._who(int(x.foe if ours else x.by), 16)), Kit.term(Poster.capital(Kit.t("target." + x.target)), "strike_target." + str(x.target), 16, Look.TEXT, Look.ui_bold)], 10))
	if x.firm != null:
		c.add_child(Poster.note(str(x.firm)))
	c.add_child(Cards.attach(ScaleBar.of([[clampf(float(x.stopped), 0.0, 1.0), Look.TEXT_DIM], [clampf(1.0 - float(x.stopped), 0.0, 1.0), Look.fill(Look.RED)]], 1.0, [], 14.0), "shot_down"))
	c.add_child(Poster.facts([ForcePage.fact(I18n.num(x.fired, 0), "ui.military.fired", "strike_damage"), ForcePage.fact(I18n.percent(x.stopped, 0), "ui.military.shot_down", "shot_down"), ForcePage.fact(I18n.percent(x.damage, 1), "ui.military.damage_month", "strike_damage"), ForcePage.fact(I18n.num(x.civilian, 0), "ui.military.civilian_dead", "war_civilians")], 4))
	return p.pick(c, "strikes:%d" % int(x.id), "%s: %s" % [Game.country_name(int(x.foe if ours else x.by)), Kit.t("target." + x.target)], [Panels.act("military.campaign", {"country": int(x.foe), "target": x.target, "effort": x.effort}, Kit.t("ui.military.change")), Panels.act("military.campaign_stop", {"campaign": int(x.id)})] if ours and Game.can_act() else [])

static func _targets(p: PanelBase, f: Dictionary) -> void:
	p.section(Kit.t("ui.military.options"))
	p.add(Kit.row([Kit.wide(ForeignPage._who(int(f.country), 16)), Kit.term(Kit.t("ui.military.would_stop", {"n": I18n.percent(f.stopped, 0)}), "shot_down", 14, Look.TEXT_DIM)], 10))
	p.add(Poster.note(Kit.t("shell.war.targets")))
	var list: Array = f.targets.duplicate()
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.damage > b.damage)
	var most: float = list.reduce(func(n: float, t: Dictionary) -> float: return maxf(n, float(t.damage)), 1e-6)
	for t in list:
		var line := Kit.row([Kit.wide(Kit.term(Poster.capital(Kit.t("target." + t.id)), "strike_target." + str(t.id))), Cards.attach(Poster.hold(ScaleBar.of([[float(t.damage), Look.fill(Look.RED)]], most, [], 12.0), 150), "strike_damage"), Kit.fixed(MarketPage.figure(I18n.percent(t.damage, 1), "strike_damage"), 56)], 10)
		p.add(p.pick(line, "target:%d/%s" % [int(f.country), t.id], "%s: %s" % [Game.country_name(int(f.country)), Kit.t("target." + t.id)], [Panels.act("military.campaign", {"country": int(f.country), "target": t.id, "effort": 0.6}, Kit.t("ui.military.strike"))] if Game.can_act() else []))
	if Game.can_act() and not f.firms.is_empty():
		p.offer([p._picker(Kit.t("ui.military.pick_firm"), f.firms.map(func(x: Dictionary) -> Array: return [x.id, x.name]), func(x: String) -> void: Game.open_panel.emit("action", {"action": "military.campaign", "params": {"country": int(f.country), "target": "firms", "effort": 0.6, "firm": x}}))])

static func conflicts(p: PanelBase) -> void:
	var d: Variant = await p.get_data("conflict.country")
	if d == null:
		return
	var own: bool = int(d.country) == Game.me() and Game.can_act()
	p.add(Cards.attach(Poster.lead(I18n.percent(d.risk.year, 1), Kit.t("shell.war.risk")), "conflict.risk"))
	p.add(Poster.facts([ForcePage.fact(I18n.num(Rebels._sum(d.movements, "toll"), 0), "rebels.toll", "conflict.toll"), ForcePage.fact(I18n.percent(Rebels._held(d.movements), 0), "rebels.held", "conflict.held")], 3))
	if not d.risk.why.is_empty():
		p.section(Kit.t("rebels.why"), "conflict.risk")
		p.add(Poster.note(Kit.t("shell.war.risk_about")))
	var far := Pull.most(d.risk.why.map(func(x: Dictionary) -> float: return float(x.value)))
	for x in d.risk.why:
		p.add(Poster.line(Poster.capital(str(x.text)), Pull.of(float(x.value), far, -1), Kit.signed(float(x.value) * 10.0, false), "rebel_risk"))
	p.section(Kit.t("rebels.stance"))
	var s: Dictionary = d.stance
	p.add(Kit.term(Poster.capital(Kit.t("choice.approach." + str(s.approach))), "rebel_stance", 17, Look.TEXT, Look.ui_bold))
	for k: String in ["hearts", "effort", "militias"]:
		p.add(ForcePage.share(Kit.t("rebels." + k), s[k], "rebel_stance"))
	p.add(Cards.attach(Kit.para(Kit.t("rebels.men", {"n": I18n.num(s.men, 0)}), 14, Look.TEXT_DIM), "rebel_stance"))
	if s.amnesty != null:
		p.add(Cards.attach(Kit.para(Kit.t("rebels.amnesty", {"date": I18n.date(int(s.amnesty))}), 14, Look.TEXT_DIM), "rebel_stance"))
	p.add(Poster.actions([Kit.on_map(Kit.t("ui.on_map"), "war")]))
	p.offer(["strategy", "militia", "amnesty", "hire"].map(func(a: String) -> Control: return Panels.act("conflict." + a)) if own else [])
	p.section(Kit.t("rebels.movements"))
	if d.movements.is_empty():
		p.add(Poster.note(Kit.t("rebels.none")))
	for m in d.movements:
		p.add(_movement(p, m, int(d.country), own))
	p.section(Kit.t("rebels.disputes"))
	if d.disputes.is_empty():
		p.add(Poster.note(Kit.t("rebels.no_disputes")))
	for q in d.disputes:
		p.add(_quarrel(p, q, int(d.country), own))
	if not d.abroad.is_empty():
		p.section(Kit.t("rebels.abroad"))
	for m in d.abroad:
		p.add(_foreign(p, m, own))
	if not d.past.is_empty():
		p.section(Kit.t("rebels.past"))
	for m in d.past:
		p.add(Cards.attach(Kit.para(Rebels._ended(m), 14, Look.TEXT_DIM), "rebel_group"))
	await _rest(p, int(d.country), own)

static func _head(m: Dictionary) -> Control:
	return Kit.told([Kit.wide(Kit.para(str(m.name), 18, Look.TEXT, Look.ui_bold)), Kit.text(Poster.capital(str(m.phase_text)), 15, Look.RED if m.phase == "war" else Look.TEXT_DIM)], "rebel_group")

static func _movement(p: PanelBase, m: Dictionary, me: int, own: bool) -> Control:
	var c := Kit.col(6)
	c.add_child(_head(m))
	c.add_child(Cards.attach(Kit.para(Poster.capital(str(m.band_text)) + (", " + Kit.t("rebels.since", {"date": I18n.date(int(m.opened))}) if m.opened != null else ""), 14, Look.TEXT_DIM), "rebel_group"))
	if m.leader != null:
		c.add_child(Kit.row([Kit.term(Kit.t("rebels.leader"), "rebel_group", 14, Look.TEXT_DIM), Kit.entity(m.leader.id, m.leader.name, 15)], 8))
	var facts: Array = [ForcePage.fact(I18n.num(m.fighters, 0), "rebels.fighters", "rebel_fighters"), ForcePage.fact(I18n.num(m.toll, 0), "rebels.toll", "rebel_toll")]
	if m.has("odds") and m.phase in ["insurgency", "war"]:
		facts.append(ForcePage.fact("%s : 1" % I18n.num(m.odds, 2), "rebels.odds", "rebel_odds"))
	c.add_child(Poster.facts(facts, 3))
	c.add_child(ForcePage.share(Kit.t("rebels.ground"), m.held, "rebel_ground", true))
	c.add_child(ForcePage.share(Kit.t("rebels.arms"), m.arms, "rebel_arms"))
	if m.has("groups"):
		var groups: Array = m.groups.filter(func(g: Dictionary) -> bool: return g.support >= 0.02)
		groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.support > b.support)
		if not groups.is_empty():
			c.add_child(Kit.term(Poster.capital(Kit.t("rebels.support")), "rebel_support", 15, Look.TEXT, Look.ui_bold))
		for g in groups.slice(0, 5):
			c.add_child(ForcePage.share(Kit.t("group." + g.group), g.support, "rebel_support"))
	c.add_child(Kit.term(Poster.capital(Kit.t("rebels.regions")), "rebel_ground", 14, Look.TEXT_DIM))
	c.add_child(Rebels._where(m))
	if m.has("income_usd") and not m.income_usd.is_empty():
		c.add_child(Kit.term(Poster.capital(Kit.t("rebels.money")), "rebel_money", 15, Look.TEXT, Look.ui_bold))
		var most: float = m.income_usd.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.value)), 1e-9)
		for x in m.income_usd:
			c.add_child(Poster.line(Poster.capital(str(x.text)), ScaleBar.of([[float(x.value), ForcePage.ink()]], most, [], 14.0), Kit.t("rebels.musd", {"n": I18n.num(x.value, 1)}), "rebel_money", Look.TEXT, 134.0))
	Rebels._backing(p, c, m, me, own)
	if m.accord != null:
		c.add_child(ForcePage.share(Kit.t("rebels.accord", {"terms": m.accord.terms}), m.accord.kept, "rebel_talks"))
	if not m.why.is_empty():
		c.add_child(Cards.attach(Kit.para(Kit.t("rebels.reasons") + " " + ", ".join(m.why.map(func(x: Dictionary) -> String: return x.text)) + ".", 14, Look.TEXT_DIM), "rebel_risk"))
	if own and m.has("terms") and m.accord == null:
		c.add_child(Kit.term(Poster.capital(Kit.t("rebels.talks")), "rebel_talks", 15, Look.TEXT, Look.ui_bold))
		for o in m.terms:
			var row := Kit.row([Kit.wide(Kit.term(Poster.capital(str(o.text)), "rebel_talks")), ForcePage.bar(o.chance, ForcePage.ink(), "rebel_talks", 120), Kit.fixed(MarketPage.figure(I18n.percent(o.chance, 0), "rebel_talks"), 46)], 10)
			row.tooltip_text = "\n".join(o.why.map(func(x: Dictionary) -> String: return "%s: %s" % [x.text, Kit.signed(float(x.value) * 10.0, false)]))
			c.add_child(p.pick(row, "terms:%d/%s" % [int(m.id), o.id], "%s: %s" % [m.name, o.text], [Panels.act("conflict.offer", {"movement": int(m.id), "terms": o.id}, Kit.t("rebels.propose"))]))
	return p.pick(c, "movement:%d" % int(m.id), str(m.name), [Panels.act("conflict.dismiss", {"movement": int(m.id)})] if own and m.foe == null and m.band in ["militia", "mercenary"] else [])

static func _foreign(p: PanelBase, m: Dictionary, own: bool) -> Control:
	var c := Kit.col(5)
	c.add_child(_head(m))
	c.add_child(Kit.row([Poster.hold(ForeignPage.whole(int(m.home)), 190), Kit.wide(Cards.attach(Kit.para(Poster.capital(str(m.band_text)), 14, Look.TEXT_DIM), "rebel_group")), Kit.term(Kit.t("rebels.dead_year", {"n": I18n.num(m.toll, 0)}), "rebel_toll", 14)], 10))
	c.add_child(Rebels._where(m))
	Rebels._backing(p, c, m, -1, false)
	var tools: Array = []
	if own and int(m.home) != Game.me():
		if m.backing.any(func(b: Dictionary) -> bool: return int(b.country) == Game.me()):
			tools.append(Panels.act("conflict.cut", {"movement": int(m.id)}))
		if m.band != "cartel":
			tools.append(Panels.act("conflict.back", {"movement": int(m.id)}))
		tools.append(Panels.act("conflict.troops", {"movement": int(m.id)}))
	return p.pick(c, "movement:%d" % int(m.id), str(m.name), tools)

static func _quarrel(p: PanelBase, q: Dictionary, me: int, own: bool) -> Control:
	var c := Kit.col(5)
	var foe := int(q.holder if int(q.by) == me else q.by)
	c.add_child(Kit.row([Kit.wide(ForeignPage._who(foe, 16)), Kit.term(Poster.capital(str(q.kind_text)), "state_quarrel", 14, Look.TEXT_DIM)], 10))
	if q.region != null:
		c.add_child(Kit.row([Kit.term(Kit.t("rebels.about"), "state_quarrel", 14, Look.TEXT_DIM), Kit.entity("region:%d" % int(q.region), Game.region_name(int(q.region)), 15)], 8))
	if not q.fighting:
		c.add_child(ForcePage.share(Kit.t("rebels.tension"), q.heat, "state_quarrel", true))
	if q.clashes > 0:
		c.add_child(Cards.attach(Kit.para(Kit.t("rebels.clashes", {"n": int(q.clashes), "dead": I18n.num(q.dead, 0), "date": I18n.date(int(q.last)) if q.last != null else "–"}), 14, Look.TEXT_DIM), "state_quarrel"))
	if q.fighting:
		c.add_child(Kit.term(Kit.t("rebels.at_war"), "state_quarrel", 15, Look.RED))
	elif own:
		if q.war != null:
			c.add_child(Cards.attach(Kit.para(Kit.t("rebels.war_chance", {"n": I18n.percent(q.war.win, 0)}), 14, Look.TEXT_DIM), "state_quarrel"))
	return p.pick(c, "country:%d" % foe, Game.country_name(foe), [Panels.act("conflict.calm", {"country": foe}), Panels.act("conflict.clash", {"country": foe}), Panels.act("nations.demand", {"country": foe})] if own and not q.fighting else [])

static func _rest(p: PanelBase, me: int, own: bool) -> void:
	var r: Variant = await p.get_data("conflict.world")
	if r == null:
		return
	var list: Array = r.movements.filter(func(m: Dictionary) -> bool: return int(m.home) != me and m.phase in ["insurgency", "war", "frozen"] and not m.backing.any(func(b: Dictionary) -> bool: return int(b.country) == me))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.toll > b.toll if a.toll != b.toll else a.id < b.id)
	p.section(Kit.t("rebels.world"))
	p.add(Cards.attach(Kit.para(Kit.t("rebels.world_count", {"n": list.size()}), 14, Look.TEXT_DIM), "conflict.toll"))
	for m in list.slice(0, 15):
		p.add(_foreign(p, m, own))
