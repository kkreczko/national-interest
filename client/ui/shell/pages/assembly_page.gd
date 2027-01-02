class_name AssemblyPage
extends RefCounted

const AXES := ["econ", "social", "auth", "foreign"]

static func tone(x: Dictionary) -> Color:
	return Look.lift(Color(str(x.color)), Look.SHEET)

static func block(x: Dictionary, side := 20.0) -> Control:
	var r := ColorRect.new()
	r.color = tone(x)
	r.custom_minimum_size = Vector2(side, side)
	r.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	r.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return r

static func parliament(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.parliament")
	if g == null:
		return
	p.add(Poster.lead("%d / %d" % [int(g.coalition_seats), int(g.seats_total)], Kit.t("shell.parliament.lead", {"n": int(g.majority), "name": g.name}), Trend.way("law/parliament"), 1, "coalition"))
	var c := Chamber.hall(p, g.parties, int(g.seats_total), int(g.majority))
	Cards.attach(c, "majority")
	p.add(Poster.note(Kit.t("shell.parliament.order", {"n": int(g.constitutional)})))
	p.section(Kit.t("shell.parliament.views"))
	var seated: Array = g.parties.filter(func(x: Dictionary) -> bool: return int(x.seats) > 0)
	var size: int = seated[0].views.size() if not seated.is_empty() else 0
	for i in mini(size, AXES.size()):
		p.add(Cards.skip(Stands.of(seated.map(func(x: Dictionary) -> Dictionary: return {"value": x.views[i], "tone": tone(x), "words": x.short}), AXES[i])))
	p.section(Kit.t("shell.parliament.parties"), "majority")
	var order: Array = g.parties.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.seats) > int(b.seats))
	var most := maxf(float(order.reduce(func(n: int, x: Dictionary) -> int: return maxi(n, int(x.seats)), 1)), 1.0)
	for x in order:
		p.add(_seated(p, x, most))

static func _seated(p: PanelBase, x: Dictionary, most: float) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([block(x), Kit.wide(Kit.term(str(x.name), str(x.ref), 18, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.text(Kit.t("ui.governing"), 14, Look.TEXT_DIM) if x.governing else Kit.gap(0))], 10))
	c.add_child(Cards.skip(Poster.line(Kit.t("shell.parliament.seats"), ScaleBar.of([[float(x.seats), tone(x)]], most, [], 14.0), str(int(x.seats)))))
	c.add_child(Cards.skip(Poster.line(Kit.t("party.support"), ScaleBar.of([[float(x.polls), Look.TEXT_DIM]], 0.5, [float(x.vote)] if x.vote > 0.0 else [], 7.0), I18n.percent(x.polls, 0), "", Look.TEXT_DIM)))
	if not x.governing:
		c.add_child(Cards.skip(Poster.line(Kit.t("ui.relation"), Pull.of(float(x.relation), 1.0, 1, NAN, null, 7.0), Kit.signed(float(x.relation)), "", Look.TEXT_DIM)))
	var foot := Kit.row([], 14)
	var folk := Count.of(x.voters.map(func(v: Dictionary) -> Array: return [Emblems.of(Emblems.GROUPS, v.group, "man"), Look.TEXT, 1.0]), 24.0, 26.0, x.voters.size())
	folk.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	folk.tooltip_text = ", ".join(x.voters.map(func(v: Dictionary) -> String: return "%s %s" % [v.name, I18n.percent(v.share, 0)]))
	foot.add_child(Cards.skip(folk))
	foot.add_child(Kit.wide(Kit.para(Kit.t("shell.parliament.voters", {"list": ", ".join(x.voters.slice(0, 2).map(func(v: Dictionary) -> String: return str(v.name)))}), 13, Look.TEXT_DIM)))
	c.add_child(foot)
	return p.pick(Kit.card(c), str(x.ref), str(x.name), [Panels.act("politics.coalition", {"party": x.ref, "join": true}, Kit.t("ui.invite"))] if not x.governing and x.has("join_will") and Game.can_act() else [])

static func parties(p: PanelBase) -> void:
	var list: Variant = await p.get_data("politics.parties")
	if list == null:
		return
	list = list.filter(func(x: Dictionary) -> bool: return not x.banned)
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.polls > b.polls)
	var mine: Array = list.filter(func(x: Dictionary) -> bool: return x.leads)
	var first: Dictionary = mine[0] if not mine.is_empty() else list[0] if not list.is_empty() else {}
	if first.is_empty():
		return
	p.add(Cards.skip(Poster.lead(I18n.percent(first.polls, 0), Kit.t("shell.parties.lead", {"party": first.name}), 0, 1)))
	var others: Array = list.filter(func(x: Dictionary) -> bool: return x.id != first.id).slice(0, 2)
	if first.trend.size() > 2:
		var lines: Array = [{"name": first.short, "values": first.trend, "tone": tone(first), "main": true}]
		for x in others:
			if x.trend.size() == first.trend.size():
				lines.append({"name": x.short, "values": x.trend, "tone": Look.TEXT_DIM})
		p.add(Cards.skip(Lines.of(lines, Game.date() - first.trend.size() + 1, func(v: float) -> String: return I18n.percent(v, 0))))
	if Game.can_act():
		p.offer(["found_party", "campaign", "programme", "party_leader", "rename_party", "poach"].map(func(a: String) -> Control: return Panels.act("politics." + a)))
	p.section(Kit.t("party.scene"))
	for x in list:
		p.add(_party(p, x))
	var g: Variant = await p.get_data("politics.pressure")
	if g != null:
		_room(p, g)

static func _party(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(8)
	var delta: float = x.polls - x.trend[0] if x.trend.size() > 1 else 0.0
	c.add_child(Kit.row([block(x), Kit.wide(Kit.term(str(x.name), str(x.ref), 18, Look.TEXT, Look.ui_bold)), Trend.arrow(0 if absf(delta) < 0.005 else 1 if delta > 0.0 else -1, 0, 13.0), Cards.skip(Kit.text(I18n.percent(x.polls, 1), 20, Look.TEXT, Look.ui_bold))], 10))
	var from: String = x.origin.name
	if x.founded != null and int(x.founded) > 0:
		from += ", " + I18n.date(int(x.founded))
	if x.origin.get("founder") != null:
		from += ", " + str(x.origin.founder.name)
	if not x.origin.get("from", []).is_empty():
		from += " (" + ", ".join(x.origin.from.map(func(y: Dictionary) -> String: return str(y.name))) + ")"
	c.add_child(Kit.para(Poster.capital(from), 13, Look.TEXT_DIM))
	if x.trend.size() > 2:
		c.add_child(Cards.skip(Lines.of([{"values": x.trend, "tone": tone(x), "main": true}], Game.date() - x.trend.size() + 1, func(v: float) -> String: return I18n.percent(v, 1), false, Lines.SMALL)))
	if not x.owns.is_empty():
		var known := Kit.flow([Kit.text(Kit.t("party.known_for"), 14, Look.TEXT_DIM)], 14)
		for y in x.owns:
			known.add_child(Kit.row([Sign.of(Emblems.of(Emblems.ISSUES, y.issue, "paper"), 20, Look.TEXT), Kit.text(str(y.name), 14)], 6))
		c.add_child(Cards.skip(known))
	var why := Kit.col(3)
	for y in x.drivers.slice(0, 4):
		var r := Poster.reason(Poster.capital(str(y.text)), float(y.value))
		if r != null:
			why.add_child(r)
	c.add_child(Cards.skip(why))
	for b in x.backers:
		c.add_child(Kit.row([Sign.of("coins", 18, Look.TEXT_DIM), Kit.entity(str(b.ref), str(b.name), 14), Cards.skip(Kit.text("%s, %s" % [Kit.t("party.backer"), Kit.t("party.secret")] if b.hidden else Kit.t("party.backer"), 13, Look.TEXT_DIM))], 8))
	if x.get("scandal", 0.0) > 0.05:
		c.add_child(Cards.skip(Poster.share(Kit.t("party.scandal"), clampf(x.scandal, 0, 1), Look.fill(Look.RED))))
	if x.get("split_risk") != null and x.split_risk > 0.1:
		c.add_child(Cards.skip(Poster.share(Kit.t("party.split_risk"), x.split_risk, Look.fill(Look.RED))))
	var moves: Array = []
	if Game.can_act() and not x.leads:
		moves = ["merge", "provoke_split"] + (["register"] if x.pending != null else [])
	return p.pick(Kit.card(c), str(x.ref), str(x.name), moves.map(func(a: String) -> Control: return Panels.act("politics." + a, {"party": x.ref})))

static func _room(p: PanelBase, g: Dictionary) -> void:
	p.section(Kit.t("party.room"))
	p.add(Kit.para(Kit.t("party.room.rising" if g.rising else "party.room.calm"), 16))
	p.add(Cards.skip(Poster.share(Kit.t("party.unmet"), clampf(g.value, 0, 1), Look.fill(Look.RED) if g.rising else Look.TEXT)))
	for y in g.parts:
		var r := Poster.reason(Poster.capital(str(y.text)), float(y.value), 13.0, 0.005)
		if r != null:
			p.add(Cards.skip(r))
	var sore: Array = g.groups.filter(func(x: Dictionary) -> bool: return x.unmet >= 0.005).slice(0, 4)
	if not sore.is_empty():
		p.add(Poster.note(Kit.t("party.unmet.group")))
	for x in sore:
		p.add(Poster.marked(Emblems.of(Emblems.GROUPS, x.group, "man"), Cards.skip(Poster.share(Poster.capital(str(x.name)), clampf(x.unmet, 0, 1), Look.TEXT)), 24.0))
	var where: Array = []
	if g.issue != null:
		where.append(Kit.t("party.about", {"issue": g.issue.name}))
	if g.region != null:
		where.append(Kit.t("party.strongest", {"region": g.region.name}))
	if not where.is_empty():
		p.add(Kit.para(" ".join(where), 15, Look.TEXT_DIM))
	if not g.founders.is_empty():
		p.section(Kit.t("party.founders"))
		for x in g.founders:
			var id := int(str(x.person.id).trim_prefix("person:")) if x.person.get("id") != null else -1
			var name: Control = Kit.entity("person:%d" % id, str(x.person.name)) if id >= 0 else Kit.text(str(x.person.name))
			p.add(Kit.row([Sign.of("banner" if x.ready else "man", 22, Look.TEXT if x.ready else Look.TEXT_DIM), Kit.wide(name), Cards.skip(Kit.text(Kit.t("party.ready") if x.ready else Kit.t("party.hesitates"), 14, Look.TEXT_DIM))], 10))
	for part in [["waiting", "politics.register"], ["underground", "politics.legalize"]]:
		if not g[part[0]].is_empty():
			p.section(Kit.t("party." + part[0]))
			for x in g[part[0]]:
				p.add(p.pick(Kit.row([block(x), Kit.wide(Kit.term(str(x.name), str(x.ref), 16))], 10), str(x.ref), str(x.name), [Panels.act(part[1], {"party": x.ref})] if Game.can_act() else []))

static func elections(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.elections")
	if g == null:
		return
	if g.next != null:
		var left := maxi(int(g.next) - Game.date(), 0)
		p.add(Poster.lead(str(left), I18n.count("shell.elections.lead", left, {"date": I18n.date(int(g.next))}), 0, 0, "next_election"))
		if left <= 24:
			p.add(Cards.attach(Months.of(left, maxi(left, 12)), "next_election"))
	var polls: Array = g.polls.filter(func(x: Dictionary) -> bool: return x.polls > 0.004)
	polls.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.polls > b.polls)
	p.section(Kit.t("shell.elections.polls"))
	p.add(Poster.note(Kit.t("shell.elections.mark")))
	var top := 0.1
	for x in polls:
		top = maxf(top, maxf(x.polls, x.vote))
	top = ceilf(top * 10.0) / 10.0
	for x in polls:
		var gained: float = x.polls - x.vote
		var r := Kit.row([block(x.party), Kit.fixed(Kit.term(str(x.party.short), str(x.party.ref), 16, Look.TEXT, Look.ui_bold), 62), Kit.wide(ScaleBar.of([[float(x.polls), tone(x.party)]], top, [float(x.vote)] if x.vote > 0.0 else [], 18.0)), Cards.skip(Kit.fixed(Kit.number(I18n.percent(x.polls), Look.TEXT, 18), 58)), Cards.skip(Kit.fixed(Kit.number(Kit.signed(gained), Look.score(signf(gained)), 15), 52))], 10)
		p.add(r)
	if g.past.is_empty():
		return
	p.section(Kit.t("ui.past_elections"))
	for x in g.past:
		var words := Kit.col(0)
		words.add_child(NightPage.vote(Kit.text("%s, %s" % [x.kind_name, I18n.date(int(x.date))], 16, Look.TEXT, Look.ui_medium), x))
		if x.winner != null:
			words.add_child(Kit.row([block(x.winner, 13.0), Kit.term(str(x.winner.name), str(x.winner.ref), 14, Look.TEXT_DIM)], 7))
		p.add(Kit.row([Sign.of("ballot", 28, Look.TEXT), Kit.wide(words), NightPage.vote(Kit.text("%s %s" % [Kit.t("ui.turnout"), I18n.percent(x.turnout, 0)], 15), x)] + ([NightPage.button(Game.me(), x)] if x.get("night", false) else []), 12))
		NightPage.entries(p, x.get("entries", []))
